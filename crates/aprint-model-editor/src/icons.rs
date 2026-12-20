//! Phosphor Regular, the same face the studio loads.

use eframe::egui;

pub const FAMILY: &str = "aprint-icons";

const FONT: &[u8] = include_bytes!("../../aprint-studio/assets/icons/Phosphor.ttf");

const ICON_OVER_TEXT: f32 = 2.0;

pub const NEW: char = '\u{E236}';
pub const OPEN: char = '\u{E232}';
pub const SAVE: char = '\u{E248}';
pub const UNDO: char = '\u{E08A}';
pub const REDO: char = '\u{E08C}';
pub const COPY: char = '\u{E1CA}';
pub const CUT: char = '\u{EAE0}';
pub const PASTE: char = '\u{E198}';
pub const ZOOM_IN: char = '\u{E310}';
pub const ZOOM_OUT: char = '\u{E30E}';
pub const ACTUAL: char = '\u{E626}';
pub const LAYOUT: char = '\u{E67C}';
pub const RUN: char = '\u{E3D0}';
pub const STOP: char = '\u{E46C}';

pub fn install(ctx: &egui::Context) {
    ctx.add_font(egui::epaint::text::FontInsert::new(
        "Phosphor",
        egui::FontData::from_static(FONT),
        vec![egui::epaint::text::InsertFontFamily {
            family: egui::FontFamily::Name(FAMILY.into()),
            priority: egui::epaint::text::FontPriority::Highest,
        }],
    ));
}

pub fn labeled(ui: &egui::Ui, icon: char, label: &str, color: egui::Color32) -> egui::WidgetText {
    let word = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Button)
        .cloned()
        .unwrap_or_else(|| egui::FontId::new(14.0, egui::FontFamily::Proportional));
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &icon.to_string(),
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::new(
                word.size + ICON_OVER_TEXT,
                egui::FontFamily::Name(FAMILY.into()),
            ),
            color,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    if !label.is_empty() {
        job.append(
            label,
            f32::from(crate::theme::SPACE_XS),
            egui::TextFormat {
                font_id: word,
                color,
                valign: egui::Align::Center,
                ..Default::default()
            },
        );
    }
    job.into()
}
