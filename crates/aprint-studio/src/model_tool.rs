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
}

impl ModelTools {
    pub fn new() -> Self {
        Self {
            binding: Arc::new(Mutex::new(SessionBinding::default())),
            editors: Vec::new(),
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

    pub fn first_window_id(&self) -> Option<u64> {
        self.editors.first().map(|editor| editor.window_id())
    }

    pub fn captures_keys(&self) -> bool {
        self.editors.iter().any(|editor| editor.captures_keys())
    }

    pub fn sync(
        &self,
        scales: Vec<Scale>,
        instruments: Vec<(String, Scale)>,
        active: Option<Book>,
    ) {
        if self.editors.is_empty() {
            return;
        }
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
