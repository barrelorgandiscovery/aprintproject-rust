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
        ui.label(theme::section_title(title));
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

/// The one filled action on a toolbar. The icon and the word are white.
pub fn primary_command(ui: &mut egui::Ui, enabled: bool, icon: char, text: &str) -> egui::Response {
    let label = crate::icons::labeled_color(ui, icon, text, egui::Color32::WHITE);
    ui.add_enabled(
        enabled,
        egui::Button::new(label)
            .fill(theme::ACCENT)
            .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT)),
    )
}

/// A menu row or a toolbar command. Raised like any other button. The word stays.
pub fn command_button(ui: &mut egui::Ui, icon: char, label: &str) -> egui::Response {
    enabled_command(ui, true, icon, label)
}

/// A File submenu of recent paths. Returns the stored path the person chose.
///
/// The parent stays on screen when the list is empty, and the empty line says so.
/// Each row shows the file name. The hover text is the full path.
#[cfg(not(target_arch = "wasm32"))]
pub fn recent_menu(
    ui: &mut egui::Ui,
    icon: char,
    label: &str,
    empty: &str,
    paths: &[String],
) -> Option<String> {
    let mut chosen = None;
    let title = crate::icons::labeled(ui, icon, label);
    ui.menu_button(title, |ui| {
        if paths.is_empty() {
            ui.add_enabled(false, egui::Button::new(empty));
            return;
        }
        for path in paths {
            let name = recent_label(path, paths);
            if command_button(ui, icon, &name)
                .on_hover_text(path)
                .clicked()
            {
                chosen = Some(path.clone());
            }
        }
    });
    chosen
}

#[cfg(not(target_arch = "wasm32"))]
fn recent_label(path: &str, all: &[String]) -> String {
    let parsed = std::path::Path::new(path);
    let name = parsed
        .file_name()
        .and_then(|part| part.to_str())
        .filter(|part| !part.is_empty())
        .unwrap_or(path);
    let clash = all
        .iter()
        .filter(|other| std::path::Path::new(other).file_name() == parsed.file_name())
        .count()
        > 1;
    if clash {
        if let Some(parent) = parsed
            .parent()
            .and_then(|part| part.file_name())
            .and_then(|part| part.to_str())
        {
            return format!("{name} — {parent}");
        }
    }
    name.to_string()
}

/// A menu command. `shortcut` is the accelerator, drawn weak on the right.
pub fn menu_command(
    ui: &mut egui::Ui,
    enabled: bool,
    icon: char,
    label: &str,
    shortcut: Option<&egui::KeyboardShortcut>,
) -> egui::Response {
    let text = crate::icons::labeled(ui, icon, label);
    let mut button = egui::Button::new(text);
    if let Some(shortcut) = shortcut {
        button = button.shortcut_text(ui.ctx().format_shortcut(shortcut));
    }
    ui.add_enabled(enabled, button)
}

/// A toolbar command that stays on screen when it cannot run.
pub fn enabled_command(
    ui: &mut egui::Ui,
    enabled: bool,
    icon: char,
    label: &str,
) -> egui::Response {
    let label = crate::icons::labeled(ui, icon, label);
    ui.add_enabled(enabled, egui::Button::new(label))
}

/// One mode in a toolbar. The active mode uses the accent fill and a white label.
pub fn tool_button(ui: &mut egui::Ui, selected: bool, icon: char, label: &str) -> egui::Response {
    let radius = egui::CornerRadius::same(theme::RADIUS);
    if selected {
        let label = crate::icons::labeled_color(ui, icon, label, egui::Color32::WHITE);
        ui.add(
            egui::Button::new(label)
                .fill(theme::ACCENT)
                .stroke(egui::Stroke::NONE)
                .corner_radius(radius),
        )
    } else {
        let label = crate::icons::labeled(ui, icon, label);
        ui.add(
            egui::Button::new(label)
                .stroke(egui::Stroke::NONE)
                .corner_radius(radius),
        )
    }
}

/// egui paints the toolbar separator in a slot of this width.
const SEPARATOR_SPACING: f32 = 6.0;

/// A row of command groups. `id_salt` is unique per toolbar.
///
/// Groups stay in the order they are added. A group that does not fit the
/// space left on the row starts the next line. The separator is drawn between
/// groups that share a line. A group wider than the window wraps its own controls.
///
/// Call [`Toolbar::group`] in the same order every frame.
pub fn toolbar(ui: &mut egui::Ui, id_salt: &'static str, body: impl FnOnce(&mut Toolbar<'_>)) {
    ui.horizontal_wrapped(|ui| {
        theme::toolbar_visuals(ui);
        ui.spacing_mut().item_spacing =
            egui::vec2(f32::from(theme::SPACE_SM), f32::from(theme::SPACE_SM));
        let mut bar = Toolbar {
            ui,
            id_salt,
            index: 0,
        };
        body(&mut bar);
    });
}

pub struct Toolbar<'a> {
    ui: &'a mut egui::Ui,
    id_salt: &'static str,
    index: usize,
}

impl Toolbar<'_> {
    /// One cluster of controls that wraps together.
    pub fn group(&mut self, body: impl FnOnce(&mut egui::Ui)) {
        let id = egui::Id::unique((self.id_salt, self.index));
        self.index += 1;
        let known = self.ui.data(|data| data.get_temp::<f32>(id));
        let spacing_x = self.ui.spacing().item_spacing.x;
        if let Some(width) = known {
            if !self.at_row_start() {
                let remaining = self.ui.available_size_before_wrap().x;
                let needed = width + SEPARATOR_SPACING + spacing_x;
                if remaining + 0.5 < needed {
                    self.ui.end_row();
                }
            }
        }
        if !self.at_row_start() {
            self.ui.separator();
        }
        let wrap_inside = known.is_some_and(|width| width > self.ui.available_width() + 0.5);
        let layout = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(wrap_inside);
        let inner = self
            .ui
            .scope_builder(egui::UiBuilder::new().layout(layout), body);
        let rect = inner.response.rect;
        let one_row =
            rect.height() <= self.ui.spacing().interact_size.y + f32::from(theme::SPACE_SM);
        if one_row && rect.width() > 0.5 {
            let new_width = rect.width();
            if known.is_none_or(|old| (old - new_width).abs() > 0.5) {
                self.ui.data_mut(|data| data.insert_temp(id, new_width));
                self.ui.ctx().request_repaint();
            }
        } else if !one_row {
            self.ui.end_row();
        }
    }

    fn at_row_start(&self) -> bool {
        (self.ui.cursor().left() - self.ui.max_rect().left()).abs() <= 1.0
    }
}

/// A strip of places: which page, or which book. Tabs are flat. The current one carries the accent line.
pub struct Tabs<'a> {
    ui: &'a mut egui::Ui,
    selected: &'a mut Vec<egui::Rect>,
}

impl Tabs<'_> {
    pub fn tab(&mut self, selected: bool, icon: char, label: &str) -> egui::Response {
        let text = crate::icons::labeled(self.ui, icon, label);
        let mut button = egui::Button::new(text)
            .stroke(egui::Stroke::NONE)
            .corner_radius(egui::CornerRadius::same(theme::RADIUS));
        if selected {
            button = button.fill(theme::WINDOW);
        }
        let response = self.ui.add(button);
        if selected {
            self.selected.push(response.rect);
        }
        response
    }

    /// Close mark beside a book tab. Shown when several books are open.
    pub fn close(&mut self, hover: &str) -> egui::Response {
        let text = crate::icons::labeled(self.ui, crate::icons::CLOSE, "");
        self.ui
            .add(egui::Button::new(text).frame(false))
            .on_hover_text(hover)
    }
}

pub fn tab_bar(ui: &mut egui::Ui, body: impl FnOnce(&mut Tabs<'_>)) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
        let idle = egui::Stroke::NONE;
        {
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
            widgets.inactive.bg_stroke = idle;
            widgets.hovered.bg_stroke = idle;
            widgets.active.bg_stroke = idle;
            widgets.open.bg_stroke = idle;
        }
        let span = ui.available_width();
        let mut selected = Vec::new();
        let row = ui.horizontal(|ui| {
            let mut tabs = Tabs {
                ui,
                selected: &mut selected,
            };
            body(&mut tabs);
        });
        let rect = row.response.rect;
        let bottom = rect.bottom();
        ui.painter().rect_filled(
            egui::Rect::from_min_size(egui::pos2(rect.left(), bottom - 1.0), egui::vec2(span, 1.0)),
            0.0,
            theme::STROKE,
        );
        for tab in selected {
            ui.painter().rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(tab.left(), bottom - 2.0),
                    egui::pos2(tab.right(), bottom),
                ),
                0.0,
                theme::ACCENT,
            );
        }
    });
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

/// A thin meter for a long export. The words sit beside it; `label` is the percent.
pub fn progress_bar(ui: &mut egui::Ui, fraction: f32, label: &str) -> egui::Response {
    let fraction = fraction.clamp(0.0, 1.0);
    let width = 180.0_f32;
    let height = 8.0_f32;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, 2.0, theme::FIELD);
        let inner = rect.shrink(1.0);
        if fraction > 0.0 {
            let mut done = inner;
            done.max.x = inner.min.x + inner.width() * fraction;
            if done.width() >= 1.0 {
                painter.rect_filled(done, 1.0, theme::ACCENT);
            }
        }
        painter.rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0, theme::STROKE),
            egui::StrokeKind::Inside,
        );
    }
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, label);
        info.value = Some(f64::from(fraction) * 100.0);
        info
    });
    response
}

pub fn status_line(ui: &mut egui::Ui, text: &str, error: bool) {
    if text.is_empty() {
        ui.label(" ");
        return;
    }
    if error {
        ui.colored_label(ui.visuals().error_fg_color, text);
    } else {
        ui.label(theme::status_text(text));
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
    let text = crate::i18n::t();
    if key == "DEFAULT" {
        return text.plays_every.into();
    }
    if let Some(group) = key.strip_suffix("-DEFAULT") {
        return crate::i18n::fill(text.plays_group, &[("group", group)]);
    }
    if let Some((group, stop)) = key.split_once('-') {
        return crate::i18n::fill(text.plays_while, &[("group", group), ("stop", stop)]);
    }
    text.samples_under_name.into()
}

pub fn state_label(value: &str) -> &str {
    let text = crate::i18n::t();
    match value {
        "" => text.state_not_set,
        "INPROGRESS" => text.state_in_progress,
        "COMPLETED" => text.state_completed,
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui;

    use super::{column_count, progress_bar, toolbar};

    #[test]
    fn progress_bar_stays_a_status_meter() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 80.0),
            )),
            ..Default::default()
        };
        let mut height = 0.0_f32;
        let mut line = 0.0_f32;
        let mut output = ctx.run_ui(input, |ui| {
            line = ui.text_style_height(&egui::TextStyle::Body);
            ui.spacing_mut().interact_size.y = line;
            let row = ui.horizontal(|ui| {
                ui.label("Exporting…");
                progress_bar(ui, 0.4, "40%");
                ui.label("40%");
            });
            height = row.response.rect.height();
        });
        output.textures_delta.clear();
        assert!(
            (height - line).abs() < 1.0,
            "status row is {height}, the sentence is {line}"
        );
    }

    #[test]
    fn column_count_follows_the_width() {
        assert_eq!(column_count(400.0, 360.0), 1);
        assert_eq!(column_count(800.0, 360.0), 2);
        assert_eq!(column_count(1200.0, 360.0), 3);
        assert_eq!(column_count(2000.0, 360.0), 3);
    }

    fn settle(width: f32) -> egui::Vec2 {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 400.0),
            )),
            ..Default::default()
        };
        let mut size = egui::Vec2::ZERO;
        let mut previous = 0.0_f32;
        for frame in 0..4 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                toolbar(ui, "test-toolbar", |bar| {
                    bar.group(|ui| {
                        wide_button(ui, "One");
                        wide_button(ui, "Two");
                    });
                    bar.group(|ui| {
                        wide_button(ui, "Three");
                        wide_button(ui, "Four");
                    });
                });
                size = ui.min_rect().size();
            });
            output.textures_delta.clear();
            if frame == 3 {
                assert!(
                    (size.y - previous).abs() < 0.5,
                    "toolbar height kept changing: {previous} then {}",
                    size.y
                );
            }
            previous = size.y;
        }
        size
    }

    fn wide_button(ui: &mut egui::Ui, label: &str) {
        ui.add(egui::Button::new(label).min_size(egui::vec2(100.0, 28.0)));
    }

    #[test]
    fn toolbar_stays_one_row_when_the_groups_fit() {
        let size = settle(600.0);
        assert!(
            size.x <= 600.0 + 1.0,
            "toolbar grew to {} in a 600 window",
            size.x
        );
        assert!(
            size.y < 40.0,
            "toolbar wrapped to height {} while the window is wide",
            size.y
        );
    }

    #[test]
    fn toolbar_wraps_the_group_that_does_not_fit() {
        let size = settle(320.0);
        assert!(
            size.x <= 320.0 + 1.0,
            "toolbar grew to {} in a 320 window",
            size.x
        );
        assert!(
            size.y > 50.0,
            "toolbar stayed on one line at height {}",
            size.y
        );
    }

    #[test]
    fn toolbar_wraps_inside_a_group_wider_than_the_window() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(160.0, 400.0),
            )),
            ..Default::default()
        };
        let mut size = egui::Vec2::ZERO;
        let mut previous = 0.0_f32;
        for frame in 0..4 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                toolbar(ui, "tight-toolbar", |bar| {
                    bar.group(|ui| {
                        wide_button(ui, "One");
                        wide_button(ui, "Two");
                    });
                });
                size = ui.min_rect().size();
            });
            output.textures_delta.clear();
            if frame == 3 {
                assert!(
                    (size.y - previous).abs() < 0.5,
                    "toolbar height kept changing: {previous} then {}",
                    size.y
                );
            }
            previous = size.y;
        }
        assert!(
            size.x <= 160.0 + 1.0,
            "group grew to {} in a 160 window",
            size.x
        );
        assert!(
            size.y > 50.0,
            "group stayed on one line at height {}",
            size.y
        );
    }
}
