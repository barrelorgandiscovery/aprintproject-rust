//! Shared layout for the scale and instrument editors.
//!
//! Sections, hints, and note names follow the same rules in both windows:
//! group a task in one frame, say what the group is for, and show a note as
//! a name and a MIDI number together. A section fills the width it is given,
//! so a column of sections uses that column instead of shrinking to the text.

use eframe::egui;

use crate::theme;

/// A titled block. `hint` is one sentence under the title.
pub fn section(ui: &mut egui::Ui, title: &str, hint: &str, body: impl FnOnce(&mut egui::Ui)) {
    fill_frame(ui, |ui| {
        ui.strong(title);
        if !hint.is_empty() {
            hint_line(ui, hint);
        }
        ui.add_space(f32::from(theme::SPACE_SM));
        body(ui);
    });
}

/// A framed block that fills the width offered by its parent.
pub fn fill_frame(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::group(ui.style())
        .fill(theme::WINDOW)
        .inner_margin(theme::SPACE_MD)
        .corner_radius(4)
        .show(ui, |ui| {
            let width = ui.available_width();
            if width.is_finite() {
                ui.set_min_width(width);
            }
            body(ui);
        });
}

pub fn hint_line(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).small().weak());
}

/// The one filled action in a toolbar or section.
pub fn primary_button(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::RichText::new(text).color(egui::Color32::WHITE))
            .fill(theme::ACCENT)
            .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT)),
    )
}

/// A destructive action. It stays a button, and it is not the filled one.
pub fn danger_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let error = ui.visuals().error_fg_color;
    ui.add(
        egui::Button::new(egui::RichText::new(text).color(error))
            .stroke(egui::Stroke::new(1.0_f32, error)),
    )
}

/// A problem the user can act on. Shown above the form it belongs to.
pub fn error_banner(ui: &mut egui::Ui, text: &str) {
    if text.is_empty() {
        return;
    }
    let color = ui.visuals().error_fg_color;
    egui::Frame::new()
        .fill(theme::ERROR_PLATE)
        .inner_margin(theme::SPACE_SM)
        .corner_radius(4)
        .stroke(egui::Stroke::new(1.0_f32, color))
        .show(ui, |ui| {
            let width = ui.available_width();
            if width.is_finite() {
                ui.set_min_width(width);
            }
            ui.colored_label(color, text);
        });
    ui.add_space(f32::from(theme::SPACE_SM));
}

pub fn status_line(ui: &mut egui::Ui, text: &str, error: bool) {
    if text.is_empty() {
        ui.label(" ");
        return;
    }
    if error {
        ui.colored_label(ui.visuals().error_fg_color, text);
    } else {
        ui.label(text);
    }
}

/// How many `card`-wide columns fit. At most three, so a wide window stays readable.
pub fn column_count(available: f32, card: f32) -> usize {
    if !available.is_finite() || card <= 0.0 {
        return 1;
    }
    let gap = f32::from(theme::SPACE_SM);
    let mut count = 1usize;
    while count < 3 {
        let next = count + 1;
        let needed = card * next as f32 + gap * (next - 1) as f32;
        if available + 0.5 < needed {
            break;
        }
        count = next;
    }
    count
}

/// Lay `count` items across as many columns as `card` allows.
pub fn columns_for(
    ui: &mut egui::Ui,
    card: f32,
    count: usize,
    mut item: impl FnMut(&mut egui::Ui, usize),
) {
    if count == 0 {
        return;
    }
    let columns = column_count(ui.available_width(), card).min(count);
    if columns <= 1 {
        for index in 0..count {
            item(ui, index);
        }
        return;
    }
    ui.columns(columns, |cols| {
        for index in 0..count {
            item(&mut cols[index % columns], index);
        }
    });
}

/// `C5 (60)`. The name and the number stay together so neither is a bare code.
pub fn note_text(midi: u8) -> String {
    format!("{} ({midi})", aprint_kernel::midi_label(i32::from(midi)))
}

/// What a sample group key means on the sound page.
pub fn sound_group_hint(key: &str) -> String {
    if key == "DEFAULT" {
        return "Plays on every note.".into();
    }
    if let Some(group) = key.strip_suffix("-DEFAULT") {
        return format!("Plays on every note of {group}.");
    }
    if let Some((group, stop)) = key.split_once('-') {
        return format!("Plays on {group} while {stop} is on.");
    }
    "Samples stored under this name.".into()
}

pub fn state_label(value: &str) -> &str {
    match value {
        "" => "Not set",
        "INPROGRESS" => "In progress",
        "COMPLETED" => "Completed",
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::column_count;

    #[test]
    fn column_count_follows_the_width() {
        assert_eq!(column_count(400.0, 360.0), 1);
        assert_eq!(column_count(800.0, 360.0), 2);
        assert_eq!(column_count(1200.0, 360.0), 3);
        assert_eq!(column_count(2000.0, 360.0), 3);
    }
}
