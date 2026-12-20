//! Model editor window.
//!
//! The graph and the script host live in `aprint-pipeline`, which has no
//! widgets. This crate draws that graph. [`run`] opens it on its own.
//! [`ModelEditor::ui`] draws it inside another egui window, with a
//! [`aprint_pipeline::HostHandle`] the application fills in.

mod editor;
mod i18n;
mod icons;
mod theme;

pub use aprint_pipeline::{share, OpenOutcome, PipelineHost, SessionBinding};
pub use editor::ModelEditor;
pub use i18n::Language;

use std::path::PathBuf;

use aprint_pipeline::FolderHost;

/// Opens the model editor in its own window.
///
/// `repository` is a folder of scales and instruments. The window does not
/// choose that folder. With no folder, blocks that need a scale or an
/// instrument stay unconfigured. A book the graph opens is kept by the host,
/// because this window is not the book window.
#[cfg(not(target_arch = "wasm32"))]
pub fn run(
    repository: Option<PathBuf>,
    model: Option<PathBuf>,
    language: Option<&str>,
) -> eframe::Result<()> {
    let host = share(FolderHost::new(repository));
    let mut editor = ModelEditor::new(host);
    if let Some(code) = language {
        editor.set_language(code);
    }
    if let Some(path) = &model {
        if let Err(err) = editor.load_path(path) {
            eprintln!("{err}");
        }
    }
    let title = editor.title();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            surface: eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY,
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native(
        &title,
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(App { editor }))
        }),
    )
}

struct App {
    editor: ModelEditor,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        // The root ui has no margin. Inset the editor the same way a studio window does.
        eframe::egui::Frame::new()
            .fill(theme::WINDOW)
            .inner_margin(theme::SPACE_MD)
            .show(ui, |ui| self.editor.ui(ui));
    }
}
