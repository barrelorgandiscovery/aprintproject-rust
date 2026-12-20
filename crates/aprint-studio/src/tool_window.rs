//! Host a studio tool in its own window.
//!
//! Desktop eframe turns each viewport into a real OS window, which the person
//! can move to another screen. The browser cannot open those windows, so the
//! same call draws a floating window inside the studio canvas.

use eframe::egui;

/// Wayland groups the tool windows with the studio under this application id.
const APP_ID: &str = "aprint-studio";

/// Smallest tool window. A tool that needs more room sets its own inner size.
const MIN_INNER: [f32; 2] = [480.0, 320.0];

/// True when this context can open a separate OS window.
pub fn native_windows(ctx: &egui::Context) -> bool {
    !cfg!(target_arch = "wasm32") && !ctx.embed_viewports()
}

/// Shows `body` in a tool window.
///
/// `open` stays true while the window is shown. The close button, on a
/// floating window or on a native window, sets it to false. When
/// `close_allowed` is false, a native close request is cancelled and `open`
/// stays true.
///
/// Returns true when a native close was cancelled.
pub fn show(
    ctx: &egui::Context,
    id: impl std::hash::Hash + std::fmt::Debug,
    title: impl Into<String>,
    inner_size: [f32; 2],
    open: &mut bool,
    close_allowed: bool,
    mut body: impl FnMut(&mut egui::Ui),
) -> bool {
    if !*open {
        return false;
    }
    let title = title.into();
    if native_windows(ctx) {
        show_native(ctx, id, title, inner_size, open, close_allowed, &mut body)
    } else {
        show_embedded(ctx, id, title, inner_size, open, &mut body);
        false
    }
}

fn show_embedded(
    ctx: &egui::Context,
    id: impl std::hash::Hash + std::fmt::Debug,
    title: String,
    inner_size: [f32; 2],
    open: &mut bool,
    body: &mut impl FnMut(&mut egui::Ui),
) {
    crate::theme::floating(title, ctx)
        .id(egui::Id::unique(id))
        .open(open)
        .default_size(inner_size)
        .min_size(MIN_INNER)
        .resizable(true)
        .show(ctx, |ui| body(ui));
}

fn show_native(
    ctx: &egui::Context,
    id: impl std::hash::Hash + std::fmt::Debug,
    title: String,
    inner_size: [f32; 2],
    open: &mut bool,
    close_allowed: bool,
    body: &mut impl FnMut(&mut egui::Ui),
) -> bool {
    let viewport_id = egui::ViewportId::from_hash_of(&id);
    let mut close_requested = false;
    ctx.show_viewport_immediate(
        viewport_id,
        egui::ViewportBuilder::default()
            .with_title(title.clone())
            .with_app_id(APP_ID)
            .with_inner_size(inner_size)
            .with_min_inner_size(MIN_INNER)
            .with_clamp_size_to_monitor_size(true),
        |ui, _class| {
            ui.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            egui::CentralPanel::default().show(ui, |ui| body(ui));
            if ui.input(|input| input.viewport().close_requested()) {
                close_requested = true;
                if !close_allowed {
                    ui.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }
        },
    );
    if close_requested && close_allowed {
        *open = false;
        false
    } else {
        close_requested && !close_allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_context_keeps_tools_inside_the_parent() {
        let ctx = egui::Context::default();
        assert!(ctx.embed_viewports());
        assert!(!native_windows(&ctx));
    }

    #[test]
    fn embedded_tool_window_draws_its_body() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut open = true;
        let mut drew = false;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            show(
                ui.ctx(),
                "aprint-tool-window-test",
                "Tool",
                [640.0, 400.0],
                &mut open,
                true,
                |_ui| drew = true,
            );
        });
        output.textures_delta.clear();
        assert!(drew);
        assert!(open);
    }

    #[test]
    fn a_closed_flag_skips_the_body() {
        let ctx = egui::Context::default();
        let mut open = false;
        let mut drew = false;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            show(
                ui.ctx(),
                "aprint-tool-window-closed",
                "Tool",
                [640.0, 400.0],
                &mut open,
                true,
                |_ui| drew = true,
            );
        });
        output.textures_delta.clear();
        assert!(!drew);
    }
}
