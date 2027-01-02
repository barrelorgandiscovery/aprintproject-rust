//! Services a processor or a script may call.
//!
//! The trait is the whole binding. [`SessionBinding`] is what the studio fills
//! from the open repository, the active book, and the list of books to show.
//! [`FolderHost`] is the same binding with no book window.
//! [`InMemoryModel`] is the scale and instrument snapshot those hosts keep, so
//! drawing a concentrator does not open the repository again.

use std::collections::HashSet;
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

    /// Folder of scales and instruments, when this host keeps one.
    fn repository(&self) -> Option<PathBuf> {
        None
    }

    /// Points the host at a repository folder. `None` clears it.
    fn set_repository(&mut self, root: Option<PathBuf>) -> Result<(), String> {
        let _ = root;
        Err("this window does not choose a repository folder".into())
    }

    /// Books [`Self::open_book`] queued since the last take.
    fn take_opened(&mut self) -> Vec<(Book, String)> {
        Vec::new()
    }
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

/// Scales and instruments kept in memory for the graph editor.
///
/// A folder is read when the host is pointed at it. Later name and scale
/// lookups use this snapshot.
#[derive(Clone, Debug, Default)]
pub struct InMemoryModel {
    scales: Vec<Scale>,
    instruments: Vec<(String, Scale)>,
}

impl InMemoryModel {
    /// Reads the folder once: loose scales, then each instrument scale.
    pub fn from_folder(root: &Path) -> Self {
        Self {
            scales: library_scales(root),
            instruments: library_instruments(root),
        }
    }

    /// Snapshot the studio already holds. Instrument scales stay available
    /// under the scale name, the same way a folder listing does.
    pub fn from_snapshot(scales: Vec<Scale>, instruments: Vec<(String, Scale)>) -> Self {
        Self {
            scales,
            instruments,
        }
    }

    pub fn scales(&self) -> &[Scale] {
        &self.scales
    }

    pub fn instruments(&self) -> &[(String, Scale)] {
        &self.instruments
    }

    pub fn scale_names(&self) -> Vec<String> {
        merged_scale_names(&self.scales, &self.instruments)
    }

    pub fn scale(&self, name: &str) -> Option<Scale> {
        find_scale(&self.scales, &self.instruments, name).cloned()
    }

    pub fn instrument_names(&self) -> Vec<String> {
        self.instruments
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn instrument_scale(&self, name: &str) -> Result<Scale, String> {
        self.instruments
            .iter()
            .find(|(instrument, _)| instrument == name)
            .map(|(_, scale)| scale.clone())
            .ok_or_else(|| format!("instrument {name} not found"))
    }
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
    /// Folder the studio is using. The snapshot in [`Self::scales`] and
    /// [`Self::instruments`] is copied from the open session, not read again
    /// on every Lua callback.
    repository: Option<PathBuf>,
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

    /// Records the folder path. Scales and instruments stay as last synced.
    ///
    /// [`PipelineHost::set_repository`] reads every instrument bundle. A canvas
    /// tool must not do that on each pointer move.
    pub fn remember_repository(&mut self, root: Option<PathBuf>) {
        self.repository = root;
    }
}

impl PipelineHost for SessionBinding {
    fn scale_names(&self) -> Vec<String> {
        merged_scale_names(&self.scales, &self.instruments)
    }

    fn scale(&self, name: &str) -> Option<Scale> {
        find_scale(&self.scales, &self.instruments, name).cloned()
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

    fn repository(&self) -> Option<PathBuf> {
        self.repository.clone()
    }

    fn set_repository(&mut self, root: Option<PathBuf>) -> Result<(), String> {
        if let Some(path) = &root {
            accept_repository(path)?;
            let model = InMemoryModel::from_folder(path);
            self.scales = model.scales;
            self.instruments = model.instruments;
        }
        self.repository = root;
        Ok(())
    }

    fn take_opened(&mut self) -> Vec<(Book, String)> {
        std::mem::take(&mut self.opened)
    }
}

/// Folder of scales and instruments, with nowhere to open a book window.
///
/// The folder is read into [`InMemoryModel`] when the host is created or
/// pointed at another path. Drawing then uses that snapshot.
#[derive(Clone, Debug, Default)]
pub struct FolderHost {
    root: Option<PathBuf>,
    model: InMemoryModel,
    opened: Vec<(Book, String)>,
}

impl FolderHost {
    pub fn new(root: Option<PathBuf>) -> Self {
        let model = root
            .as_ref()
            .map(|path| InMemoryModel::from_folder(path))
            .unwrap_or_default();
        Self {
            root,
            model,
            opened: Vec::new(),
        }
    }

    pub fn opened(&self) -> &[(Book, String)] {
        &self.opened
    }

    pub fn model(&self) -> &InMemoryModel {
        &self.model
    }
}

impl PipelineHost for FolderHost {
    fn scale_names(&self) -> Vec<String> {
        self.model.scale_names()
    }

    fn scale(&self, name: &str) -> Option<Scale> {
        self.model.scale(name)
    }

    fn instrument_names(&self) -> Vec<String> {
        self.model.instrument_names()
    }

    fn instrument_scale(&self, name: &str) -> Result<Scale, String> {
        if self.root.is_none() {
            return Err(format!("instrument {name} not found"));
        }
        self.model.instrument_scale(name)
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

    fn repository(&self) -> Option<PathBuf> {
        self.root.clone()
    }

    fn set_repository(&mut self, root: Option<PathBuf>) -> Result<(), String> {
        if let Some(path) = &root {
            accept_repository(path)?;
        }
        self.model = root
            .as_ref()
            .map(|path| InMemoryModel::from_folder(path))
            .unwrap_or_default();
        self.root = root;
        Ok(())
    }

    fn take_opened(&mut self) -> Vec<(Book, String)> {
        std::mem::take(&mut self.opened)
    }
}

fn accept_repository(root: &Path) -> Result<(), String> {
    if !root.is_dir() {
        return Err(format!("{} is not a directory", root.display()));
    }
    let library = aprint_repository::Library::read(root).map_err(|err| err.to_string())?;
    library.scales().map_err(|err| err.to_string())?;
    Ok(())
}

/// Scales a concentrator or a distributor can pick.
///
/// Loose `.gamme` files come first. The shipped repository is a folder of
/// `.instrumentbundle` files and has no `scales/` directory, so the scale
/// stored on each instrument is listed too. A name that appears twice is kept
/// once.
fn library_scales(root: &Path) -> Vec<Scale> {
    let Ok(library) = aprint_repository::Library::read(root) else {
        return Vec::new();
    };
    let mut scales = library.scales().unwrap_or_default();
    let mut seen: HashSet<String> = scales
        .iter()
        .map(|scale| scale.name().to_string())
        .collect();
    if let Ok(instruments) = library.instruments() {
        for installed in instruments {
            let scale = installed.instrument.scale;
            if seen.insert(scale.name().to_string()) {
                scales.push(scale);
            }
        }
    }
    scales
}

fn merged_scale_names(scales: &[Scale], instruments: &[(String, Scale)]) -> Vec<String> {
    let mut names = Vec::new();
    let mut seen = HashSet::new();
    for scale in scales {
        if seen.insert(scale.name().to_string()) {
            names.push(scale.name().to_string());
        }
    }
    for (_, scale) in instruments {
        if seen.insert(scale.name().to_string()) {
            names.push(scale.name().to_string());
        }
    }
    names
}

fn find_scale<'a>(
    scales: &'a [Scale],
    instruments: &'a [(String, Scale)],
    name: &str,
) -> Option<&'a Scale> {
    scales
        .iter()
        .find(|scale| scale.name() == name)
        .or_else(|| {
            instruments
                .iter()
                .find(|(_, scale)| scale.name() == name)
                .map(|(_, scale)| scale)
        })
}

fn library_instruments(root: &Path) -> Vec<(String, Scale)> {
    aprint_repository::Library::read(root)
        .ok()
        .and_then(|library| library.instruments().ok())
        .unwrap_or_default()
        .into_iter()
        .map(|installed| (installed.instrument.name, installed.instrument.scale))
        .collect()
}
