//! Standalone instrument-editor window.
//!
//! The panel is [`crate::InstrumentEditor`]. This frame is only the host, so
//! the studio can show the same panel inside its own window.

use eframe::egui;

use crate::instrument_editor::InstrumentEditor;

pub fn run(editor: InstrumentEditor) -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(editor.title())
            .with_inner_size([1100.0, 760.0]),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            surface: eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY,
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native(
        "APrint Instrument",
        options,
        Box::new(move |cc| {
            crate::theme::install(&cc.egui_ctx);
            Ok(Box::new(InstrumentApp { editor }))
        }),
    )
}

struct InstrumentApp {
    editor: InstrumentEditor,
}

impl eframe::App for InstrumentApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.send_viewport_cmd(egui::ViewportCommand::Title(self.editor.title()));
        egui::CentralPanel::default().show(ui, |ui| {
            self.editor
                .ui(ui, crate::instrument_editor::InstrumentWindow::Standalone);
        });
    }
}
