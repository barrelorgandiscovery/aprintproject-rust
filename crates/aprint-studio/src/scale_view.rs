//! Scale drawing: the carton at its millimetre size, with each track labelled.
//!
//! One millimetre of paper is one millimetre on a 96 dpi screen at zoom 1.
//! Pointing at a track highlights it. A click selects it. Zoom in, zoom out,
//! fit, and Ctrl+wheel change the drawing size.

use aprint_kernel::{Constraint, Scale, TrackDef, TrackIndex};
use eframe::egui;

use crate::editor_ui;
use crate::icons;
use crate::theme;

/// Length of the drawn slice, along the book. Same as the Java scale component.
const ALONG_MM: f64 = 130.0;
/// CSS pixels per inch. Zoom 1 draws 1 mm of paper as 1 mm on a 96 dpi screen.
const CSS_DPI: f32 = 96.0;
const ZOOM_MIN: f32 = 0.2;
const ZOOM_MAX: f32 = 4.0;
const ZOOM_STEP: f32 = 1.3;
/// Tallest the drawing viewport gets. A wider carton scrolls inside it.
const VIEW_MAX: f32 = 420.0;

const PAPER: egui::Color32 = egui::Color32::from_rgb(216, 181, 141);
const PAPER_EDGE: egui::Color32 = egui::Color32::from_rgb(28, 28, 28);
const TRACK_LINE: egui::Color32 = egui::Color32::from_rgb(40, 32, 24);
const TRACK_BAND: egui::Color32 = egui::Color32::from_rgb(196, 160, 118);
const HOVER: egui::Color32 = egui::Color32::from_rgb(255, 236, 120);
const SELECTED: egui::Color32 = egui::Color32::from_rgb(20, 80, 160);
const SELECTED_TEXT: egui::Color32 = egui::Color32::from_rgb(255, 255, 255);
const INK: egui::Color32 = egui::Color32::from_rgb(28, 28, 28);
const DESK: egui::Color32 = egui::Color32::from_rgb(214, 210, 202);

/// Zoom of the scale drawing.
#[derive(Clone, Debug)]
pub struct ScaleView {
    zoom: f32,
}

/// What the drawing did this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScaleViewHit {
    pub hovered: Option<usize>,
    pub clicked: Option<usize>,
}

impl Default for ScaleView {
    fn default() -> Self {
        Self { zoom: 1.0 }
    }
}

impl ScaleView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Zoom, then the paper. `selected` is the track the host is editing.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        scale: &Scale,
        selected: Option<usize>,
        id_salt: &'static str,
    ) -> ScaleViewHit {
        let text = crate::i18n::t();
        editor_ui::toolbar(ui, id_salt, |bar| {
            bar.group(|ui| {
                if editor_ui::command_button(ui, icons::ZOOM_IN, text.zoom_in)
                    .on_hover_text(text.scale_zoom_in_hover)
                    .clicked()
                {
                    self.zoom = (self.zoom * ZOOM_STEP).clamp(ZOOM_MIN, ZOOM_MAX);
                }
                if editor_ui::command_button(ui, icons::ZOOM_OUT, text.zoom_out)
                    .on_hover_text(text.scale_zoom_out_hover)
                    .clicked()
                {
                    self.zoom = (self.zoom / ZOOM_STEP).clamp(ZOOM_MIN, ZOOM_MAX);
                }
                if editor_ui::command_button(ui, icons::FIT, text.view_fit)
                    .on_hover_text(text.scale_fit_hover)
                    .clicked()
                {
                    let view = egui::vec2(ui.available_width().max(80.0), VIEW_MAX);
                    self.zoom = fit_zoom(scale, view);
                }
            });
            bar.group(|ui| {
                ui.label(text.scale_zoom);
                let mut zoom = self.zoom;
                if ui
                    .add(
                        egui::Slider::new(&mut zoom, ZOOM_MIN..=ZOOM_MAX)
                            .logarithmic(true)
                            .show_value(true)
                            .fixed_decimals(2),
                    )
                    .on_hover_text(text.scale_zoom_hover)
                    .changed()
                {
                    self.zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
                }
            });
        });
        editor_ui::hint_line(ui, text.scale_drawing_hover);
        ui.add_space(f32::from(theme::SPACE_SM));

        let mut hit = ScaleViewHit::default();
        let paper = paper_size(scale, self.zoom);
        // Nested in the page scroll, available height is unbounded, so the
        // viewport keeps a fixed height instead of shrinking to the minimum.
        let view_h = paper.y.clamp(160.0, VIEW_MAX);
        egui::ScrollArea::both()
            .id_salt(id_salt)
            .max_height(view_h)
            .min_scrolled_height(view_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                hit = self.paint(ui, scale, selected);
            });
        if let Some(index) = hit.hovered.or(selected) {
            if let Some(track) = scale.tracks().get(index) {
                editor_ui::hint_line(ui, &track_caption(index, track));
            }
        }
        hit
    }

    fn paint(&mut self, ui: &mut egui::Ui, scale: &Scale, selected: Option<usize>) -> ScaleViewHit {
        let size = paper_size(scale, self.zoom);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        if response.hovered() && ui.input(|input| input.modifiers.ctrl) {
            let dy = ui.input(|input| input.smooth_scroll_delta.y);
            if dy.abs() > 0.0 {
                let factor = if dy > 0.0 { ZOOM_STEP } else { 1.0 / ZOOM_STEP };
                self.zoom = (self.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
            }
        }
        let pointer = response.hover_pos().or(response.interact_pointer_pos());
        let hovered = pointer.and_then(|pos| track_at(scale, rect, self.zoom, pos));
        if ui.is_rect_visible(rect) {
            paint_scale(
                ui.painter(),
                rect,
                scale,
                self.zoom,
                hovered,
                selected.filter(|index| *index < scale.tracks().len()),
            );
        }
        let clicked = if response.clicked() { hovered } else { None };
        ScaleViewHit { hovered, clicked }
    }
}

fn paper_size(scale: &Scale, zoom: f32) -> egui::Vec2 {
    egui::vec2(
        mm_to_points(ALONG_MM, zoom).max(48.0),
        mm_to_points(scale.width().0.max(1.0), zoom).max(48.0),
    )
}

fn fit_zoom(scale: &Scale, view: egui::Vec2) -> f32 {
    let width = mm_to_points(ALONG_MM, 1.0).max(1.0);
    let height = mm_to_points(scale.width().0.max(1.0), 1.0).max(1.0);
    (view.x / width)
        .min(view.y / height)
        .clamp(ZOOM_MIN, ZOOM_MAX)
}

/// Points for `mm` of paper at `zoom`. Zoom 1 is life size at 96 dpi.
pub fn mm_to_points(mm: f64, zoom: f32) -> f32 {
    (mm as f32) * zoom * CSS_DPI / 25.4
}

fn points_to_mm(points: f32, zoom: f32) -> f64 {
    f64::from(points * 25.4 / (CSS_DPI * zoom.max(0.01)))
}

/// Track under `pos`, or `None` when the pointer is off the track half of the paper.
pub fn track_at(scale: &Scale, paper: egui::Rect, zoom: f32, pos: egui::Pos2) -> Option<usize> {
    if !paper.contains(pos) {
        return None;
    }
    let along = pos.x - paper.left();
    if along < paper.width() * 0.5 {
        return None;
    }
    let mouse_mm = points_to_mm(pos.y - paper.top(), zoom);
    track_at_mm(scale, mouse_mm)
}

/// Track whose band covers `mouse_mm` from the top of the drawing.
pub fn track_at_mm(scale: &Scale, mouse_mm: f64) -> Option<usize> {
    let count = scale.tracks().len();
    if count == 0 {
        return None;
    }
    let width = scale.width().0;
    let first = scale.first_track_axis().0;
    let gap = scale.intertrack().0;
    if !(width.is_finite() && first.is_finite() && gap.is_finite() && gap > 0.0) {
        return None;
    }
    let from_ref = if scale.preferred_viewed_inverted() {
        width - mouse_mm
    } else {
        mouse_mm
    };
    let raw = ((from_ref - first) / gap).round();
    if !raw.is_finite() {
        return None;
    }
    let index = raw as isize;
    if index < 0 || index as usize >= count {
        return None;
    }
    let index = index as usize;
    let axis = scale.track_axis(TrackIndex(index as u16)).0;
    if (from_ref - axis).abs() <= gap * 0.5 {
        Some(index)
    } else {
        None
    }
}

fn paint_scale(
    painter: &egui::Painter,
    paper: egui::Rect,
    scale: &Scale,
    zoom: f32,
    hovered: Option<usize>,
    selected: Option<usize>,
) {
    painter.rect_filled(paper, 0.0, DESK);
    painter.rect_filled(paper, 0.0, PAPER);
    painter.rect_stroke(
        paper,
        0.0,
        egui::Stroke::new(2.0_f32, PAPER_EDGE),
        egui::StrokeKind::Inside,
    );

    if let Some(index) = hovered {
        fill_track(painter, paper, scale, zoom, index, HOVER);
    }
    if let Some(index) = selected {
        fill_track(painter, paper, scale, zoom, index, SELECTED);
    }

    draw_reference(painter, paper, scale, zoom);
    draw_direction(painter, paper, scale, zoom);
    draw_tracks(painter, paper, scale, zoom, hovered, selected);
    draw_info(painter, paper, scale, zoom);
}

fn fill_track(
    painter: &egui::Painter,
    paper: egui::Rect,
    scale: &Scale,
    zoom: f32,
    index: usize,
    fill: egui::Color32,
) {
    if let Some(band) = track_rect(paper, scale, zoom, index) {
        painter.rect_filled(band, 0.0, fill);
    }
}

fn track_rect(paper: egui::Rect, scale: &Scale, zoom: f32, index: usize) -> Option<egui::Rect> {
    let count = scale.tracks().len();
    if index >= count {
        return None;
    }
    let gap = scale.intertrack().0;
    let axis = displayed_axis(scale, index);
    let top_mm = axis - gap * 0.5;
    let y = paper.top() + mm_to_points(top_mm, zoom);
    let height = mm_to_points(gap, zoom).max(1.0);
    Some(egui::Rect::from_min_size(
        egui::pos2(paper.left() + paper.width() * 0.5, y),
        egui::vec2(paper.width() * 0.5, height),
    ))
}

fn displayed_axis(scale: &Scale, index: usize) -> f64 {
    let Ok(index) = u16::try_from(index) else {
        return 0.0;
    };
    let axis = scale.track_axis(TrackIndex(index)).0;
    if scale.preferred_viewed_inverted() {
        scale.width().0 - axis
    } else {
        axis
    }
}

fn draw_reference(painter: &egui::Painter, paper: egui::Rect, scale: &Scale, zoom: f32) {
    let x = paper.left() + paper.width() * 0.5;
    let inverted = scale.preferred_viewed_inverted();
    let y = if inverted {
        paper.bottom()
    } else {
        paper.top()
    };
    let tick = mm_to_points(scale.width().0 / 30.0, zoom).clamp(6.0, 18.0);
    let y2 = if inverted { y - tick } else { y + tick };
    let stroke = egui::Stroke::new(1.5_f32, INK);
    painter.line_segment([egui::pos2(x, y), egui::pos2(x, y2)], stroke);
    painter.line_segment([egui::pos2(x, y), egui::pos2(x + 10.0, y2)], stroke);
    painter.line_segment([egui::pos2(x, y), egui::pos2(x - 10.0, y2)], stroke);
    let label_y = if inverted { y - 4.0 } else { y + 4.0 };
    let align = if inverted {
        egui::Align2::LEFT_BOTTOM
    } else {
        egui::Align2::LEFT_TOP
    };
    painter.text(
        egui::pos2(x + 12.0, label_y),
        align,
        crate::i18n::t().scale_reference,
        egui::FontId::proportional(12.0),
        INK,
    );
}

fn draw_direction(painter: &egui::Painter, paper: egui::Rect, scale: &Scale, zoom: f32) {
    let width = mm_to_points(40.0, zoom);
    let y = paper.bottom() - mm_to_points(10.0, zoom);
    let left = paper.left() + mm_to_points(5.0, zoom);
    let (start, end) = if scale.book_moving_right_to_left() {
        (egui::pos2(left + width, y), egui::pos2(left, y))
    } else {
        (egui::pos2(left, y), egui::pos2(left + width, y))
    };
    let stroke = egui::Stroke::new(1.5_f32, INK);
    painter.line_segment([start, end], stroke);
    let dir = (end - start).normalized();
    let back = -dir;
    let wing = mm_to_points(4.0, zoom);
    let left_wing = rotate(back, 15.0_f32.to_radians()) * wing;
    let right_wing = rotate(back, -15.0_f32.to_radians()) * wing;
    painter.line_segment([end, end + left_wing], stroke);
    painter.line_segment([end, end + right_wing], stroke);
}

fn rotate(v: egui::Vec2, radians: f32) -> egui::Vec2 {
    let (sin, cos) = radians.sin_cos();
    egui::vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
}

fn draw_tracks(
    painter: &egui::Painter,
    paper: egui::Rect,
    scale: &Scale,
    zoom: f32,
    hovered: Option<usize>,
    selected: Option<usize>,
) {
    let gap_px = mm_to_points(scale.intertrack().0, zoom);
    let font_size = (gap_px * 0.68).min(12.0);
    let show_labels = font_size >= 8.0;
    let mid_x = paper.left() + paper.width() * 0.5;
    let hole = scale.track_width().0.min(scale.intertrack().0);
    let track_clip = egui::Rect::from_min_max(egui::pos2(mid_x, paper.top()), paper.right_bottom());
    let painter = painter.with_clip_rect(track_clip);
    for (index, track) in scale.tracks().iter().enumerate() {
        let axis = displayed_axis(scale, index);
        let y_top = paper.top() + mm_to_points(axis - scale.intertrack().0 * 0.5, zoom);
        painter.line_segment(
            [egui::pos2(mid_x, y_top), egui::pos2(paper.right(), y_top)],
            egui::Stroke::new(1.0_f32, TRACK_LINE),
        );
        let band_top = paper.top() + mm_to_points(axis - hole * 0.5, zoom);
        let band = egui::Rect::from_min_max(
            egui::pos2(mid_x, band_top),
            egui::pos2(paper.right(), band_top + mm_to_points(hole, zoom).max(1.0)),
        );
        if selected != Some(index) && hovered != Some(index) {
            painter.rect_filled(band, 0.0, TRACK_BAND);
        }
        let marked = selected == Some(index) || hovered == Some(index);
        if show_labels || marked {
            let color = if selected == Some(index) {
                SELECTED_TEXT
            } else {
                INK
            };
            let y = paper.top() + mm_to_points(axis, zoom);
            painter.text(
                egui::pos2(mid_x + 6.0, y),
                egui::Align2::LEFT_CENTER,
                track_mark(index, track),
                egui::FontId::proportional(font_size.max(8.0)),
                color,
            );
        }
    }
    if !scale.tracks().is_empty() {
        let last = scale.tracks().len() - 1;
        let axis = displayed_axis(scale, last);
        let y = paper.top() + mm_to_points(axis + scale.intertrack().0 * 0.5, zoom);
        painter.line_segment(
            [egui::pos2(mid_x, y), egui::pos2(paper.right(), y)],
            egui::Stroke::new(1.0_f32, TRACK_LINE),
        );
    }
}

fn draw_info(painter: &egui::Painter, paper: egui::Rect, scale: &Scale, zoom: f32) {
    let info_clip = egui::Rect::from_min_max(
        paper.left_top(),
        egui::pos2(paper.left() + paper.width() * 0.5, paper.bottom()),
    );
    let painter = painter.with_clip_rect(info_clip);
    let wrap = paper.width() / 2.5;
    let mut y = paper.top() + mm_to_points(ALONG_MM / 20.0, zoom);
    let x = paper.left() + mm_to_points(ALONG_MM / 25.0, zoom);
    let title = egui::FontId::proportional((16.0 * zoom).clamp(12.0, 22.0));
    let body = egui::FontId::proportional((12.0 * zoom).clamp(10.0, 14.0));
    y = paint_wrapped(&painter, egui::pos2(x, y), wrap, scale.name(), title, INK);
    y += 8.0;
    for line in info_lines(scale) {
        y = paint_wrapped(&painter, egui::pos2(x, y), wrap, &line, body.clone(), INK);
    }
}

fn paint_wrapped(
    painter: &egui::Painter,
    pos: egui::Pos2,
    wrap: f32,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
) -> f32 {
    let galley = painter.layout(text.to_owned(), font, color, wrap.max(24.0));
    let height = galley.size().y;
    painter.galley(pos, galley, color);
    pos.y + height + 2.0
}

fn info_lines(scale: &Scale) -> Vec<String> {
    let text = crate::i18n::t();
    let mut lines = vec![
        format!("{} {} mm", text.field_width, mm_text(scale.width().0)),
        crate::i18n::fill(
            text.scale_info_tracks,
            &[("n", &scale.tracks().len().to_string())],
        ),
        format!(
            "{} {} mm",
            text.field_first_track,
            mm_text(scale.first_track_axis().0)
        ),
        format!(
            "{} {} mm",
            text.field_between,
            mm_text(scale.intertrack().0)
        ),
        format!(
            "{} {} mm",
            text.field_perforation,
            mm_text(scale.track_width().0)
        ),
        format!("{} {} mm/s", text.speed, mm_text(scale.speed_mm_s())),
    ];
    if !scale.pipe_stops().is_empty() {
        lines.push(String::new());
        lines.push(text.scale_info_stops.into());
        for (index, group) in scale.pipe_stops().iter().enumerate() {
            let stops = group
                .stops
                .iter()
                .map(|stop| stop.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let line = if stops.is_empty() {
                crate::i18n::fill(
                    text.scale_info_group,
                    &[("n", &(index + 1).to_string()), ("name", &group.name)],
                )
            } else {
                crate::i18n::fill(
                    text.scale_info_group_stops,
                    &[
                        ("n", &(index + 1).to_string()),
                        ("name", &group.name),
                        ("stops", &stops),
                    ],
                )
            };
            lines.push(line);
        }
    }
    if !scale.constraints().is_empty() {
        lines.push(String::new());
        for constraint in scale.constraints() {
            lines.push(constraint_line(constraint));
        }
    }
    if let Some(state) = scale.state() {
        lines.push(format!("{} {}", text.state, editor_ui::state_label(state)));
    }
    let contact = scale
        .contact()
        .filter(|value| !value.is_empty())
        .unwrap_or(text.scale_contact_none);
    lines.push(format!("{} {contact}", text.contact));
    if !scale.informations().is_empty() {
        lines.push(String::new());
        lines.push(scale.informations().replace("<EOL>", "\n"));
    }
    lines
}

fn constraint_line(constraint: &Constraint) -> String {
    let text = crate::i18n::t();
    match constraint {
        Constraint::MinimumHoleLength(mm) => {
            crate::i18n::fill(text.instrument_limit_hole, &[("hole", &mm_text(mm.0))])
        }
        Constraint::MinimumInterHoleLength(mm) => {
            crate::i18n::fill(text.instrument_limit_gap, &[("gap", &mm_text(mm.0))])
        }
    }
}

fn mm_text(mm: f64) -> String {
    if (mm - mm.round()).abs() < 0.05 {
        format!("{}", mm.round() as i64)
    } else {
        format!("{mm:.1}")
    }
}

/// Short label drawn on the paper. Delay and length stay on the hover line.
fn track_mark(index: usize, track: &TrackDef) -> String {
    let text = crate::i18n::t();
    match track {
        TrackDef::Silent => format!("{index}  {}", text.kind_empty),
        TrackDef::Note {
            midi,
            pipe_stop_group,
        } => match pipe_stop_group {
            Some(group) if !group.is_empty() => {
                format!("{index}  {group}  {}", editor_ui::note_text(*midi))
            }
            _ => format!("{index}  {}", editor_ui::note_text(*midi)),
        },
        TrackDef::Percussion { midi, .. } => {
            format!(
                "{index}  {}  {}",
                text.kind_percussion,
                editor_ui::note_text(*midi)
            )
        }
        TrackDef::RegisterStart { group, stop, .. } => {
            format!("{index}  {}  {group} {stop}", text.kind_register_on)
        }
        TrackDef::RegisterReset { group, .. } => {
            format!("{index}  {}  {group}", text.kind_register_off)
        }
    }
}

/// Track number, kind, and the note or register the track carries.
pub fn track_caption(index: usize, track: &TrackDef) -> String {
    let text = crate::i18n::t();
    match track {
        TrackDef::Silent => format!("{index}  {}", text.kind_empty),
        TrackDef::Note {
            midi,
            pipe_stop_group,
        } => {
            let note = editor_ui::note_text(*midi);
            let hz = format!("{:.1} Hz", midi_hz(*midi));
            match pipe_stop_group {
                Some(group) if !group.is_empty() => {
                    format!("{index}  {group}  {note}  {hz}")
                }
                _ => format!("{index}  {note}  {hz}"),
            }
        }
        TrackDef::Percussion {
            midi,
            delay,
            length,
        } => {
            let mut line = format!(
                "{index}  {}  {}",
                text.kind_percussion,
                editor_ui::note_text(*midi)
            );
            if let Some(length) = length {
                line.push_str(&format!("  {} {} mm", text.length, mm_text(length.0)));
            }
            if let Some(delay) = delay {
                line.push_str(&format!("  {} {} mm", text.delay, mm_text(delay.0)));
            }
            line
        }
        TrackDef::RegisterStart { group, stop, .. } => {
            format!("{index}  {}  {group} {stop}", text.kind_register_on)
        }
        TrackDef::RegisterReset { group, .. } => {
            format!("{index}  {}  {group}", text.kind_register_off)
        }
    }
}

fn midi_hz(midi: u8) -> f64 {
    440.0 * 2f64.powf((f64::from(midi) - 69.0) / 12.0)
}

/// MIDI note of a note track. Percussion, registers, and empty tracks have none.
pub fn note_midi(track: &TrackDef) -> Option<u8> {
    match track {
        TrackDef::Note { midi, .. } => Some(*midi),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::{Mm, ScaleBuilder};

    fn scale() -> Scale {
        ScaleBuilder::new("52 Limonaire")
            .width(Mm(200.0))
            .first_track_axis(Mm(8.5))
            .track_width(Mm(3.0))
            .intertrack(Mm(3.5))
            .speed_mm_s(60.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: None,
                },
                TrackDef::Note {
                    midi: 62,
                    pipe_stop_group: Some("BASSE".into()),
                },
                TrackDef::Silent,
            ])
            .build()
            .expect("scale")
    }

    #[test]
    fn zoom_one_draws_one_millimetre_as_one_millimetre_at_96_dpi() {
        let points = mm_to_points(25.4, 1.0);
        assert!((points - 96.0).abs() < 0.01, "{points}");
        let paper = paper_size(&scale(), 1.0);
        assert!((paper.y - mm_to_points(200.0, 1.0)).abs() < 0.01);
        assert!((paper.x - mm_to_points(ALONG_MM, 1.0)).abs() < 0.01);
    }

    #[test]
    fn pointer_on_the_track_half_picks_the_nearest_axis() {
        let scale = scale();
        assert_eq!(track_at_mm(&scale, 8.5), Some(0));
        assert_eq!(track_at_mm(&scale, 12.0), Some(1));
        assert_eq!(track_at_mm(&scale, 15.5), Some(2));
        assert_eq!(track_at_mm(&scale, 1.0), None);
        assert_eq!(track_at_mm(&scale, 40.0), None);
    }

    #[test]
    fn inverted_view_measures_from_the_other_edge() {
        let scale = scale()
            .to_builder()
            .preferred_viewed_inverted(true)
            .build()
            .expect("inverted");
        assert_eq!(track_at_mm(&scale, 200.0 - 8.5), Some(0));
        assert_eq!(track_at_mm(&scale, 8.5), None);
    }

    #[test]
    fn left_half_of_the_paper_is_the_info_text() {
        let scale = scale();
        let paper = egui::Rect::from_min_size(egui::Pos2::ZERO, paper_size(&scale, 1.0));
        let on_info = egui::pos2(paper.width() * 0.25, mm_to_points(8.5, 1.0));
        let on_track = egui::pos2(paper.width() * 0.75, mm_to_points(8.5, 1.0));
        assert_eq!(track_at(&scale, paper, 1.0, on_info), None);
        assert_eq!(track_at(&scale, paper, 1.0, on_track), Some(0));
    }

    #[test]
    fn a_note_caption_keeps_the_name_the_midi_number_and_the_pitch() {
        let caption = track_caption(
            0,
            &TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            },
        );
        assert!(caption.contains("C5 (60)"), "{caption}");
        assert!(caption.contains("Hz"), "{caption}");
    }

    #[test]
    fn drawing_the_scale_editor_keeps_the_paper_on_the_page() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut editor = crate::scale_editor::ScaleEditor::new();
        let mut scale = scale();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(960.0, 720.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            editor.ui(ui, &mut scale);
        });
        output.textures_delta.clear();
        assert_eq!(scale.tracks().len(), 3);
    }
}
