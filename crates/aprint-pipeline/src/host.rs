//! Services a processor or a script may call.
//!
//! The trait is the whole binding. [`SessionBinding`] is what the studio fills
//! from the open repository, the active book, and the list of books to show.
//! [`FolderHost`] is the same binding with no book window.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use aprint_kernel::{Book, Scale};

/// What [`PipelineHost::open_book`] did with the book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenOutcome {
    /// A book window was asked to show it.
    Shown,
    /// No window is attached. The host kept the book.
    Stored,
}

/// Repository, book files, and the book window, as the graph sees them.
pub trait PipelineHost: Send {
    fn scale_names(&self) -> Vec<String>;

    fn scale(&self, name: &str) -> Option<Scale>;

    fn instrument_names(&self) -> Vec<String>;

    fn instrument_scale(&self, name: &str) -> Result<Scale, String>;

    fn read_book(&self, path: &Path) -> Result<Book, String>;

    fn active_book(&self) -> Option<Book>;

    fn open_book(&mut self, book: Book, instrument: &str) -> Result<OpenOutcome, String>;
}

/// Shared host. Processors lock it for one call, then release it.
#[derive(Clone)]
pub struct HostHandle {
    inner: Arc<Mutex<Box<dyn PipelineHost>>>,
}

impl HostHandle {
    pub fn with<T>(&self, body: impl FnOnce(&mut dyn PipelineHost) -> T) -> T {
        let mut guard = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        body(&mut **guard)
    }
}

/// Wraps `host` so the graph and a script can share it.
pub fn share(host: impl PipelineHost + 'static) -> HostHandle {
    HostHandle {
        inner: Arc::new(Mutex::new(Box::new(host))),
    }
}

/// Reads a `.book` file. Both hosts use this unless a host replaces it.
pub fn read_book_file(path: &Path) -> Result<Book, String> {
    let text = fs::read_to_string(path)
        .map_err(|err| format!("Could not read {}: {err}", path.display()))?;
    aprint_formats::read_book(&text).map_err(|err| err.to_string())
}

/// Snapshot the studio refreshes each frame.
///
/// `opened` collects books the graph asked the window to show. The studio
/// drains that list and opens each one.
#[derive(Clone, Debug, Default)]
pub struct SessionBinding {
    pub scales: Vec<Scale>,
    pub instruments: Vec<(String, Scale)>,
    pub active_book: Option<Book>,
    opened: Vec<(Book, String)>,
}

impl SessionBinding {
    /// Replaces the repository snapshot and the active book. Books already
    /// queued to open stay queued.
    pub fn sync(
        &mut self,
        scales: Vec<Scale>,
        instruments: Vec<(String, Scale)>,
        active_book: Option<Book>,
    ) {
        self.scales = scales;
        self.instruments = instruments;
        self.active_book = active_book;
    }

    pub fn take_opened(&mut self) -> Vec<(Book, String)> {
        std::mem::take(&mut self.opened)
    }
}

impl PipelineHost for SessionBinding {
    fn scale_names(&self) -> Vec<String> {
        self.scales
            .iter()
            .map(|scale| scale.name().to_string())
            .collect()
    }

    fn scale(&self, name: &str) -> Option<Scale> {
        self.scales
            .iter()
            .find(|scale| scale.name() == name)
            .cloned()
    }

    fn instrument_names(&self) -> Vec<String> {
        self.instruments
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    }

    fn instrument_scale(&self, name: &str) -> Result<Scale, String> {
        self.instruments
            .iter()
            .find(|(instrument, _)| instrument == name)
            .map(|(_, scale)| scale.clone())
            .ok_or_else(|| format!("instrument {name} not found"))
    }

    fn read_book(&self, path: &Path) -> Result<Book, String> {
        read_book_file(path)
    }

    fn active_book(&self) -> Option<Book> {
        self.active_book.clone()
    }

    fn open_book(&mut self, book: Book, instrument: &str) -> Result<OpenOutcome, String> {
        self.opened.push((book, instrument.to_string()));
        Ok(OpenOutcome::Shown)
    }
}

/// Folder of scales and instruments, with nowhere to open a book window.
#[derive(Clone, Debug, Default)]
pub struct FolderHost {
    root: Option<PathBuf>,
    opened: Vec<(Book, String)>,
}

impl FolderHost {
    pub fn new(root: Option<PathBuf>) -> Self {
        Self {
            root,
            opened: Vec::new(),
        }
    }

    pub fn opened(&self) -> &[(Book, String)] {
        &self.opened
    }
}

impl PipelineHost for FolderHost {
    fn scale_names(&self) -> Vec<String> {
        self.library_scales()
            .into_iter()
            .map(|scale| scale.name().to_string())
            .collect()
    }

    fn scale(&self, name: &str) -> Option<Scale> {
        self.library_scales()
            .into_iter()
            .find(|scale| scale.name() == name)
    }

    fn instrument_names(&self) -> Vec<String> {
        self.library_instruments()
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    fn instrument_scale(&self, name: &str) -> Result<Scale, String> {
        self.library_instruments()
            .into_iter()
            .find(|(instrument, _)| instrument == name)
            .map(|(_, scale)| scale)
            .ok_or_else(|| format!("instrument {name} not found"))
    }

    fn read_book(&self, path: &Path) -> Result<Book, String> {
        read_book_file(path)
    }

    fn active_book(&self) -> Option<Book> {
        None
    }

    fn open_book(&mut self, book: Book, instrument: &str) -> Result<OpenOutcome, String> {
        self.opened.push((book, instrument.to_string()));
        Ok(OpenOutcome::Stored)
    }
}

impl FolderHost {
    fn library_scales(&self) -> Vec<Scale> {
        let Some(root) = self.root.as_ref() else {
            return Vec::new();
        };
        let Ok(library) = aprint_repository::Library::read(root) else {
            return Vec::new();
        };
        library.scales().unwrap_or_default()
    }

    fn library_instruments(&self) -> Vec<(String, Scale)> {
        let Some(root) = self.root.as_ref() else {
            return Vec::new();
        };
        let Ok(library) = aprint_repository::Library::read(root) else {
            return Vec::new();
        };
        library
            .instruments()
            .unwrap_or_default()
            .into_iter()
            .map(|installed| (installed.instrument.name, installed.instrument.scale))
            .collect()
    }
}
