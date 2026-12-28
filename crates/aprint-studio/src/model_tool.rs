//! Model editor windows hosted by the book studio.
//!
//! The editor itself does not know about this window. [`Bridge`] maps the
//! pipeline host onto the open repository, the active book, and a queue of
//! books for the studio to open.

use std::sync::{Arc, Mutex};

use aprint_kernel::{Book, Scale};
use aprint_model_editor::{share, OpenOutcome, PipelineHost, SessionBinding};
use eframe::egui;

pub struct ModelTools {
    binding: Arc<Mutex<SessionBinding>>,
    editors: Vec<aprint_model_editor::ModelEditor>,
    /// Books of the last run an agent asked for.
    pub last_run: Option<ModelRun>,
}

/// Where a run read its book and where the result opened, as studio indexes.
///
/// The result becomes the open book. Without this, running the same graph again
/// would transform the result a second time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelRun {
    pub window: u64,
    pub source: usize,
    pub result: usize,
    pub open_books: usize,
}

impl ModelRun {
    /// The book a new run of `window` reads. The person may have changed tab,
    /// or opened or closed a book: then it is the active one.
    pub fn source_for(self, window: u64, active: usize, open_books: usize) -> usize {
        let same = self.window == window && self.result == active && self.open_books == open_books;
        if same {
            self.source
        } else {
            active
        }
    }
}

impl ModelTools {
    pub fn new() -> Self {
        Self {
            binding: Arc::new(Mutex::new(SessionBinding::default())),
            editors: Vec::new(),
            last_run: None,
        }
    }

    pub fn open_editor(&mut self) {
        let bridge = Bridge(Arc::clone(&self.binding));
        self.editors
            .push(aprint_model_editor::ModelEditor::new(share(bridge)));
    }

    /// Opens an editor on a graph already built, for example a MIDI import.
    pub fn open_graph(&mut self, graph: aprint_pipeline::Graph) {
        let bridge = Bridge(Arc::clone(&self.binding));
        let mut editor = aprint_model_editor::ModelEditor::new(share(bridge));
        editor.load_graph(graph);
        self.editors.push(editor);
    }

    pub fn is_open(&self) -> bool {
        !self.editors.is_empty()
    }

    /// The editor opened last. An agent reads and writes that one.
    pub fn latest(&mut self) -> Option<&mut aprint_model_editor::ModelEditor> {
        self.editors.last_mut()
    }

    pub fn latest_window_id(&self) -> Option<u64> {
        self.editors.last().map(|editor| editor.window_id())
    }

    pub fn host(&self) -> aprint_pipeline::HostHandle {
        share(Bridge(Arc::clone(&self.binding)))
    }

    pub fn captures_keys(&self) -> bool {
        self.editors.iter().any(|editor| editor.captures_keys())
    }

    /// Same as [`Self::sync_now`], and free when no editor is open.
    pub fn sync(
        &self,
        scales: Vec<Scale>,
        instruments: Vec<(String, Scale)>,
        active: Option<Book>,
    ) {
        if self.editors.is_empty() {
            return;
        }
        self.sync_now(scales, instruments, active);
    }

    /// Gives the graphs the repository and the open book.
    pub fn sync_now(
        &self,
        scales: Vec<Scale>,
        instruments: Vec<(String, Scale)>,
        active: Option<Book>,
    ) {
        self.binding
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .sync(scales, instruments, active);
    }

    pub fn take_opened(&self) -> Vec<(Book, String)> {
        if self.editors.is_empty() {
            return Vec::new();
        }
        self.binding
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .take_opened()
    }

    pub fn show(&mut self, ctx: &egui::Context, language: &str) {
        let mut closed = Vec::new();
        for (index, editor) in self.editors.iter_mut().enumerate() {
            editor.set_language(language);
            let mut open = true;
            let title = editor.title();
            let id = editor.window_id();
            crate::tool_window::show(
                ctx,
                ("aprint-model-editor", id),
                title,
                [1100.0, 720.0],
                &mut open,
                true,
                |ui| editor.ui(ui),
            );
            if !open {
                closed.push(index);
            }
        }
        for index in closed.into_iter().rev() {
            self.editors.remove(index);
        }
    }
}

struct Bridge(Arc<Mutex<SessionBinding>>);

impl PipelineHost for Bridge {
    fn scale_names(&self) -> Vec<String> {
        self.lock().scale_names()
    }

    fn scale(&self, name: &str) -> Option<Scale> {
        self.lock().scale(name)
    }

    fn instrument_names(&self) -> Vec<String> {
        self.lock().instrument_names()
    }

    fn instrument_scale(&self, name: &str) -> Result<Scale, String> {
        self.lock().instrument_scale(name)
    }

    fn read_book(&self, path: &std::path::Path) -> Result<Book, String> {
        self.lock().read_book(path)
    }

    fn active_book(&self) -> Option<Book> {
        self.lock().active_book()
    }

    fn open_book(&mut self, book: Book, instrument: &str) -> Result<OpenOutcome, String> {
        self.lock().open_book(book, instrument)
    }

    fn repository(&self) -> Option<std::path::PathBuf> {
        self.lock().repository()
    }

    fn set_repository(&mut self, root: Option<std::path::PathBuf>) -> Result<(), String> {
        self.lock().set_repository(root)
    }
}

impl Bridge {
    fn lock(&self) -> std::sync::MutexGuard<'_, SessionBinding> {
        self.0.lock().unwrap_or_else(|err| err.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::ModelRun;

    #[test]
    fn a_second_run_reads_the_first_book() {
        let run = ModelRun {
            window: 1,
            source: 0,
            result: 1,
            open_books: 2,
        };
        assert_eq!(run.source_for(1, 1, 2), 0);
        assert_eq!(run.source_for(2, 1, 2), 1, "another editor");
        assert_eq!(run.source_for(1, 2, 3), 2, "another book was opened");
    }
}
