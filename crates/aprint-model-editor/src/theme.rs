//! Model-editor chrome. Tokens and install live in `aprint-theme`.

use eframe::egui;

pub use aprint_theme::{
    floating, ACCENT, ERROR, ERROR_PLATE, FIELD, PANEL, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS,
    STROKE, TEXT, WINDOW,
};

pub fn install(ctx: &egui::Context) {
    aprint_theme::install(ctx);
    crate::icons::install(ctx);
}

pub fn section(ui: &mut egui::Ui, title: &str, hint: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::group(ui.style())
        .fill(WINDOW)
        .inner_margin(SPACE_MD)
        .corner_radius(4)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(aprint_theme::section_title(title));
            if !hint.is_empty() {
                ui.label(egui::RichText::new(hint).small().weak());
            }
            ui.add_space(f32::from(SPACE_SM));
            body(ui);
        });
}

pub fn hint_line(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).small().weak());
}

pub fn error_banner(ui: &mut egui::Ui, text: &str) {
    egui::Frame::new()
        .fill(ERROR_PLATE)
        .stroke(egui::Stroke::new(1.0, ERROR))
        .corner_radius(4)
        .inner_margin(SPACE_SM)
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).color(ERROR));
        });
}

pub fn primary_command(ui: &mut egui::Ui, enabled: bool, icon: char, text: &str) -> egui::Response {
    let label = crate::icons::labeled(ui, icon, text, egui::Color32::WHITE);
    ui.add_enabled(
        enabled,
        egui::Button::new(label)
            .fill(ACCENT)
            .stroke(egui::Stroke::new(1.0, ACCENT)),
    )
}

pub fn command(ui: &mut egui::Ui, enabled: bool, icon: char, text: &str) -> egui::Response {
    let label = crate::icons::labeled(ui, icon, text, egui::Color32::PLACEHOLDER);
    ui.add_enabled(enabled, egui::Button::new(label))
}

pub fn danger(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    let error = ui.visuals().error_fg_color;
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::RichText::new(text).color(error))
            .stroke(egui::Stroke::new(1.0, error)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_theme::{apply, title_frame, visuals};

    #[test]
    fn title_bar_is_shorter_than_the_window_body() {
        let mut style = egui::Style {
            visuals: visuals(),
            ..Default::default()
        };
        apply(&mut style);
        let title = title_frame(&style);
        let body = egui::Frame::window(&style);
        assert_eq!(title.inner_margin.top, SPACE_XS);
        assert_eq!(title.inner_margin.bottom, SPACE_XS);
        assert_eq!(title.inner_margin.left, SPACE_MD);
        assert_eq!(title.inner_margin.right, SPACE_MD);
        assert!(title.inner_margin.top < body.inner_margin.top);
        assert_eq!(title.fill, body.fill);
    }
}
