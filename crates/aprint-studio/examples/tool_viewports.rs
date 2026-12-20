//! Opens a root window and one child viewport, then exits.
//!
//! Desktop: the child must be a real OS window (`ViewportClass::Immediate`).
//! The process prints the class and the viewport count, then closes.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

#[cfg(not(target_arch = "wasm32"))]
use eframe::egui;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    let saw_native = Arc::new(AtomicBool::new(false));
    let viewport_count = Arc::new(AtomicUsize::new(0));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("APrint tool viewport probe")
            .with_inner_size([480.0, 240.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "APrint tool viewport probe",
        options,
        Box::new({
            let saw_native = Arc::clone(&saw_native);
            let viewport_count = Arc::clone(&viewport_count);
            move |_cc| {
                Ok(Box::new(Probe {
                    saw_native,
                    viewport_count,
                    frames: 0,
                }))
            }
        }),
    )?;
    let native = saw_native.load(Ordering::Relaxed);
    let count = viewport_count.load(Ordering::Relaxed);
    println!("native_child={native} viewports={count}");
    if native && count >= 2 {
        Ok(())
    } else {
        Err(eframe::Error::AppCreation(
            format!(
                "expected a native child viewport, got native_child={native} viewports={count}"
            )
            .into(),
        ))
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct Probe {
    saw_native: Arc<AtomicBool>,
    viewport_count: Arc<AtomicUsize>,
    frames: u32,
}

#[cfg(not(target_arch = "wasm32"))]
impl eframe::App for Probe {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frames = self.frames.saturating_add(1);
        ui.label("Root window");
        ui.ctx().show_viewport_immediate(
            egui::ViewportId::from_hash_of("aprint-tool-probe"),
            egui::ViewportBuilder::default()
                .with_title("APrint tool child")
                .with_app_id("aprint-studio")
                .with_inner_size([320.0, 160.0]),
            |ui, class| {
                if class == egui::ViewportClass::Immediate {
                    self.saw_native.store(true, Ordering::Relaxed);
                }
                let class_name = match class {
                    egui::ViewportClass::Immediate => "Immediate",
                    egui::ViewportClass::Deferred => "Deferred",
                    egui::ViewportClass::EmbeddedWindow => "EmbeddedWindow",
                    egui::ViewportClass::Root => "Root",
                };
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.label(format!("child class: {class_name}"));
                });
            },
        );
        let count = ui.input(|input| input.raw.viewports.len());
        self.viewport_count.store(count, Ordering::Relaxed);
        ui.label(format!("viewports: {count}"));
        if self.frames > 8 && self.saw_native.load(Ordering::Relaxed) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.frames > 120 {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ui.ctx().request_repaint();
    }
}
