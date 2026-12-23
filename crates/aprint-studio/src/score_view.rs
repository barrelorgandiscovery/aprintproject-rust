//! Staff score under the book carton.
//!
//! Time uses the same millimetre origin as the carton. The staff zoom is its
//! own. Each staff is a pipe-stop group, plus percussion. Note heads keep the
//! hole id so a click selects the same hole as the carton.

use std::collections::HashSet;

use aprint_kernel::{
    clef_bottom_step, diatonic_step, note_nuance, percussion_step, Accidental, Book, Clef, HoleId,
    Scale, StaffChord, StaffNote, StaffScore, TimeUs,
};
use eframe::egui;

use crate::view::ViewTransform;

/// Width of the staff-name and clef gutter, in points.
pub const GUTTER_W: f32 = 128.0;
/// Default height of the score strip, in points.
pub const DEFAULT_HEIGHT: f32 = 480.0;
/// Tallest score strip the splitter and preferences keep.
pub const MAX_HEIGHT: f32 = 800.0;
/// Height of one staff, including ledger room.
pub const STAFF_H: f32 = 88.0;
/// Gap between staves.
pub const STAFF_GAP: f32 = 18.0;
/// Room above the first staff for register marks.
pub const MARK_H: f32 = 18.0;
/// Smallest height the splitter leaves for the score.
pub const MIN_HEIGHT: f32 = 96.0;
/// Smallest height the splitter leaves for the carton.
pub const MIN_CARTON: f32 = 120.0;
const MARK_ROW: f32 = 16.0;
const LABEL_PX: f32 = 8.4;
const STAFF_PAD_TOP: f32 = 10.0;
const STAFF_PAD_BOTTOM: f32 = 12.0;

const PAPER: egui::Color32 = egui::Color32::from_rgb(250, 248, 244);
const INK: egui::Color32 = egui::Color32::from_rgb(40, 40, 40);
const SELECT: egui::Color32 = egui::Color32::from_rgb(20, 80, 160);
const PLAYHEAD: egui::Color32 = egui::Color32::from_rgb(180, 32, 32);
const RULE: egui::Color32 = egui::Color32::from_rgb(80, 76, 70);
const LINE_GAP: f32 = 8.0;
const HEAD_W: f32 = 10.0;
const STEM_LEN: f32 = 26.0;
const STEM_HALF: f32 = 0.7;
const BEAM_THICK: f32 = 3.0;
const BEAM_GAP: f32 = 2.0;
const BEAM_HOOK: f32 = 7.0;

/// What one score paint submitted.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScorePaint {
    /// Holes drawn on the score.
    pub holes_drawn: u32,
    /// Shapes submitted for staves, notes, marks, and the playhead.
    pub shapes: u32,
}

/// Height needed to draw every staff, including ledger notes and stacked marks.
pub fn content_height(book: &Book, score: &StaffScore, view: ViewTransform) -> f32 {
    ScoreLayout::compute(book, score, view)
        .height
        .max(MIN_HEIGHT)
}

/// Vertical placement of marks and staves for one score paint.
struct ScoreLayout {
    mark_h: f32,
    bands: Vec<StaffBand>,
    height: f32,
}

struct StaffBand {
    top: f32,
    bottom_line: f32,
}

impl ScoreLayout {
    fn compute(book: &Book, score: &StaffScore, view: ViewTransform) -> Self {
        let mark_h = mark_band_height(book, score, view);
        let mut bands = Vec::with_capacity(score.staves.len());
        let mut y = mark_h;
        for index in 0..score.staves.len() {
            let (bottom_line, height) = staff_band_metrics(score, index);
            bands.push(StaffBand {
                top: y,
                bottom_line: y + bottom_line,
            });
            y += height + STAFF_GAP;
        }
        if !bands.is_empty() {
            y -= STAFF_GAP;
        }
        Self {
            mark_h,
            bands,
            height: y.max(mark_h),
        }
    }

    fn staff_top(&self, rect: egui::Rect, index: usize) -> f32 {
        rect.top()
            + self
                .bands
                .get(index)
                .map(|band| band.top)
                .unwrap_or(self.mark_h)
    }

    fn staff_bottom(&self, rect: egui::Rect, index: usize) -> f32 {
        rect.top()
            + self
                .bands
                .get(index)
                .map(|band| band.bottom_line)
                .unwrap_or(self.mark_h + STAFF_H - 16.0)
    }
}

fn estimated_label_width(label: &str) -> f32 {
    label.chars().count() as f32 * LABEL_PX + 6.0
}

fn mark_rows(book: &Book, score: &StaffScore, view: ViewTransform) -> Vec<u8> {
    let scale = book.scale();
    let mut last_right: Vec<f32> = Vec::new();
    let mut rows = Vec::with_capacity(score.marks.len());
    for mark in &score.marks {
        let x = (scale.time_to_mm(mark.start).0 * px(view.px_per_mm)) as f32;
        let right = x + estimated_label_width(&mark.label);
        let mut row = 0usize;
        while row < last_right.len() && x < last_right[row] + 4.0 {
            row += 1;
        }
        if row == last_right.len() {
            last_right.push(right);
        } else {
            last_right[row] = right;
        }
        rows.push(u8::try_from(row).unwrap_or(u8::MAX));
    }
    rows
}

fn mark_band_height(book: &Book, score: &StaffScore, view: ViewTransform) -> f32 {
    let rows = mark_rows(book, score, view);
    let depth = rows.iter().copied().max().unwrap_or(0).saturating_add(1);
    (4.0 + f32::from(depth) * MARK_ROW).max(MARK_H)
}

fn staff_band_metrics(score: &StaffScore, staff_index: usize) -> (f32, f32) {
    let Some(staff) = score.staves.get(staff_index) else {
        return (STAFF_H - 16.0, STAFF_H);
    };
    let mut min_step = 0i32;
    let mut max_step = 8i32;
    for note in &score.notes {
        if note.staff != staff_index {
            continue;
        }
        let step = note_step(staff.clef, note.midi);
        min_step = min_step.min(step);
        max_step = max_step.max(step);
    }
    let mut stem_up = false;
    let mut stem_down = false;
    for chord in &score.chords {
        if chord.staff != staff_index {
            continue;
        }
        if chord.stem_up {
            stem_up = true;
        } else {
            stem_down = true;
        }
    }
    let half = LINE_GAP * 0.5;
    let extra_above = (max_step - 8).max(0) as f32 * half;
    let extra_below = (-min_step).max(0) as f32 * half;
    let stem_above = if stem_up { STEM_LEN } else { 8.0 };
    let stem_below = if stem_down { STEM_LEN } else { 8.0 };
    let bottom_line = STAFF_PAD_TOP + extra_above + stem_above + 4.0 * LINE_GAP;
    let height = (bottom_line + STAFF_PAD_BOTTOM + extra_below + stem_below).max(STAFF_H);
    (bottom_line, height)
}

/// Visible time span of the carton view, in microseconds.
pub fn visible_time(scale: &Scale, view: ViewTransform, width_px: f32) -> (TimeUs, TimeUs) {
    let left_mm = view.origin_x_mm;
    let right_mm = view.origin_x_mm + f64::from(width_px) / px(view.px_per_mm);
    let t0 = scale.mm_to_time(aprint_kernel::Mm(left_mm.min(right_mm)));
    let t1 = scale.mm_to_time(aprint_kernel::Mm(left_mm.max(right_mm)));
    (t0, t1)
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
    let _ = draw.color_by_stop;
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
    let overview = overview_view(scale, view, score.crotchet_us);
    let layout = ScoreLayout::compute(book, score, view);

    shapes = shapes.saturating_add(paint_marks(
        &painter,
        MarkSpan {
            rect,
            scale,
            view,
            time_left,
            score,
            t0,
            t1,
        },
        book,
    ));

    for (index, staff) in score.staves.iter().enumerate() {
        let staff_bottom = layout.staff_bottom(rect, index);
        painter.text(
            egui::pos2(rect.left() + 4.0, staff_bottom - 2.0 * LINE_GAP),
            egui::Align2::LEFT_CENTER,
            &staff.name,
            egui::FontId::proportional(11.0),
            INK,
        );
        shapes = shapes.saturating_add(1);
        paint_clef(
            &painter,
            rect.left() + 78.0,
            staff_bottom,
            staff.clef,
            &mut shapes,
        );
        for line in 0..5 {
            let y = staff_bottom - line as f32 * LINE_GAP;
            painter.line_segment(
                [egui::pos2(time_left, y), egui::pos2(rect.right(), y)],
                egui::Stroke::new(1.0, RULE),
            );
            shapes = shapes.saturating_add(1);
        }
    }
    if !score.staves.is_empty() {
        let (bar_top, bar_bottom) = system_bar_span(rect, &layout);
        shapes = shapes.saturating_add(paint_bars(
            &painter,
            BarSpan {
                scale,
                view,
                time_left,
                right: rect.right(),
                y_top: bar_top,
                y_bottom: bar_bottom,
                t0,
                t1,
                meter_num: score.meter_num,
                crotchet_us: score.crotchet_us,
            },
        ));
    }

    let mut holes_drawn = 0u32;
    if !overview {
        for rest in &score.rests {
            if rest.start.0 + rest.length.0 < t0.0.min(t1.0) || rest.start.0 > t0.0.max(t1.0) {
                continue;
            }
            if score.staves.get(rest.staff).is_none() {
                continue;
            }
            let x = time_x(scale, view, time_left, rest.start);
            let y = rest_y(layout.staff_bottom(rect, rest.staff), rest.thirty_seconds);
            crate::score_symbols::paint_origin(
                &painter,
                egui::pos2(x, y),
                crate::score_symbols::rest(rest.thirty_seconds),
                glyph_size(),
                INK,
            );
            shapes = shapes.saturating_add(1);
        }
    }

    let mut beam_done = HashSet::new();
    for chord in &score.chords {
        if !chord_visible(score, chord, t0, t1) {
            continue;
        }
        let Some(staff) = score.staves.get(chord.staff) else {
            continue;
        };
        let staff_bottom = layout.staff_bottom(rect, chord.staff);
        let chord_draw = chord_layout(
            scale,
            view,
            time_left,
            staff_bottom,
            staff.clef,
            score,
            chord,
        );
        for head in &chord_draw.heads {
            let selected = selection.contains(&head.hole);
            let fill = if selected { SELECT } else { INK };
            if staff.clef != Clef::Percussion {
                paint_ledger(
                    &painter,
                    head.x,
                    staff_bottom,
                    staff.clef,
                    head.midi,
                    &mut shapes,
                );
            }
            let head_glyph =
                crate::score_symbols::note_head_ticks(chord.ticks, staff.clef == Clef::Percussion);
            let half = crate::score_symbols::head_width(glyph_size()) * 0.5;
            crate::score_symbols::paint_origin(
                &painter,
                egui::pos2(head.x - half, head.y),
                head_glyph,
                glyph_size(),
                fill,
            );
            shapes = shapes.saturating_add(1);
            if !overview {
                paint_accidental(
                    &painter,
                    head.x,
                    head.y,
                    score.notes[head.note].accidental,
                    fill,
                    &mut shapes,
                );
            }
            let note = &score.notes[head.note];
            if !overview && note_nuance(score, note).picked && note.length.0 < score.crotchet_us / 8
            {
                crate::score_symbols::paint_origin(
                    &painter,
                    egui::pos2(head.x, head.y + LINE_GAP),
                    crate::score_symbols::STACCATO,
                    14.0,
                    fill,
                );
                shapes = shapes.saturating_add(1);
            }
            holes_drawn = holes_drawn.saturating_add(1);
        }
        if overview || chord.ticks >= 192 || staff.clef == Clef::Percussion {
            continue;
        }
        let fill = if chord_draw
            .heads
            .iter()
            .any(|head| selection.contains(&head.hole))
        {
            SELECT
        } else {
            INK
        };
        if let Some(beam) = chord.beam {
            if beam_done.insert(beam) {
                shapes = shapes.saturating_add(paint_beam(
                    &painter,
                    BeamDraw {
                        scale,
                        view,
                        time_left,
                        staff_bottom,
                        clef: staff.clef,
                        score,
                        beam,
                        selection,
                    },
                ));
            }
        } else {
            shapes = shapes.saturating_add(paint_stem_and_flag(&painter, &chord_draw, chord, fill));
        }
    }
    if !overview {
        shapes = shapes.saturating_add(paint_tuplets(
            &painter,
            MarkSpan {
                rect,
                scale,
                view,
                time_left,
                score,
                t0,
                t1,
            },
            &layout,
            rect,
        ));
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
    let layout = ScoreLayout::compute(book, score, view);
    let mut best: Option<(f32, HoleId)> = None;
    for chord in &score.chords {
        let Some(staff) = score.staves.get(chord.staff) else {
            continue;
        };
        let staff_bottom = layout.staff_bottom(rect, chord.staff);
        let chord_draw = chord_layout(
            scale,
            view,
            time_left,
            staff_bottom,
            staff.clef,
            score,
            chord,
        );
        for head in chord_draw.heads {
            let dx = pos.x - head.x;
            let dy = pos.y - head.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= 9.0 && best.is_none_or(|(best_dist, _)| dist < best_dist) {
                best = Some((dist, head.hole));
            }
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

fn glyph_size() -> f32 {
    LINE_GAP * 3.4
}

/// Overview starts when an eighth is narrower than this, in points.
pub const OVERVIEW_EIGHTH_PX: f32 = 28.0;

fn overview_view(scale: &Scale, view: ViewTransform, crotchet_us: i64) -> bool {
    let eighth = TimeUs((crotchet_us / 2).max(1));
    let width = (scale.time_to_mm(eighth).0 * view.px_per_mm) as f32;
    width < OVERVIEW_EIGHTH_PX
}

/// Score zoom that keeps an eighth wide enough for the full reading.
pub fn readable_px_per_mm(scale: &Scale, crotchet_us: i64) -> f64 {
    let eighth = TimeUs((crotchet_us / 2).max(1));
    let mm = scale.time_to_mm(eighth).0.max(0.1);
    (f64::from(OVERVIEW_EIGHTH_PX) + 8.0) / mm
}

struct MarkSpan<'a> {
    rect: egui::Rect,
    scale: &'a Scale,
    view: ViewTransform,
    time_left: f32,
    score: &'a StaffScore,
    t0: TimeUs,
    t1: TimeUs,
}

fn paint_marks(painter: &egui::Painter, span: MarkSpan<'_>, book: &Book) -> u32 {
    let rect = span.rect;
    let scale = span.scale;
    let view = span.view;
    let time_left = span.time_left;
    let score = span.score;
    let t0 = span.t0;
    let t1 = span.t1;
    let rows = mark_rows(book, score, view);
    let mut shapes = 0u32;
    for (mark, row) in score.marks.iter().zip(rows) {
        if mark.start.0 + 1 < t0.0.min(t1.0) || mark.start.0 > t0.0.max(t1.0) {
            continue;
        }
        let x = time_x(scale, view, time_left, mark.start);
        painter.text(
            egui::pos2(x, rect.top() + 2.0 + f32::from(row) * MARK_ROW),
            egui::Align2::LEFT_TOP,
            &mark.label,
            egui::FontId::proportional(10.0),
            INK,
        );
        shapes = shapes.saturating_add(1);
    }
    shapes
}

fn paint_clef(painter: &egui::Painter, x: f32, bottom: f32, clef: Clef, shapes: &mut u32) {
    let size = LINE_GAP * 4.2;
    let (glyph, y) = match clef {
        Clef::Treble => (crate::score_symbols::CLEF_TREBLE, bottom - LINE_GAP),
        // The bass-clef origin sits below the glyph. The F line runs between
        // the two dots, 660 font units above that origin.
        Clef::Bass => (
            crate::score_symbols::CLEF_BASS,
            bottom - 3.0 * LINE_GAP + size * (660.0 / 1024.0),
        ),
        Clef::Percussion => (crate::score_symbols::CLEF_PERC, bottom - 2.0 * LINE_GAP),
    };
    crate::score_symbols::paint_origin(painter, egui::pos2(x, y), glyph, size, INK);
    *shapes = shapes.saturating_add(1);
}

fn rest_y(bottom: f32, thirty_seconds: u16) -> f32 {
    if thirty_seconds >= 32 {
        bottom - 3.0 * LINE_GAP
    } else {
        bottom - 2.0 * LINE_GAP
    }
}

fn chord_visible(score: &StaffScore, chord: &StaffChord, t0: TimeUs, t1: TimeUs) -> bool {
    chord.notes.iter().any(|&index| {
        let note = &score.notes[index];
        !(note.start.0 + note.length.0 < t0.0.min(t1.0) || note.start.0 > t0.0.max(t1.0))
    })
}

struct HeadLayout {
    note: usize,
    hole: HoleId,
    midi: u8,
    x: f32,
    y: f32,
}

struct ChordLayout {
    heads: Vec<HeadLayout>,
    stem_x: f32,
    stem_y0: f32,
    stem_y1: f32,
}

fn chord_layout(
    scale: &Scale,
    view: ViewTransform,
    time_left: f32,
    staff_bottom: f32,
    clef: Clef,
    score: &StaffScore,
    chord: &StaffChord,
) -> ChordLayout {
    let x = time_x(scale, view, time_left, chord.start);
    let mut heads = Vec::new();
    for &index in &chord.notes {
        let note = &score.notes[index];
        let step = note_step(clef, note.midi);
        heads.push(HeadLayout {
            note: index,
            hole: note.hole,
            midi: note.midi,
            x,
            y: staff_bottom - step as f32 * (LINE_GAP * 0.5),
        });
    }
    heads.sort_by_key(|head| head.y as i32);
    for pair in 0..heads.len().saturating_sub(1) {
        let dy = (heads[pair].y - heads[pair + 1].y).abs();
        if dy <= LINE_GAP * 0.6 {
            heads[pair + 1].x += HEAD_W * 0.85;
        }
    }
    let half = crate::score_symbols::head_width(glyph_size()) * 0.5;
    let stem_x = stem_x_for(&heads, chord.stem_up, x, half);
    let (stem_y0, stem_y1) = stem_span(&heads, chord.stem_up);
    ChordLayout {
        heads,
        stem_x,
        stem_y0,
        stem_y1,
    }
}

fn stem_x_for(heads: &[HeadLayout], stem_up: bool, fallback: f32, half_w: f32) -> f32 {
    // `fallback` is a head centre, used only when the chord has no heads.
    // A previous stem x already includes `half_w`, so folding it in would
    // push a beamed stem a second half-width away from the note.
    let edge = if heads.is_empty() {
        fallback
    } else if stem_up {
        heads
            .iter()
            .map(|head| head.x)
            .fold(f32::NEG_INFINITY, f32::max)
    } else {
        heads
            .iter()
            .map(|head| head.x)
            .fold(f32::INFINITY, f32::min)
    };
    if stem_up {
        edge + half_w
    } else {
        edge - half_w
    }
}

fn stem_span(heads: &[HeadLayout], stem_up: bool) -> (f32, f32) {
    let top_head = heads.iter().map(|head| head.y).fold(f32::MAX, f32::min);
    let bottom_head = heads.iter().map(|head| head.y).fold(f32::MIN, f32::max);
    if stem_up {
        (bottom_head, top_head - STEM_LEN)
    } else {
        (top_head, bottom_head + STEM_LEN)
    }
}

fn note_step(clef: Clef, midi: u8) -> i32 {
    if clef == Clef::Percussion {
        percussion_step(midi)
    } else {
        diatonic_step(midi) - clef_bottom_step(clef)
    }
}

fn paint_accidental(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    accidental: Accidental,
    fill: egui::Color32,
    shapes: &mut u32,
) {
    let glyph = match accidental {
        Accidental::None => return,
        Accidental::Sharp => crate::score_symbols::SHARP,
        Accidental::Natural => crate::score_symbols::NATURAL,
    };
    let size = glyph_size() * 0.85;
    let width = size * (218.0 / 1024.0);
    crate::score_symbols::paint_origin(
        painter,
        egui::pos2(x - HEAD_W * 0.55 - width, y),
        glyph,
        size,
        fill,
    );
    *shapes = shapes.saturating_add(1);
}

fn paint_stem_and_flag(
    painter: &egui::Painter,
    layout: &ChordLayout,
    chord: &StaffChord,
    fill: egui::Color32,
) -> u32 {
    let mut shapes = 1u32;
    painter.line_segment(
        [
            egui::pos2(layout.stem_x, layout.stem_y0),
            egui::pos2(layout.stem_x, layout.stem_y1),
        ],
        egui::Stroke::new(1.3, fill),
    );
    if let Some(flag) = crate::score_symbols::flag(
        aprint_kernel::ticks_to_thirty_seconds(chord.ticks),
        chord.stem_up,
    ) {
        paint_flag(
            painter,
            layout.stem_x,
            layout.stem_y1,
            flag,
            chord.stem_up,
            fill,
        );
        shapes = shapes.saturating_add(1);
    }
    shapes
}

struct BeamDraw<'a> {
    scale: &'a Scale,
    view: ViewTransform,
    time_left: f32,
    staff_bottom: f32,
    clef: Clef,
    score: &'a StaffScore,
    beam: usize,
    selection: &'a HashSet<HoleId>,
}

fn paint_beam(painter: &egui::Painter, draw: BeamDraw<'_>) -> u32 {
    let scale = draw.scale;
    let view = draw.view;
    let time_left = draw.time_left;
    let staff_bottom = draw.staff_bottom;
    let clef = draw.clef;
    let score = draw.score;
    let beam = draw.beam;
    let selection = draw.selection;
    let members: Vec<&StaffChord> = score
        .chords
        .iter()
        .filter(|chord| chord.beam == Some(beam))
        .collect();
    if members.len() < 2 {
        return 0;
    }
    let mut shapes = 0u32;
    let mut layouts = Vec::new();
    let selected = members.iter().any(|chord| {
        chord
            .notes
            .iter()
            .any(|&index| selection.contains(&score.notes[index].hole))
    });
    let fill = if selected { SELECT } else { INK };
    let stem_up = members.iter().filter(|chord| chord.stem_up).count() * 2 >= members.len();
    for chord in &members {
        let mut layout = chord_layout(scale, view, time_left, staff_bottom, clef, score, chord);
        let half = crate::score_symbols::head_width(glyph_size()) * 0.5;
        layout.stem_x = stem_x_for(&layout.heads, stem_up, layout.stem_x, half);
        layouts.push(layout);
    }
    let beam_y = if stem_up {
        layouts
            .iter()
            .map(|layout| {
                layout
                    .heads
                    .iter()
                    .map(|head| head.y)
                    .fold(f32::MAX, f32::min)
            })
            .fold(f32::MAX, f32::min)
            - STEM_LEN
    } else {
        layouts
            .iter()
            .map(|layout| {
                layout
                    .heads
                    .iter()
                    .map(|head| head.y)
                    .fold(f32::MIN, f32::max)
            })
            .fold(f32::MIN, f32::max)
            + STEM_LEN
    };
    for layout in &layouts {
        let attach = if stem_up {
            layout
                .heads
                .iter()
                .map(|head| head.y)
                .fold(f32::MIN, f32::max)
        } else {
            layout
                .heads
                .iter()
                .map(|head| head.y)
                .fold(f32::MAX, f32::min)
        };
        let stem_end = if stem_up {
            beam_y + BEAM_THICK
        } else {
            beam_y - BEAM_THICK
        };
        painter.line_segment(
            [
                egui::pos2(layout.stem_x, attach),
                egui::pos2(layout.stem_x, stem_end),
            ],
            egui::Stroke::new(1.4, fill),
        );
        shapes = shapes.saturating_add(1);
    }
    let max_beams = members
        .iter()
        .map(|chord| crate::score_symbols::beam_count(chord.ticks))
        .max()
        .unwrap_or(1);
    for level in 0..max_beams {
        let y = if stem_up {
            beam_y + f32::from(level) * (BEAM_THICK + BEAM_GAP)
        } else {
            beam_y - f32::from(level) * (BEAM_THICK + BEAM_GAP)
        };
        shapes = shapes.saturating_add(paint_beam_level(
            painter,
            &layouts,
            members.as_slice(),
            level,
            y,
            stem_up,
            fill,
        ));
    }
    shapes
}

fn paint_beam_level(
    painter: &egui::Painter,
    layouts: &[ChordLayout],
    members: &[&StaffChord],
    level: u8,
    y: f32,
    stem_up: bool,
    fill: egui::Color32,
) -> u32 {
    let mut shapes = 0u32;
    let mut index = 0usize;
    while index < members.len() {
        if crate::score_symbols::beam_count(members[index].ticks) <= level {
            index += 1;
            continue;
        }
        let mut last = index + 1;
        while last < members.len() && crate::score_symbols::beam_count(members[last].ticks) > level
        {
            last += 1;
        }
        let x0 = layouts[index].stem_x;
        let x1 = if last - index == 1 {
            // A lone secondary beam hooks toward the neighbour it belongs with.
            if index + 1 < members.len() {
                x0 + BEAM_HOOK
            } else {
                x0 - BEAM_HOOK
            }
        } else {
            layouts[last - 1].stem_x
        };
        let left = x0.min(x1) - STEM_HALF;
        let right = x0.max(x1) + STEM_HALF;
        let (top, bottom) = if stem_up {
            (y, y + BEAM_THICK)
        } else {
            (y - BEAM_THICK, y)
        };
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom)),
            0.0,
            fill,
        );
        shapes = shapes.saturating_add(1);
        index = last;
    }
    shapes
}

fn paint_tuplets(
    painter: &egui::Painter,
    span: MarkSpan<'_>,
    layout: &ScoreLayout,
    rect: egui::Rect,
) -> u32 {
    let scale = span.scale;
    let view = span.view;
    let time_left = span.time_left;
    let score = span.score;
    let t0 = span.t0;
    let t1 = span.t1;
    let mut shapes = 0u32;
    let mut index = 0usize;
    while index < score.chords.len() {
        if score.chords[index].tuplet != 3 {
            index += 1;
            continue;
        }
        let staff = score.chords[index].staff;
        let mut last = index + 1;
        while last < score.chords.len()
            && score.chords[last].staff == staff
            && score.chords[last].tuplet == 3
        {
            last += 1;
        }
        if chord_visible(score, &score.chords[index], t0, t1)
            || chord_visible(score, &score.chords[last - 1], t0, t1)
        {
            let top = layout.staff_top(rect, staff);
            let x0 = time_x(scale, view, time_left, score.chords[index].start);
            let x1 = time_x(scale, view, time_left, score.chords[last - 1].start);
            let y = top + 4.0;
            painter.line_segment(
                [egui::pos2(x0, y), egui::pos2(x1, y)],
                egui::Stroke::new(1.0, INK),
            );
            painter.text(
                egui::pos2((x0 + x1) * 0.5, y - 1.0),
                egui::Align2::CENTER_BOTTOM,
                "3",
                egui::FontId::proportional(10.0),
                INK,
            );
            shapes = shapes.saturating_add(2);
        }
        index = last;
    }
    shapes
}

fn paint_flag(
    painter: &egui::Painter,
    stem_x: f32,
    stem_end: f32,
    flag: char,
    stem_up: bool,
    fill: egui::Color32,
) {
    let size = glyph_size();
    // Up-flags keep a left bearing so the stem can sit on the origin. Shift
    // the origin so the ink meets the stem. Down-flags already start at x = 0.
    let ink_left = if stem_up {
        size * (282.0 / 1024.0)
    } else {
        0.0
    };
    crate::score_symbols::paint_origin(
        painter,
        egui::pos2(stem_x - ink_left, stem_end),
        flag,
        size,
        fill,
    );
}

fn paint_ledger(
    painter: &egui::Painter,
    x: f32,
    staff_bottom: f32,
    clef: Clef,
    midi: u8,
    shapes: &mut u32,
) {
    let steps = note_step(clef, midi);
    let mut draw = |step: i32| {
        let y = staff_bottom - step as f32 * (LINE_GAP * 0.5);
        let half = crate::score_symbols::head_width(glyph_size()) * 0.5 + 2.0;
        painter.line_segment(
            [egui::pos2(x - half, y), egui::pos2(x + half, y)],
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
    y_top: f32,
    y_bottom: f32,
    t0: TimeUs,
    t1: TimeUs,
    meter_num: u8,
    crotchet_us: i64,
}

/// Top line of the first staff through the bottom line of the last staff.
fn system_bar_span(rect: egui::Rect, layout: &ScoreLayout) -> (f32, f32) {
    let last = layout.bands.len().saturating_sub(1);
    let top = layout.staff_bottom(rect, 0) - 4.0 * LINE_GAP;
    let bottom = layout.staff_bottom(rect, last);
    (top, bottom)
}

fn paint_bars(painter: &egui::Painter, span: BarSpan<'_>) -> u32 {
    let bar = span
        .crotchet_us
        .saturating_mul(i64::from(span.meter_num.max(1)));
    if bar <= 0 {
        return 0;
    }
    let start = span.t0.0.min(span.t1.0).max(0);
    let end = span.t0.0.max(span.t1.0);
    let mut time = (start / bar) * bar;
    let mut shapes = 0u32;
    while time <= end {
        let x = time_x(span.scale, span.view, span.time_left, TimeUs(time));
        if x >= span.time_left && x <= span.right {
            painter.line_segment(
                [egui::pos2(x, span.y_top), egui::pos2(x, span.y_bottom)],
                egui::Stroke::new(1.2, RULE),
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

    fn beam_book() -> Book {
        let mut book = book();
        book.add_event(
            TimeUs(0),
            aprint_kernel::Event::Tempo {
                crotchet: TimeUs(500_000),
            },
        );
        book.add_hole(Hole::new(TrackIndex(1), TimeUs(250_000), TimeUs(180_000)))
            .unwrap();
        book
    }

    fn flatten(shape: &egui::Shape, out: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    flatten(shape, out);
                }
            }
            other => out.push(other.clone()),
        }
    }

    #[test]
    fn a_beamed_stem_meets_the_note_head() {
        let book = beam_book();
        let score = staff_score(&book);
        assert!(score.chords.iter().all(|chord| chord.beam.is_some()));
        let view = ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: 8.0,
        };
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(500.0, 160.0));
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            paint_score(
                ui.painter(),
                rect,
                ScoreDraw {
                    book: &book,
                    score: &score,
                    view,
                    playhead_us: 0,
                    selection: &HashSet::new(),
                    color_by_stop: false,
                },
            );
        });
        let mut shapes = Vec::new();
        for clipped in &output.shapes {
            flatten(&clipped.shape, &mut shapes);
        }
        let mut heads = Vec::new();
        let mut stems = Vec::new();
        for shape in &shapes {
            match shape {
                egui::Shape::Text(text) => {
                    let Some(glyph) = text.galley.rows.first().and_then(|row| row.glyphs.first())
                    else {
                        continue;
                    };
                    if glyph.chr == crate::score_symbols::HEAD_FULL {
                        let left = text.pos.x + glyph.pos.x + glyph.uv_rect.offset.x;
                        heads.push((left, left + glyph.uv_rect.size.x));
                    }
                }
                egui::Shape::LineSegment { points, stroke }
                    if (points[0].x - points[1].x).abs() < 0.1
                        && (stroke.width - 1.4).abs() < 0.05 =>
                {
                    stems.push(points[0].x);
                }
                _ => {}
            }
        }
        output.textures_delta.clear();
        assert_eq!(heads.len(), 2);
        assert_eq!(stems.len(), 2);
        for stem_x in stems {
            let meets = heads
                .iter()
                .any(|&(left, right)| stem_x >= left - 0.6 && stem_x <= right + 0.6);
            assert!(meets, "beamed stem {stem_x} misses heads {heads:?}");
        }
    }

    #[test]
    fn a_click_on_the_note_hits_the_hole() {
        let book = book();
        let view = ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: 4.0,
        };
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 160.0));
        let score = staff_score(&book);
        let note = &score.notes[0];
        let staff = &score.staves[note.staff];
        let chord = &score.chords[note.chord];
        let score_layout = ScoreLayout::compute(&book, &score, view);
        let layout = chord_layout(
            book.scale(),
            view,
            GUTTER_W,
            score_layout.staff_bottom(rect, note.staff),
            staff.clef,
            &score,
            chord,
        );
        let head = &layout.heads[0];
        let hit = hit_score(&book, &score, rect, view, egui::pos2(head.x, head.y));
        assert!(hit.is_some());
        let miss = hit_score(&book, &score, rect, view, egui::pos2(10.0, head.y));
        assert!(miss.is_none());
        let half = crate::score_symbols::head_width(glyph_size()) * 0.5;
        let on_head = (layout.stem_x - (head.x + half)).abs() < 0.01
            || (layout.stem_x - (head.x - half)).abs() < 0.01;
        assert!(on_head, "stem {} head {}", layout.stem_x, head.x);
    }

    #[test]
    fn system_bars_run_from_the_first_staff_to_the_last() {
        let book = book();
        let score = staff_score(&book);
        let view = ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: 4.0,
        };
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 360.0));
        let layout = ScoreLayout::compute(&book, &score, view);
        let (top, bottom) = system_bar_span(rect, &layout);
        let first_top = layout.staff_bottom(rect, 0) - 4.0 * LINE_GAP;
        let last = score.staves.len().saturating_sub(1);
        let last_bottom = layout.staff_bottom(rect, last);
        assert!((top - first_top).abs() < 0.01);
        assert!((bottom - last_bottom).abs() < 0.01);
        assert!(bottom >= top + 4.0 * LINE_GAP);
    }

    #[test]
    fn stacked_marks_keep_their_own_row() {
        let scale = ScaleBuilder::new("marks")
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
                TrackDef::RegisterStart {
                    group: "CHANT".into(),
                    stop: "FLUTE".into(),
                    length: None,
                    delay: None,
                },
                TrackDef::RegisterReset {
                    group: "CHANT".into(),
                    length: None,
                    delay: None,
                },
            ])
            .pipe_stops(vec![aprint_kernel::PipeStopGroup {
                name: "CHANT".into(),
                stops: vec![],
            }])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "marks");
        book.add_hole(Hole::new(TrackIndex(1), TimeUs(0), TimeUs(80_000)))
            .unwrap();
        book.add_hole(Hole::new(TrackIndex(2), TimeUs(20_000), TimeUs(80_000)))
            .unwrap();
        let score = staff_score(&book);
        assert_eq!(score.marks.len(), 2);
        let view = ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: 8.0,
        };
        let rows = mark_rows(&book, &score, view);
        assert_eq!(rows.len(), 2);
        assert_ne!(rows[0], rows[1]);
    }

    #[test]
    fn overview_starts_when_an_eighth_is_narrower_than_the_reading_width() {
        let book = book();
        let scale = book.scale();
        let crotchet = 500_000;
        let eighth_mm = scale.time_to_mm(TimeUs(crotchet / 2)).0;
        let narrow = ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: f64::from(OVERVIEW_EIGHTH_PX - 1.0) / eighth_mm,
        };
        let wide = ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: f64::from(OVERVIEW_EIGHTH_PX + 1.0) / eighth_mm,
        };
        assert!(overview_view(scale, narrow, crotchet));
        assert!(!overview_view(scale, wide, crotchet));
        assert!(readable_px_per_mm(scale, crotchet) > wide.px_per_mm);
    }
}
