//! Flat light chrome for the studio and the instrument editor.
//!
//! Panels read these roles. The book canvas keeps its own ink.

use eframe::egui;

pub const SPACE_XS: i8 = 4;
pub const SPACE_SM: i8 = 8;
pub const SPACE_MD: i8 = 12;
pub const SPACE_LG: i8 = 16;
/// Largest step of the spacing scale. No panel uses it yet; the spacing test keeps it.
#[cfg_attr(not(test), allow(dead_code))]
pub const SPACE_XL: i8 = 24;

/// Two form columns when the page is at least this wide.
/// The scale page now uses tabs; the token stays for the next two-column form.
#[allow(dead_code)]
pub const WIDE: f32 = 880.0;

pub const PANEL: egui::Color32 = egui::Color32::from_rgb(245, 243, 238);
pub const WINDOW: egui::Color32 = egui::Color32::from_rgb(250, 248, 244);
pub const TEXT: egui::Color32 = egui::Color32::from_rgb(28, 28, 28);
pub const STROKE: egui::Color32 = egui::Color32::from_rgb(196, 190, 180);
pub const FIELD: egui::Color32 = egui::Color32::from_rgb(255, 255, 255);
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(20, 80, 160);
pub const ERROR: egui::Color32 = egui::Color32::from_rgb(140, 32, 24);
pub const ERROR_PLATE: egui::Color32 = egui::Color32::from_rgb(255, 236, 232);

const BUTTON: egui::Color32 = egui::Color32::from_rgb(236, 232, 224);
const BUTTON_HOVER: egui::Color32 = egui::Color32::from_rgb(228, 223, 214);
const BUTTON_ACTIVE: egui::Color32 = egui::Color32::from_rgb(220, 214, 204);

pub fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    ctx.set_visuals(visuals());
    ctx.all_styles_mut(apply);
    crate::icons::install(ctx);
    crate::score_symbols::install(ctx);
}

pub fn visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = PANEL;
    visuals.window_fill = WINDOW;
    visuals.extreme_bg_color = FIELD;
    visuals.faint_bg_color = BUTTON;
    visuals.error_fg_color = ERROR;
    visuals.warn_fg_color = egui::Color32::from_rgb(160, 90, 10);
    visuals.selection.bg_fill = egui::Color32::from_rgb(214, 226, 242);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.button_frame = true;
    visuals.interact_cursor = None;
    let hairline = egui::Stroke::new(1.0_f32, STROKE);
    let text = egui::Stroke::new(1.0_f32, TEXT);
    for widgets in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widgets.bg_stroke = hairline;
        widgets.fg_stroke = text;
        widgets.corner_radius = egui::CornerRadius::same(2);
        widgets.expansion = 0.0;
    }
    visuals.widgets.inactive.weak_bg_fill = BUTTON;
    visuals.widgets.hovered.weak_bg_fill = BUTTON_HOVER;
    visuals.widgets.active.weak_bg_fill = BUTTON_ACTIVE;
    visuals.widgets.open.weak_bg_fill = BUTTON_HOVER;
    // A scale form is not a table. Odd rows stay the panel color.
    visuals.grid.striped = false;
    visuals
}

/// Title strip of a floating window.
///
/// The body keeps [`apply`]'s window margin. The strip uses `SPACE_XS` above
/// and below the title, so the bar stays short.
pub fn title_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::window(style).inner_margin(egui::Margin::symmetric(SPACE_MD, SPACE_XS))
}

/// A floating window with the short title strip.
pub fn floating<'a>(title: impl egui::IntoAtoms<'a>, ctx: &egui::Context) -> egui::Window<'a> {
    egui::Window::new(title).title_frame(title_frame(&ctx.global_style()))
}

pub fn apply(style: &mut egui::Style) {
    style.spacing.item_spacing = egui::vec2(f32::from(SPACE_SM), 6.0);
    // Scroll areas otherwise fade their edges. That fade is a gradient.
    style.spacing.scroll.fade.strength = 0.0;
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.interact_size.y = 28.0;
    style.spacing.window_margin = egui::Margin::same(SPACE_MD);
    style.text_styles = [
        (
            egui::TextStyle::Heading,
            egui::FontId::new(18.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Body,
            egui::FontId::new(14.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Button,
            egui::FontId::new(14.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Small,
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Monospace,
            egui::FontId::new(13.0, egui::FontFamily::Monospace),
        ),
    ]
    .into();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_scale_is_the_steps() {
        assert_eq!(
            [SPACE_XS, SPACE_SM, SPACE_MD, SPACE_LG, SPACE_XL],
            [4, 8, 12, 16, 24]
        );
    }

    #[test]
    fn visuals_are_the_light_theme() {
        let visuals = visuals();
        assert!(!visuals.dark_mode);
        assert!(visuals.button_frame);
        assert!(visuals.interact_cursor.is_none());
        assert_eq!(visuals.panel_fill, PANEL);
        assert_eq!(visuals.window_fill, WINDOW);
        assert_eq!(visuals.error_fg_color, ERROR);
        assert_eq!(visuals.selection.stroke.color, ACCENT);
        assert_eq!(visuals.widgets.inactive.expansion, 0.0);
        assert!(!visuals.grid.striped);
    }

    #[test]
    fn scroll_edges_are_not_faded() {
        let mut style = egui::Style::default();
        apply(&mut style);
        assert_eq!(style.spacing.scroll.fade.strength, 0.0);
    }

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
