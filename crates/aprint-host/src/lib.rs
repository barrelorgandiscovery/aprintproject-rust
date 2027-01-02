//! Session shared by the studio and the command-line tool.
//!
//! Each open book keeps its path, undo stack, and dirty stamp. Applying an
//! [`Edit`] stores the stamp from before the edit and increments the current
//! stamp. [`Host::mark_saved`] copies that stamp. [`Host::is_dirty`] is
//! current stamp != saved stamp. Undo restores the previous stamp after
//! reverting the edit. Redo applies it again. A new apply clears the redo stack.

mod agent;
mod music;

use std::path::{Path, PathBuf};

use aprint_kernel::{Book, Edit, Instrument, TimeUs};

pub use agent::{
    agent_channel, catalog, catalog_json, command_known, AgentCall, AgentClient, AgentInbox,
    AgentReply, CommandDesc, AGENT_PORT,
};
pub use music::{chord_voicing, music_json, VoicedChords};

/// Failure reported by a [`Player`] backend.
#[derive(Debug, thiserror::Error)]
pub enum PlayerError {
    #[error("{0}")]
    Message(String),
}

/// Plays a book. The audio thread publishes [`Player::position`]; callers stop
/// playback by calling [`Player::stop`].
pub trait Player: Send {
    fn play(
        &mut self,
        book: &aprint_kernel::Book,
        soundfont: Option<&[u8]>,
        from: TimeUs,
    ) -> Result<(), PlayerError>;

    fn stop(&mut self);

    fn position(&self) -> TimeUs;
}

/// A book command an extension contributes to the session menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookCommandDesc {
    pub id: &'static str,
    pub label: &'static str,
}

/// Compile-time extension registered on a [`Host`].
///
/// The trait carries ids and labels only. It does not receive a UI context.
pub trait Extension: Send {
    fn id(&self) -> &'static str;

    fn book_commands(&self) -> Vec<BookCommandDesc>;
}

/// Failure while applying, undoing, or redoing an edit on the active book.
#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("no active book")]
    NoActiveBook,
    #[error("nothing to undo")]
    NothingToUndo,
    #[error("nothing to redo")]
    NothingToRedo,
    #[error("{0}")]
    Edit(String),
}

struct HistoryEntry {
    edit: Edit,
    stamp_before: u64,
    stamp_after: u64,
}

struct Document {
    book: Book,
    path: Option<PathBuf>,
    undo: Vec<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    current_stamp: u64,
    saved_stamp: u64,
}

/// Open documents, the active instrument, and the extension registry.
pub struct Host {
    documents: Vec<Document>,
    active: Option<usize>,
    extensions: Vec<Box<dyn Extension>>,
    instrument: Option<Instrument>,
}

impl Default for Host {
    fn default() -> Self {
        Self::new()
    }
}

impl Host {
    pub fn new() -> Self {
        Self {
            documents: Vec::new(),
            active: None,
            extensions: Vec::new(),
            instrument: None,
        }
    }

    pub fn register_extension(&mut self, ext: Box<dyn Extension>) {
        self.extensions.push(ext);
    }

    pub fn extension_ids(&self) -> Vec<&'static str> {
        self.extensions.iter().map(|ext| ext.id()).collect()
    }

    /// Book commands from every extension, in registration order.
    pub fn book_commands(&self) -> Vec<BookCommandDesc> {
        self.extensions
            .iter()
            .flat_map(|ext| ext.book_commands())
            .collect()
    }

    /// Stores `book` and makes it the active document. Returns its index.
    pub fn open_book(&mut self, book: Book, path: Option<PathBuf>) -> usize {
        let index = self.documents.len();
        self.documents.push(Document {
            book,
            path,
            undo: Vec::new(),
            redo: Vec::new(),
            current_stamp: 0,
            saved_stamp: 0,
        });
        self.active = Some(index);
        index
    }

    pub fn active_index(&self) -> Option<usize> {
        self.active
    }

    pub fn active_book(&self) -> Option<&Book> {
        self.active_document().map(|doc| &doc.book)
    }

    /// Book at `index`, including one that is open but not showing.
    pub fn book(&self, index: usize) -> Option<&Book> {
        self.documents.get(index).map(|doc| &doc.book)
    }

    pub fn active_book_mut(&mut self) -> Option<&mut Book> {
        self.active_document_mut().map(|doc| &mut doc.book)
    }

    pub fn active_path(&self) -> Option<&Path> {
        self.active_document().and_then(|doc| doc.path.as_deref())
    }

    pub fn set_active_path(&mut self, path: Option<PathBuf>) {
        if let Some(doc) = self.active_document_mut() {
            doc.path = path;
        }
    }

    pub fn document_count(&self) -> usize {
        self.documents.len()
    }

    /// Titles of open books, with the active one marked.
    pub fn open_books(&self) -> Vec<(usize, String, bool)> {
        self.documents
            .iter()
            .enumerate()
            .map(|(index, doc)| {
                let title = if doc.book.title().is_empty() {
                    format!("Book {}", index + 1)
                } else {
                    doc.book.title().to_string()
                };
                (index, title, self.active == Some(index))
            })
            .collect()
    }

    /// Edit stamp of one open book. It changes on every apply, undo, redo, and touch.
    pub fn document_stamp(&self, index: usize) -> Option<u64> {
        self.documents.get(index).map(|doc| doc.current_stamp)
    }

    /// True when that open book has edits that are not saved.
    pub fn document_dirty(&self, index: usize) -> bool {
        self.documents
            .get(index)
            .is_some_and(|doc| doc.current_stamp != doc.saved_stamp)
    }

    /// Closes one open book. The neighbour becomes active when the closed book was showing.
    pub fn close_book(&mut self, index: usize) -> bool {
        if index >= self.documents.len() {
            return false;
        }
        self.documents.remove(index);
        self.active = match self.active {
            Some(active) if active == index => {
                if self.documents.is_empty() {
                    None
                } else {
                    Some(index.min(self.documents.len() - 1))
                }
            }
            Some(active) if active > index => Some(active - 1),
            other => other,
        };
        true
    }

    pub fn set_active(&mut self, index: usize) -> bool {
        if index < self.documents.len() {
            self.active = Some(index);
            true
        } else {
            false
        }
    }

    pub fn apply(&mut self, edit: Edit) -> Result<(), HostError> {
        let doc = self.active_document_mut().ok_or(HostError::NoActiveBook)?;
        let stamp_before = doc.current_stamp;
        apply_edit(&edit, &mut doc.book)?;
        doc.current_stamp = stamp_before + 1;
        doc.undo.push(HistoryEntry {
            edit,
            stamp_before,
            stamp_after: doc.current_stamp,
        });
        doc.redo.clear();
        Ok(())
    }

    pub fn undo(&mut self) -> Result<(), HostError> {
        let doc = self.active_document_mut().ok_or(HostError::NoActiveBook)?;
        let entry = doc.undo.pop().ok_or(HostError::NothingToUndo)?;
        if let Err(err) = revert_edit(&entry.edit, &mut doc.book) {
            doc.undo.push(entry);
            return Err(err);
        }
        doc.current_stamp = entry.stamp_before;
        doc.redo.push(entry);
        Ok(())
    }

    pub fn redo(&mut self) -> Result<(), HostError> {
        let doc = self.active_document_mut().ok_or(HostError::NoActiveBook)?;
        let entry = doc.redo.pop().ok_or(HostError::NothingToRedo)?;
        if let Err(err) = apply_edit(&entry.edit, &mut doc.book) {
            doc.redo.push(entry);
            return Err(err);
        }
        doc.current_stamp = entry.stamp_after;
        doc.undo.push(entry);
        Ok(())
    }

    pub fn is_dirty(&self) -> bool {
        self.active_document()
            .is_some_and(|doc| doc.current_stamp != doc.saved_stamp)
    }

    pub fn mark_saved(&mut self) {
        if let Some(doc) = self.active_document_mut() {
            doc.saved_stamp = doc.current_stamp;
        }
    }

    /// Marks the active book dirty after a metadata or title change.
    pub fn touch(&mut self) {
        if let Some(doc) = self.active_document_mut() {
            doc.current_stamp = doc.current_stamp.saturating_add(1);
        }
    }

    pub fn instrument(&self) -> Option<&Instrument> {
        self.instrument.as_ref()
    }

    pub fn set_instrument(&mut self, instrument: Option<Instrument>) {
        self.instrument = instrument;
    }

    fn active_document(&self) -> Option<&Document> {
        let index = self.active?;
        self.documents.get(index)
    }

    fn active_document_mut(&mut self) -> Option<&mut Document> {
        let index = self.active?;
        self.documents.get_mut(index)
    }
}

fn apply_edit(edit: &Edit, book: &mut Book) -> Result<(), HostError> {
    edit.apply(book)
        .map_err(|err| HostError::Edit(err.to_string()))
}

fn revert_edit(edit: &Edit, book: &mut Book) -> Result<(), HostError> {
    edit.revert(book)
        .map_err(|err| HostError::Edit(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::{Hole, HoleId, Mm, ScaleBuilder, TrackDef, TrackIndex};

    struct FakeExtension {
        id: &'static str,
        commands: Vec<BookCommandDesc>,
    }

    impl Extension for FakeExtension {
        fn id(&self) -> &'static str {
            self.id
        }

        fn book_commands(&self) -> Vec<BookCommandDesc> {
            self.commands.clone()
        }
    }

    fn hole_edit(id: u64, start: i64) -> Edit {
        Edit::AddHoles {
            holes: vec![(
                HoleId(id),
                Hole {
                    track: TrackIndex(0),
                    start: TimeUs(start),
                    length: TimeUs(400_000),
                },
            )],
        }
    }

    fn host_with_book() -> Host {
        let scale = ScaleBuilder::new("host-test")
            .width(Mm(100.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(40.0)
            .tracks(vec![TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            }])
            .build()
            .expect("scale");
        let mut host = Host::new();
        host.open_book(Book::new(scale, "host-test"), None);
        host
    }

    #[test]
    fn extension_ids_follow_registration_order() {
        let mut host = Host::new();
        host.register_extension(Box::new(FakeExtension {
            id: "alpha",
            commands: vec![BookCommandDesc {
                id: "alpha.one",
                label: "One",
            }],
        }));
        host.register_extension(Box::new(FakeExtension {
            id: "beta",
            commands: vec![
                BookCommandDesc {
                    id: "beta.one",
                    label: "Beta one",
                },
                BookCommandDesc {
                    id: "beta.two",
                    label: "Beta two",
                },
            ],
        }));

        assert_eq!(host.extension_ids(), vec!["alpha", "beta"]);
        let ids: Vec<_> = host.book_commands().into_iter().map(|cmd| cmd.id).collect();
        assert_eq!(ids, vec!["alpha.one", "beta.one", "beta.two"]);
    }

    #[test]
    fn undo_removes_added_hole_and_redo_restores_it() {
        let mut host = host_with_book();
        let original = host.active_book().unwrap().clone();

        host.apply(hole_edit(1, 0)).unwrap();
        let edited = host.active_book().unwrap().clone();
        assert!(edited != original, "added hole did not change the book");

        host.undo().unwrap();
        assert!(
            host.active_book().unwrap() == &original,
            "undo did not remove the hole"
        );

        host.redo().unwrap();
        assert!(
            host.active_book().unwrap() == &edited,
            "redo did not restore the hole"
        );
    }

    #[test]
    fn document_stamp_follows_edits_and_undo() {
        let mut host = host_with_book();
        assert_eq!(host.document_stamp(0), Some(0));
        host.apply(hole_edit(1, 0)).unwrap();
        assert_eq!(host.document_stamp(0), Some(1));
        host.undo().unwrap();
        assert_eq!(host.document_stamp(0), Some(0));
        host.redo().unwrap();
        assert_eq!(host.document_stamp(0), Some(1));
        host.touch();
        assert_eq!(host.document_stamp(0), Some(2));
        assert_eq!(host.document_stamp(1), None);
    }

    #[test]
    fn dirty_flag_follows_the_saved_stamp() {
        let mut host = host_with_book();
        assert!(!host.is_dirty());

        host.apply(hole_edit(1, 0)).unwrap();
        assert!(host.is_dirty());

        host.mark_saved();
        assert!(!host.is_dirty());

        host.apply(hole_edit(2, 1_000_000)).unwrap();
        assert!(host.is_dirty());

        host.undo().unwrap();
        assert!(!host.is_dirty());
    }

    #[test]
    fn closing_a_book_keeps_the_neighbour_active() {
        let mut host = host_with_book();
        host.open_book(host.active_book().unwrap().clone(), None);
        host.open_book(host.active_book().unwrap().clone(), None);
        assert_eq!(host.document_count(), 3);
        assert_eq!(host.active_index(), Some(2));
        assert!(host.close_book(2));
        assert_eq!(host.document_count(), 2);
        assert_eq!(host.active_index(), Some(1));
        assert!(host.close_book(0));
        assert_eq!(host.active_index(), Some(0));
        assert!(host.close_book(0));
        assert_eq!(host.document_count(), 0);
        assert_eq!(host.active_index(), None);
    }

    #[test]
    fn agent_call_wakes_the_studio_thread() {
        let (client, inbox) = agent_channel();
        let woke = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = std::sync::Arc::clone(&woke);
        client.set_wake(std::sync::Arc::new(move || {
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
        }));
        let worker = client.clone();
        let handle = std::thread::spawn(move || {
            worker.call(
                AgentCall::Query {
                    target: "session".into(),
                    args: serde_json::json!({}),
                },
                std::time::Duration::from_secs(1),
            )
        });
        let started = std::time::Instant::now();
        while !woke.load(std::sync::atomic::Ordering::Relaxed) {
            assert!(started.elapsed() < std::time::Duration::from_secs(1));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let (_call, reply) = inbox.try_recv().expect("call");
        let _ = reply.send(AgentReply::ok(serde_json::json!({"ok": true})));
        assert!(handle.join().expect("join").ok);
    }
}
