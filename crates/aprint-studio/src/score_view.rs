//! Staff score under the book carton.
//!
//! Time uses the same millimetre origin and zoom as the carton. Each staff is
//! a pipe-stop group, plus percussion. Note heads keep the hole id so a click
//! selects the same hole as the carton.

use std::collections::HashSet;

use aprint_kernel::{
    clef_bottom_step, diatonic_step, note_nuance, score_lanes, Book, Clef, HoleId, Scale,
    StaffNote, StaffScore, TimeUs,
};
use eframe::egui;

use crate::view::ViewTransform;

/// Width of the staff-name and clef gutter, in points.
pub const GUTTER_W: f32 = 128.0;
/// Default height of the score strip, in points.
pub const DEFAULT_HEIGHT: f32 = 240.0;
/// Height of one staff, including ledger room.
pub const STAFF_H: f32 = 56.0;
/// Gap between staves.
pub const STAFF_GAP: f32 = 16.0;
/// Room above the first staff for register marks.
pub const MARK_H: f32 = 16.0;
/// Smallest height the splitter leaves for the score.
pub const MIN_HEIGHT: f32 = 96.0;
/// Smallest height the splitter leaves for the carton.
pub const MIN_CARTON: f32 = 120.0;

const PAPER: egui::Color32 = egui::Color32::from_rgb(250, 248, 244);
const INK: egui::Color32 = egui::Color32::from_rgb(40, 40, 40);
const SELECT: egui::Color32 = egui::Color32::from_rgb(20, 80, 160);
const PLAYHEAD: egui::Color32 = egui::Color32::from_rgb(180, 32, 32);
const RULE: egui::Color32 = egui::Color32::from_rgb(80, 76, 70);
const LINE_GAP: f32 = 6.0;
const HEAD_W: f32 = 8.0;

/// What one score paint submitted.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScorePaint {
    /// Holes drawn on the score.
    pub holes_drawn: u32,
    /// Shapes submitted for staves, notes, marks, and the playhead.
    pub shapes: u32,
}

/// Height needed to draw every staff.
pub fn content_height(staff_count: usize) -> f32 {
    let staves = staff_count.max(1) as f32;
    (MARK_H + staves * STAFF_H + (staves - 1.0).max(0.0) * STAFF_GAP).max(MIN_HEIGHT)
}

/// Visible time span of the carton view, in microseconds.
pub fn visible_time(scale: &Scale, view: ViewTransform, width_px: f32) -> (TimeUs, TimeUs) {
    let left_mm = view.origin_x_mm;
    let right_mm = view.origin_x_mm + f64::from(width_px) / px(view.px_per_mm);
    let t0 = scale.mm_to_time(aprint_kernel::Mm(left_mm.min(right_mm)));
    let t1 = scale.mm_to_time(aprint_kernel::Mm(left_mm.max(right_mm)));
    (t0, t1)
}

/// Hole ids whose tracks appear on the score and whose time meets `[t0, t1]`.
pub fn visible_score_ids(book: &Book, t0: TimeUs, t1: TimeUs) -> Vec<HoleId> {
    let start = TimeUs(t0.0.min(t1.0));
    let end = t0.0.max(t1.0);
    let length = TimeUs(end.saturating_sub(start.0).max(0));
    let mut ids = Vec::new();
    for lane in score_lanes(book.scale()) {
        ids.extend(book.holes_intersecting(lane.track, start, length));
    }
    ids
}

/// Inputs for one staff paint.
pub struct ScoreDraw<'a> {
    pub book: &'a Book,
    pub score: &'a StaffScore,
    pub view: ViewTransform,
    pub playhead_us: i64,
    pub selection: &'a HashSet<HoleId>,
    pub color_by_stop: bool,
}

/// Draw the staff score into `rect`.
pub fn paint_score(painter: &egui::Painter, rect: egui::Rect, draw: ScoreDraw<'_>) -> ScorePaint {
    let book = draw.book;
    let score = draw.score;
    let view = draw.view;
    let playhead_us = draw.playhead_us;
    let selection = draw.selection;
    let color_by_stop = draw.color_by_stop;
    let painter = painter.with_clip_rect(rect);
    let mut shapes = 0u32;
    painter.rect_filled(rect, 0.0, PAPER);
    shapes = shapes.saturating_add(1);
    if score.staves.is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            crate::i18n::t().score_empty,
            egui::FontId::proportional(14.0),
            INK,
        );
        shapes = shapes.saturating_add(1);
        return ScorePaint {
            holes_drawn: 0,
            shapes,
        };
    }
    let time_left = rect.left() + GUTTER_W;
    let time_width = (rect.right() - time_left).max(1.0);
    let (t0, t1) = visible_time(book.scale(), view, time_width);
    let scale = book.scale();

    for mark in &score.marks {
        if mark.start.0 + 1 < t0.0.min(t1.0) || mark.start.0 > t0.0.max(t1.0) {
            continue;
        }
        let x = time_x(scale, view, time_left, mark.start);
        painter.text(
            egui::pos2(x, rect.top() + 2.0),
            egui::Align2::LEFT_TOP,
            &mark.label,
            egui::FontId::proportional(10.0),
            INK,
        );
        shapes = shapes.saturating_add(1);
    }

    for (index, staff) in score.staves.iter().enumerate() {
        let top = staff_top(rect, index);
        painter.text(
            egui::pos2(rect.left() + 4.0, top + STAFF_H * 0.5),
            egui::Align2::LEFT_CENTER,
            &staff.name,
            egui::FontId::proportional(11.0),
            INK,
        );
        shapes = shapes.saturating_add(1);
        let clef = match staff.clef {
            Clef::Treble => crate::score_symbols::CLEF_TREBLE,
            Clef::Bass => crate::score_symbols::CLEF_BASS,
            Clef::Percussion => crate::score_symbols::CLEF_PERC,
        };
        painter.text(
            egui::pos2(rect.left() + 78.0, top + STAFF_H * 0.5),
            egui::Align2::CENTER_CENTER,
            clef,
            crate::score_symbols::font(28.0),
            INK,
        );
        shapes = shapes.saturating_add(1);
        let staff_bottom = top + STAFF_H - 14.0;
        for line in 0..5 {
            let y = staff_bottom - line as f32 * LINE_GAP;
            painter.line_segment(
                [egui::pos2(time_left, y), egui::pos2(rect.right(), y)],
                egui::Stroke::new(1.0, RULE),
            );
            shapes = shapes.saturating_add(1);
        }
        shapes = shapes.saturating_add(paint_bars(
            &painter,
            BarSpan {
                scale,
                view,
                time_left,
                right: rect.right(),
                staff_bottom,
                t0,
                t1,
                meter_num: score.meter_num,
            },
        ));
    }

    let mut holes_drawn = 0u32;
    for rest in &score.rests {
        if rest.start.0 + rest.length.0 < t0.0.min(t1.0) || rest.start.0 > t0.0.max(t1.0) {
            continue;
        }
        if score.staves.get(rest.staff).is_none() {
            continue;
        }
        let top = staff_top(rect, rest.staff);
        let x = time_x(scale, view, time_left, rest.start);
        let y = staff_top_line(top) + LINE_GAP * 2.0;
        painter.text(
            egui::pos2(x + 4.0, y),
            egui::Align2::CENTER_CENTER,
            crate::score_symbols::rest(rest.thirty_seconds),
            crate::score_symbols::font(22.0),
            INK,
        );
        shapes = shapes.saturating_add(1);
    }

    for note in &score.notes {
        if note.start.0 + note.length.0 < t0.0.min(t1.0) || note.start.0 > t0.0.max(t1.0) {
            continue;
        }
        let Some(staff) = score.staves.get(note.staff) else {
            continue;
        };
        let top = staff_top(rect, note.staff);
        let (x, y) = note_center(
            scale, view, time_left, top, staff.clef, note.midi, note.start,
        );
        let selected = selection.contains(&note.hole);
        let fill = if selected {
            SELECT
        } else if color_by_stop {
            stop_ink(&staff.name)
        } else {
            INK
        };
        paint_ledger(&painter, x, top, staff.clef, note.midi, &mut shapes);
        let percussion = staff.clef == Clef::Percussion;
        painter.text(
            egui::pos2(x, y),
            egui::Align2::CENTER_CENTER,
            crate::score_symbols::note_head(note.thirty_seconds, percussion),
            crate::score_symbols::font(22.0),
            fill,
        );
        shapes = shapes.saturating_add(1);
        if note.sharp {
            painter.text(
                egui::pos2(x - 10.0, y),
                egui::Align2::RIGHT_CENTER,
                crate::score_symbols::SHARP,
                crate::score_symbols::font(18.0),
                fill,
            );
            shapes = shapes.saturating_add(1);
        }
        if note.thirty_seconds < 32 {
            let stem_up = y > staff_top_line(top) + LINE_GAP * 2.0;
            let stem_x = if stem_up {
                x + HEAD_W * 0.45
            } else {
                x - HEAD_W * 0.45
            };
            let stem_end = if stem_up { y - 22.0 } else { y + 22.0 };
            painter.line_segment(
                [egui::pos2(stem_x, y), egui::pos2(stem_x, stem_end)],
                egui::Stroke::new(1.2, fill),
            );
            shapes = shapes.saturating_add(1);
            if let Some(flag) = crate::score_symbols::flag(note.thirty_seconds, stem_up) {
                painter.text(
                    egui::pos2(stem_x, stem_end),
                    if stem_up {
                        egui::Align2::LEFT_TOP
                    } else {
                        egui::Align2::LEFT_BOTTOM
                    },
                    flag,
                    crate::score_symbols::font(20.0),
                    fill,
                );
                shapes = shapes.saturating_add(1);
            }
        }
        let nuance = note_nuance(score, note);
        if nuance.picked {
            painter.text(
                egui::pos2(x, y + 9.0),
                egui::Align2::CENTER_CENTER,
                crate::score_symbols::STACCATO,
                crate::score_symbols::font(16.0),
                fill,
            );
            shapes = shapes.saturating_add(1);
        }
        if nuance.octave {
            painter.text(
                egui::pos2(x, top + 4.0),
                egui::Align2::CENTER_TOP,
                "8",
                egui::FontId::proportional(9.0),
                fill,
            );
            shapes = shapes.saturating_add(1);
        }
        holes_drawn = holes_drawn.saturating_add(1);
    }

    let play_x = time_x(scale, view, time_left, TimeUs(playhead_us.max(0)));
    if play_x >= time_left && play_x <= rect.right() {
        painter.line_segment(
            [
                egui::pos2(play_x, rect.top()),
                egui::pos2(play_x, rect.bottom()),
            ],
            egui::Stroke::new(1.5, PLAYHEAD),
        );
        shapes = shapes.saturating_add(1);
    }

    ScorePaint {
        holes_drawn,
        shapes,
    }
}

/// Hole under a score click, if any.
pub fn hit_score(
    book: &Book,
    score: &aprint_kernel::StaffScore,
    rect: egui::Rect,
    view: ViewTransform,
    pos: egui::Pos2,
) -> Option<HoleId> {
    if !rect.contains(pos) || pos.x < rect.left() + GUTTER_W {
        return None;
    }
    let time_left = rect.left() + GUTTER_W;
    let scale = book.scale();
    let mut best: Option<(f32, HoleId)> = None;
    for note in &score.notes {
        let Some(staff) = score.staves.get(note.staff) else {
            continue;
        };
        let top = staff_top(rect, note.staff);
        let (x, y) = note_center(
            scale, view, time_left, top, staff.clef, note.midi, note.start,
        );
        let dx = pos.x - x;
        let dy = pos.y - y;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist <= 8.0 && best.is_none_or(|(best_dist, _)| dist < best_dist) {
            best = Some((dist, note.hole));
        }
    }
    best.map(|(_, id)| id)
}

/// Time under an x position on the score.
pub fn score_time(book: &Book, rect: egui::Rect, view: ViewTransform, x: f32) -> TimeUs {
    x_time(book.scale(), view, rect.left() + GUTTER_W, x)
}

/// Note under a score point, for a hover explanation.
pub fn note_at<'a>(
    book: &Book,
    score: &'a StaffScore,
    rect: egui::Rect,
    view: ViewTransform,
    pos: egui::Pos2,
) -> Option<&'a StaffNote> {
    let id = hit_score(book, score, rect, view, pos)?;
    score.notes.iter().find(|note| note.hole == id)
}

/// One sentence for a note: pitch, nuance, and hole length in millimetres.
pub fn note_explain(book: &Book, score: &StaffScore, note: &StaffNote) -> String {
    let text = crate::i18n::t();
    let nuance = note_nuance(score, note);
    let kind = if nuance.picked {
        text.nuance_picked
    } else if nuance.held {
        text.nuance_held
    } else {
        text.nuance_plain
    };
    let mm = book.scale().time_to_mm(note.length).0;
    let mut line = crate::i18n::fill(
        text.score_note_explain,
        &[
            ("note", &crate::editor_ui::note_text(note.midi)),
            ("nuance", kind),
            ("mm", &format!("{mm:.1}")),
        ],
    );
    if nuance.octave {
        line.push(' ');
        line.push_str(text.nuance_octave);
    }
    line
}

fn staff_top(rect: egui::Rect, index: usize) -> f32 {
    rect.top() + MARK_H + index as f32 * (STAFF_H + STAFF_GAP)
}

fn staff_top_line(staff_top: f32) -> f32 {
    staff_top + STAFF_H - 14.0 - 4.0 * LINE_GAP
}

fn note_center(
    scale: &Scale,
    view: ViewTransform,
    time_left: f32,
    staff_top: f32,
    clef: Clef,
    midi: u8,
    start: TimeUs,
) -> (f32, f32) {
    let x = time_x(scale, view, time_left, start);
    let staff_bottom = staff_top + STAFF_H - 14.0;
    let steps = diatonic_step(midi) - clef_bottom_step(clef);
    let y = staff_bottom - steps as f32 * (LINE_GAP * 0.5);
    (x, y)
}

fn paint_ledger(
    painter: &egui::Painter,
    x: f32,
    staff_top: f32,
    clef: Clef,
    midi: u8,
    shapes: &mut u32,
) {
    let staff_bottom = staff_top + STAFF_H - 14.0;
    let steps = diatonic_step(midi) - clef_bottom_step(clef);
    let mut draw = |step: i32| {
        let y = staff_bottom - step as f32 * (LINE_GAP * 0.5);
        painter.line_segment(
            [egui::pos2(x - 7.0, y), egui::pos2(x + 7.0, y)],
            egui::Stroke::new(1.0, RULE),
        );
        *shapes = shapes.saturating_add(1);
    };
    if steps <= -2 {
        let mut step = -2;
        while step >= steps {
            draw(step);
            step -= 2;
        }
    } else if steps >= 10 {
        let mut step = 10;
        while step <= steps {
            draw(step);
            step += 2;
        }
    }
}

struct BarSpan<'a> {
    scale: &'a Scale,
    view: ViewTransform,
    time_left: f32,
    right: f32,
    staff_bottom: f32,
    t0: TimeUs,
    t1: TimeUs,
    meter_num: u8,
}

fn paint_bars(painter: &egui::Painter, span: BarSpan<'_>) -> u32 {
    let scale = span.scale;
    let view = span.view;
    let time_left = span.time_left;
    let right = span.right;
    let staff_bottom = span.staff_bottom;
    let t0 = span.t0;
    let t1 = span.t1;
    let meter_num = span.meter_num;
    let crotchet = aprint_kernel::DEFAULT_CROCHET_US;
    let bar = crotchet.saturating_mul(i64::from(meter_num.max(1)));
    if bar <= 0 {
        return 0;
    }
    let start = t0.0.min(t1.0).max(0);
    let end = t0.0.max(t1.0);
    let mut time = (start / bar) * bar;
    let mut shapes = 0u32;
    let y0 = staff_bottom - 4.0 * LINE_GAP;
    while time <= end {
        let x = time_x(scale, view, time_left, TimeUs(time));
        if x >= time_left && x <= right {
            painter.line_segment(
                [egui::pos2(x, y0), egui::pos2(x, staff_bottom)],
                egui::Stroke::new(1.0, RULE),
            );
            shapes = shapes.saturating_add(1);
        }
        time = time.saturating_add(bar);
        if time == 0 {
            break;
        }
    }
    shapes
}

fn time_x(scale: &Scale, view: ViewTransform, time_left: f32, time: TimeUs) -> f32 {
    let mm = scale.time_to_mm(time).0;
    time_left + ((mm - view.origin_x_mm) * px(view.px_per_mm)) as f32
}

fn x_time(scale: &Scale, view: ViewTransform, time_left: f32, x: f32) -> TimeUs {
    let mm = view.origin_x_mm + f64::from(x - time_left) / px(view.px_per_mm);
    scale.mm_to_time(aprint_kernel::Mm(mm))
}

fn stop_ink(name: &str) -> egui::Color32 {
    match name {
        "CHANT" => egui::Color32::from_rgb(160, 40, 40),
        "ACCOMPAGNEMENT" => egui::Color32::from_rgb(40, 110, 50),
        "BASSE" => egui::Color32::from_rgb(50, 50, 60),
        "CONTRECHANT" | "CONTRECHAMP" => egui::Color32::from_rgb(40, 70, 150),
        _ => egui::Color32::from_rgb(90, 90, 90),
    }
}

fn px(value: f64) -> f64 {
    if value.is_finite() && value > 1e-6 {
        value
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::{staff_score, Book, Hole, ScaleBuilder, TrackDef, TrackIndex};

    fn book() -> Book {
        let scale = ScaleBuilder::new("score")
            .width(aprint_kernel::Mm(80.0))
            .first_track_axis(aprint_kernel::Mm(5.0))
            .track_width(aprint_kernel::Mm(2.0))
            .intertrack(aprint_kernel::Mm(3.0))
            .speed_mm_s(50.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 72,
                    pipe_stop_group: Some("CHANT".into()),
                },
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: Some("CHANT".into()),
                },
            ])
            .pipe_stops(vec![aprint_kernel::PipeStopGroup {
                name: "CHANT".into(),
                stops: vec![],
            }])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "score");
        book.add_hole(Hole::new(TrackIndex(1), TimeUs(0), TimeUs(500_000)))
            .unwrap();
        book
    }

    #[test]
    fn visible_ids_keep_only_holes_in_the_time_span() {
        let book = book();
        let ids = visible_score_ids(&book, TimeUs(0), TimeUs(50_000));
        assert_eq!(ids.len(), 1);
        let none = visible_score_ids(&book, TimeUs(800_000), TimeUs(900_000));
        assert!(none.is_empty());
    }

    #[test]
    fn a_click_on_the_note_hits_the_hole() {
        let book = book();
        let view = ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: 4.0,
        };
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 120.0));
        let score = staff_score(&book);
        let note = &score.notes[0];
        let staff = &score.staves[note.staff];
        let (x, y) = note_center(
            book.scale(),
            view,
            GUTTER_W,
            staff_top(rect, note.staff),
            staff.clef,
            note.midi,
            note.start,
        );
        let hit = hit_score(&book, &score, rect, view, egui::pos2(x, y));
        assert!(hit.is_some());
        let miss = hit_score(&book, &score, rect, view, egui::pos2(10.0, y));
        assert!(miss.is_none());
    }
}
