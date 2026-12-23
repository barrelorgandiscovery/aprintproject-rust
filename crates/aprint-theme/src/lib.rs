//! Shared light chrome for the studio, the instrument editor, and the model editor.
//!
//! Panels read these roles. The book canvas keeps its own ink.

use egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

/// Inter Regular. SIL Open Font License, see `assets/LICENSE-OFL.txt`.
const INTER: &[u8] = include_bytes!("../assets/Inter-Regular.ttf");

pub const SPACE_XS: i8 = 4;
pub const SPACE_SM: i8 = 8;
pub const SPACE_MD: i8 = 12;
pub const SPACE_LG: i8 = 16;
pub const SPACE_XL: i8 = 24;

/// Two form columns when the page is at least this wide.
pub const WIDE: f32 = 880.0;

/// Main background.
pub const PANEL: Color32 = Color32::from_rgb(0xF8, 0xFA, 0xFC);
/// Toolbar, sidebar, and floating windows.
pub const WINDOW: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
/// Desk behind the book and the score.
pub const WORKSPACE: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
pub const TEXT: Color32 = Color32::from_rgb(0x0F, 0x17, 0x2A);
pub const MUTED: Color32 = Color32::from_rgb(0x64, 0x74, 0x8B);
pub const STROKE: Color32 = Color32::from_rgb(0xE2, 0xE8, 0xF0);
pub const FIELD: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const ACCENT: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
pub const SUCCESS: Color32 = Color32::from_rgb(0x16, 0xA3, 0x4A);
pub const ERROR: Color32 = Color32::from_rgb(0xDC, 0x26, 0x26);
pub const ERROR_PLATE: Color32 = Color32::from_rgb(0xFE, 0xF2, 0xF2);

const HOVER: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
const ACTIVE: Color32 = Color32::from_rgb(0xE2, 0xE8, 0xF0);
const SELECT_FILL: Color32 = Color32::from_rgb(0xDB, 0xEA, 0xFE);

pub const RADIUS: u8 = 6;
pub const FONT_TOOLBAR: f32 = 13.0;
pub const FONT_SIDEBAR: f32 = 15.0;
pub const FONT_SECTION: f32 = 13.0;
pub const FONT_BODY: f32 = 14.0;
pub const FONT_STATUS: f32 = 12.0;

/// Loads Inter, the light visuals, and the spacing scale.
pub fn install(ctx: &egui::Context) {
    ctx.add_font(egui::epaint::text::FontInsert::new(
        "Inter",
        egui::FontData::from_static(INTER),
        vec![egui::epaint::text::InsertFontFamily {
            family: FontFamily::Proportional,
            priority: egui::epaint::text::FontPriority::Highest,
        }],
    ));
    ctx.set_theme(egui::Theme::Light);
    ctx.set_visuals(visuals());
    ctx.all_styles_mut(apply);
}

pub fn visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = PANEL;
    visuals.window_fill = WINDOW;
    visuals.extreme_bg_color = FIELD;
    visuals.faint_bg_color = HOVER;
    visuals.error_fg_color = ERROR;
    visuals.warn_fg_color = Color32::from_rgb(160, 90, 10);
    visuals.selection.bg_fill = SELECT_FILL;
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.button_frame = true;
    visuals.interact_cursor = None;
    visuals.disabled_alpha = 0.42;
    let hairline = Stroke::new(1.0_f32, STROKE);
    let text = Stroke::new(1.0_f32, TEXT);
    for widgets in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widgets.bg_stroke = hairline;
        widgets.fg_stroke = text;
        widgets.corner_radius = CornerRadius::same(RADIUS);
        widgets.expansion = 0.0;
    }
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, MUTED);
    visuals.widgets.inactive.weak_bg_fill = WINDOW;
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.bg_stroke = hairline;
    visuals.widgets.active.weak_bg_fill = ACTIVE;
    visuals.widgets.open.weak_bg_fill = HOVER;
    visuals.grid.striped = false;
    visuals
}

/// Title strip of a floating window.
pub fn title_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::window(style).inner_margin(egui::Margin::symmetric(SPACE_MD, SPACE_XS))
}

/// A floating window with the short title strip.
pub fn floating<'a>(title: impl egui::IntoAtoms<'a>, ctx: &egui::Context) -> egui::Window<'a> {
    egui::Window::new(title).title_frame(title_frame(&ctx.global_style()))
}

pub fn apply(style: &mut egui::Style) {
    style.spacing.item_spacing = egui::vec2(f32::from(SPACE_SM), f32::from(SPACE_SM));
    style.spacing.scroll.fade.strength = 0.0;
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.interact_size.y = 28.0;
    style.spacing.window_margin = egui::Margin::same(SPACE_MD);
    style.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(FONT_SIDEBAR, FontFamily::Proportional),
        ),
        (
            TextStyle::Body,
            FontId::new(FONT_BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Button,
            FontId::new(FONT_TOOLBAR, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(FONT_STATUS, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
    ]
    .into();
}

/// Quiet toolbar chrome: no idle border, a light hover, rounded corners.
pub fn toolbar_visuals(ui: &mut egui::Ui) {
    let widgets = &mut ui.visuals_mut().widgets;
    let idle = Stroke::NONE;
    widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    widgets.inactive.bg_fill = Color32::TRANSPARENT;
    widgets.inactive.bg_stroke = idle;
    widgets.hovered.weak_bg_fill = HOVER;
    widgets.hovered.bg_fill = HOVER;
    widgets.hovered.bg_stroke = idle;
    widgets.active.weak_bg_fill = ACTIVE;
    widgets.active.bg_fill = ACTIVE;
    widgets.active.bg_stroke = idle;
    widgets.open.bg_stroke = idle;
}

pub fn sidebar_heading(text: &str) -> egui::RichText {
    egui::RichText::new(text)
        .size(FONT_SIDEBAR)
        .strong()
        .color(TEXT)
}

pub fn section_title(text: &str) -> egui::RichText {
    egui::RichText::new(text)
        .size(FONT_SECTION)
        .strong()
        .color(TEXT)
}

pub fn status_text(text: &str) -> egui::RichText {
    egui::RichText::new(text).size(FONT_STATUS).color(MUTED)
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
    fn palette_matches_the_chrome_roles() {
        assert_eq!(PANEL, Color32::from_rgb(0xF8, 0xFA, 0xFC));
        assert_eq!(WINDOW, Color32::from_rgb(0xFF, 0xFF, 0xFF));
        assert_eq!(WORKSPACE, Color32::from_rgb(0xF1, 0xF5, 0xF9));
        assert_eq!(ACCENT, Color32::from_rgb(0x25, 0x63, 0xEB));
        assert_eq!(MUTED, Color32::from_rgb(0x64, 0x74, 0x8B));
        assert_eq!(STROKE, Color32::from_rgb(0xE2, 0xE8, 0xF0));
        assert_eq!(TEXT, Color32::from_rgb(0x0F, 0x17, 0x2A));
        assert_eq!(SUCCESS, Color32::from_rgb(0x16, 0xA3, 0x4A));
        assert_eq!(ERROR, Color32::from_rgb(0xDC, 0x26, 0x26));
    }

    #[test]
    fn type_sizes_follow_the_chrome_roles() {
        let mut style = egui::Style::default();
        apply(&mut style);
        assert_eq!(style.text_styles[&TextStyle::Button].size, FONT_TOOLBAR);
        assert_eq!(style.text_styles[&TextStyle::Heading].size, FONT_SIDEBAR);
        assert_eq!(style.text_styles[&TextStyle::Body].size, FONT_BODY);
        assert_eq!(style.text_styles[&TextStyle::Small].size, FONT_STATUS);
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
        assert_eq!(
            visuals.widgets.inactive.corner_radius,
            CornerRadius::same(RADIUS)
        );
        assert!(visuals.disabled_alpha < 0.5);
        assert!(!visuals.grid.striped);
    }

    #[test]
    fn inter_is_truetype() {
        assert_eq!(&INTER[..4], &[0, 1, 0, 0]);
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
        assert!(title.inner_margin.top < body.inner_margin.top);
    }
}
