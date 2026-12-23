//! Millimetre and time geometry for the book canvas.
//!
//! Screen mapping lives here so a hole rectangle can be checked without opening
//! a window. Pitch colors are the same twelve layers as the shipped color
//! script (`Ajouter des Couleurs sur les notes`): one layer per pitch class,
//! display only.

use aprint_kernel::{Book, Constraint, Hole, HoleId, Mm, Scale, TimeUs, TrackDef, TrackIndex};

/// Paper-space rectangle in millimetres. `y` grows downward, matching the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectMm {
    pub x_mm: f64,
    pub y_mm: f64,
    pub w_mm: f64,
    pub h_mm: f64,
}

/// Pan and zoom. `origin_*` is the millimetre at the top-left of the book area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewTransform {
    pub origin_x_mm: f64,
    pub origin_y_mm: f64,
    pub px_per_mm: f64,
}

impl ViewTransform {
    pub fn mm_to_screen(self, x_mm: f64, y_mm: f64) -> (f64, f64) {
        let px = px_per_mm(self.px_per_mm);
        (
            (x_mm - self.origin_x_mm) * px,
            (y_mm - self.origin_y_mm) * px,
        )
    }

    pub fn screen_to_mm(self, x_px: f64, y_px: f64) -> (f64, f64) {
        let px = px_per_mm(self.px_per_mm);
        (self.origin_x_mm + x_px / px, self.origin_y_mm + y_px / px)
    }
}

/// True when the two intervals touch or cross. Endpoints count, and either
/// argument may be reversed.
pub fn spans_overlap(a0: f64, a1: f64, b0: f64, b1: f64) -> bool {
    let (a0, a1) = (a0.min(a1), a0.max(a1));
    let (b0, b1) = (b0.min(b1), b0.max(b1));
    a0 <= b1 && b0 <= a1
}

/// A one-pixel stroke is larger than the hole once either side is under two pixels.
pub fn hole_stroke_visible(w_px: f64, h_px: f64) -> bool {
    w_px >= 2.0 && h_px >= 2.0
}

/// True when track `index` can meet the visible millimetre span.
///
/// The span is half the track pitch, or half the perforation when that is
/// wider, so a hole on the track is still drawn when the view only clips the gap.
pub fn track_overlaps_view(scale: &Scale, index: usize, y0_mm: f64, y1_mm: f64) -> bool {
    let Ok(index) = u16::try_from(index) else {
        return false;
    };
    if index as usize >= scale.tracks().len() {
        return false;
    }
    let axis = scale.track_axis(TrackIndex(index)).0;
    let half = (scale.intertrack().0 / 2.0).max(scale.track_width().0 / 2.0);
    spans_overlap(axis - half, axis + half, y0_mm, y1_mm)
}

fn px_per_mm(value: f64) -> f64 {
    if value.is_finite() && value > 1e-6 {
        value
    } else {
        1.0
    }
}

/// Arrow sits this far from the start of the strip, in millimetres.
const REFERENCE_X_MM: f64 = 10.0;
/// Half-width of the arrow head, in millimetres.
const REFERENCE_HEAD_MM: f64 = 3.0;
/// Room kept for the word beside the arrow, so a pan just past the start still draws it.
const REFERENCE_LABEL_MM: f64 = 28.0;

/// The reference edge at the start of the strip.
///
/// `preferred_viewed_inverted` puts the reference on the bottom edge. Otherwise
/// the reference is the top edge, the same placement as the scale component.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReferenceMark {
    pub at_bottom: bool,
    /// Distance from the start of the book to the arrow, in millimetres.
    pub x_mm: f64,
    /// The reference edge.
    pub edge_y_mm: f64,
    /// The inner end of the arrow, on the paper.
    pub inner_y_mm: f64,
    pub head_mm: f64,
}

impl ReferenceMark {
    /// True when the arrow or its label can meet the visible millimetre span.
    pub fn overlaps(self, x0: f64, x1: f64, y0: f64, y1: f64) -> bool {
        let x_end = self.x_mm + self.head_mm + REFERENCE_LABEL_MM;
        let y_lo = self.edge_y_mm.min(self.inner_y_mm);
        let y_hi = self.edge_y_mm.max(self.inner_y_mm);
        spans_overlap(0.0, x_end, x0, x1) && spans_overlap(y_lo, y_hi, y0, y1)
    }
}

/// Reference arrow for this scale. The tip lies on the reference edge.
pub fn reference_mark(scale: &Scale) -> ReferenceMark {
    let width = scale.width().0.max(0.0);
    let at_bottom = scale.preferred_viewed_inverted();
    let shaft = (width * 0.08).clamp(4.0, 12.0).min(width * 0.5);
    let edge_y_mm = if at_bottom { width } else { 0.0 };
    let inner_y_mm = if at_bottom { width - shaft } else { shaft };
    ReferenceMark {
        at_bottom,
        x_mm: REFERENCE_X_MM,
        edge_y_mm,
        inner_y_mm,
        head_mm: REFERENCE_HEAD_MM,
    }
}

/// Hole rectangle: `x` from [`Scale::time_to_mm`], `y` centered on [`Scale::track_axis`].
pub fn hole_rect_mm(scale: &Scale, hole: &Hole) -> RectMm {
    let x_mm = scale.time_to_mm(hole.start).0;
    let w_mm = scale.time_to_mm(hole.length).0;
    let axis = scale.track_axis(hole.track).0;
    let h_mm = scale.track_width().0;
    RectMm {
        x_mm,
        y_mm: axis - h_mm / 2.0,
        w_mm,
        h_mm,
    }
}

pub fn point_in_rect(x_mm: f64, y_mm: f64, rect: &RectMm) -> bool {
    let x1 = rect.x_mm.min(rect.x_mm + rect.w_mm);
    let x2 = rect.x_mm.max(rect.x_mm + rect.w_mm);
    let y1 = rect.y_mm.min(rect.y_mm + rect.h_mm);
    let y2 = rect.y_mm.max(rect.y_mm + rect.h_mm);
    x_mm >= x1 && x_mm <= x2 && y_mm >= y1 && y_mm <= y2
}

/// Holes that contain `at`, including a hole that ends on that microsecond.
///
/// Uses the same zero-length intersection as playback's `notes_at`. The caller
/// paints these holes; it does not copy the book.
pub fn holes_at_time(book: &aprint_kernel::Book, at: TimeUs) -> Vec<aprint_kernel::HoleId> {
    let mut ids = Vec::new();
    for index in 0..book.scale().tracks().len() {
        let Ok(index) = u16::try_from(index) else {
            continue;
        };
        for id in book.holes_intersecting(TrackIndex(index), at, TimeUs(0)) {
            if book.hole(id).is_some_and(|hole| hole.length.0 > 0) {
                ids.push(id);
            }
        }
    }
    ids
}

/// Holes whose time overlaps the millimetre span, on every track.
///
/// A reversed drag is the same span. Endpoint contact counts, matching
/// [`Book::holes_intersecting`].
pub fn holes_in_time_span(book: &Book, x0_mm: f64, x1_mm: f64) -> Vec<HoleId> {
    let scale = book.scale();
    let left = x0_mm.min(x1_mm);
    let right = x0_mm.max(x1_mm);
    let t0 = scale.mm_to_time(Mm(left));
    let t1 = scale.mm_to_time(Mm(right));
    let start = TimeUs(t0.0.min(t1.0));
    let end = TimeUs(t0.0.max(t1.0));
    let length = TimeUs(end.0.saturating_sub(start.0));
    let mut ids = Vec::new();
    for index in 0..scale.tracks().len() {
        let Ok(index) = u16::try_from(index) else {
            continue;
        };
        ids.extend(book.holes_intersecting(TrackIndex(index), start, length));
    }
    ids
}

/// Every hole on the tracks whose band meets the millimetre span.
///
/// Time is ignored: a drag across two tracks selects those tracks for the
/// whole book. A reversed drag is the same span.
pub fn holes_on_track_span(book: &Book, y0_mm: f64, y1_mm: f64) -> Vec<HoleId> {
    let scale = book.scale();
    let mut ids = Vec::new();
    for index in 0..scale.tracks().len() {
        if !track_overlaps_view(scale, index, y0_mm, y1_mm) {
            continue;
        }
        let Ok(index) = u16::try_from(index) else {
            continue;
        };
        ids.extend(
            book.holes_on_track(TrackIndex(index))
                .into_iter()
                .map(|(id, _)| id),
        );
    }
    ids
}

/// Later holes win, matching paint order.
pub fn hit_hole(
    scale: &Scale,
    holes: &[(aprint_kernel::HoleId, Hole)],
    x_mm: f64,
    y_mm: f64,
) -> Option<aprint_kernel::HoleId> {
    holes
        .iter()
        .rev()
        .find_map(|(id, hole)| point_in_rect(x_mm, y_mm, &hole_rect_mm(scale, hole)).then_some(*id))
}

/// Millimetres of paper margin kept on each side when the height is fitted.
pub const FIT_MARGIN_MM: f64 = 2.0;

/// Pixels per millimetre so the paper height, plus `margin_mm` on each side, fills the window.
///
/// The book length is ignored. A long strip stays at a readable height and scrolls in time.
pub fn fit_height_px_per_mm(canvas_h_px: f64, width_mm: f64, margin_mm: f64) -> f64 {
    let margin_mm = if margin_mm.is_finite() && margin_mm > 0.0 {
        margin_mm
    } else {
        0.0
    };
    let width_mm = if width_mm.is_finite() && width_mm > 1e-6 {
        width_mm
    } else {
        1.0
    };
    let canvas_h_px = if canvas_h_px.is_finite() && canvas_h_px > 1.0 {
        canvas_h_px
    } else {
        1.0
    };
    (canvas_h_px / (width_mm + 2.0 * margin_mm)).clamp(0.05, 500.0)
}

/// Width and zoom of the view that shows the least time.
///
/// The carton and the staff share one origin. During play that origin follows
/// the tighter span, so the red bar stays on both.
pub fn tighter_follow_view(
    carton_w_px: f64,
    carton_px_per_mm: f64,
    score: Option<(f64, f64)>,
) -> (f64, f64) {
    let carton_span = carton_w_px.max(0.0) / px_per_mm(carton_px_per_mm);
    if let Some((score_w_px, score_px_per_mm)) = score {
        let score_span = score_w_px.max(0.0) / px_per_mm(score_px_per_mm);
        if score_span < carton_span {
            return (score_w_px, score_px_per_mm);
        }
    }
    (carton_w_px, carton_px_per_mm)
}

/// Horizontal origin that keeps `x_mm` on screen while a long book is playing.
///
/// The playing millimetre sits in the center once it has passed the first half of the window.
/// The view stops at the start and at the end. A book that already fits the width stays at the start.
pub fn follow_origin_x_mm(x_mm: f64, length_mm: f64, book_w_px: f64, px_per_mm_value: f64) -> f64 {
    let px = px_per_mm(px_per_mm_value);
    let view_mm = (book_w_px.max(0.0) / px).max(0.0);
    let length_mm = if length_mm.is_finite() && length_mm > 0.0 {
        length_mm
    } else {
        0.0
    };
    let x_mm = if x_mm.is_finite() { x_mm } else { 0.0 };
    if length_mm + FIT_MARGIN_MM <= view_mm {
        return -FIT_MARGIN_MM;
    }
    let origin = x_mm - view_mm * 0.5;
    let max_origin = (length_mm - view_mm).max(-FIT_MARGIN_MM);
    origin.clamp(-FIT_MARGIN_MM, max_origin)
}

/// Zoom by `factor` while keeping the millimetre under `(cursor_x_px, cursor_y_px)`.
pub fn zoom_about(view: &mut ViewTransform, cursor_x_px: f64, cursor_y_px: f64, factor: f64) {
    if !factor.is_finite() || factor <= 0.0 {
        return;
    }
    let (x_mm, y_mm) = view.screen_to_mm(cursor_x_px, cursor_y_px);
    let next = clamp_px_per_mm(view.px_per_mm * factor);
    view.px_per_mm = next;
    view.origin_x_mm = x_mm - cursor_x_px / next;
    view.origin_y_mm = y_mm - cursor_y_px / next;
}

/// A drag shorter than this on either side is a click, not a box.
///
/// egui treats movement past 6 px as a drag. This stays above that, so a
/// slightly moved click zooms by [`ZOOM_CLICK_FACTOR`] instead of a huge box.
pub const ZOOM_BOX_MIN_PX: f64 = 8.0;

/// Click zoom. Shift uses the reciprocal.
pub const ZOOM_CLICK_FACTOR: f64 = 2.0;

const ZOOM_MIN_PX_PER_MM: f64 = 0.05;
const ZOOM_MAX_PX_PER_MM: f64 = 500.0;

fn clamp_px_per_mm(value: f64) -> f64 {
    value.clamp(ZOOM_MIN_PX_PER_MM, ZOOM_MAX_PX_PER_MM)
}

/// Zoom so the dragged rectangle fills the view, or zoom out when `zoom_out` is set.
///
/// Zoom in keeps the whole rectangle visible, and one side meets the view.
/// Zoom out fits the current view inside the rectangle. The rectangle's center
/// becomes the view center. A short drag zooms by [`ZOOM_CLICK_FACTOR`] about
/// `(x0_mm, y0_mm)`.
pub fn zoom_box(
    view: &mut ViewTransform,
    corners_mm: (f64, f64, f64, f64),
    view_px: (f64, f64),
    zoom_out: bool,
) {
    let (x0_mm, y0_mm, x1_mm, y1_mm) = corners_mm;
    let (view_w_px, view_h_px) = view_px;
    if ![x0_mm, y0_mm, x1_mm, y1_mm, view_w_px, view_h_px]
        .iter()
        .all(|value| value.is_finite())
    {
        return;
    }
    let view_w_px = positive_px(view_w_px);
    let view_h_px = positive_px(view_h_px);
    let px = px_per_mm(view.px_per_mm);
    let w_px = (x1_mm - x0_mm).abs() * px;
    let h_px = (y1_mm - y0_mm).abs() * px;
    if w_px < ZOOM_BOX_MIN_PX || h_px < ZOOM_BOX_MIN_PX {
        let factor = if zoom_out {
            1.0 / ZOOM_CLICK_FACTOR
        } else {
            ZOOM_CLICK_FACTOR
        };
        let (cursor_x, cursor_y) = view.mm_to_screen(x0_mm, y0_mm);
        zoom_about(view, cursor_x, cursor_y, factor);
        return;
    }
    let factor = if zoom_out {
        (w_px / view_w_px).min(h_px / view_h_px)
    } else {
        (view_w_px / w_px).min(view_h_px / h_px)
    };
    if !factor.is_finite() || factor <= 0.0 {
        return;
    }
    let next = clamp_px_per_mm(px * factor);
    let cx_mm = (x0_mm + x1_mm) * 0.5;
    let cy_mm = (y0_mm + y1_mm) * 0.5;
    view.px_per_mm = next;
    view.origin_x_mm = cx_mm - (view_w_px * 0.5) / next;
    view.origin_y_mm = cy_mm - (view_h_px * 0.5) / next;
}

fn positive_px(value: f64) -> f64 {
    if value.is_finite() && value > 1.0 {
        value
    } else {
        1.0
    }
}

/// `m:ss` from a microsecond instant. The sign is kept for a negative time.
pub fn format_minutes_seconds(us: i64) -> String {
    let sign = if us < 0 { "-" } else { "" };
    let us = us.unsigned_abs();
    let total_s = us / 1_000_000;
    let minutes = total_s / 60;
    let seconds = total_s % 60;
    format!("{sign}{minutes}:{seconds:02}")
}

/// Ruler tick spacing, aiming for about 90 pixels between labels.
pub fn ruler_step_us(px_per_mm_value: f64, speed_mm_s: f64) -> i64 {
    let px_per_s = (speed_mm_s.abs() * px_per_mm(px_per_mm_value)).max(1e-6);
    let raw_s = 90.0 / px_per_s;
    const STEPS: [f64; 14] = [
        0.001, 0.01, 0.1, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0,
    ];
    let chosen = STEPS
        .into_iter()
        .find(|step| *step >= raw_s)
        .unwrap_or(600.0);
    (chosen * 1_000_000.0) as i64
}

/// Microseconds to add so the earliest hole starts at `playhead`.
pub fn paste_delta_us(holes: &[Hole], playhead: TimeUs) -> i64 {
    let earliest = holes.iter().map(|hole| hole.start.0).min().unwrap_or(0);
    playhead.0.saturating_sub(earliest)
}

pub fn shifted_paste(hole: &Hole, delta_us: i64) -> Hole {
    Hole {
        track: hole.track,
        start: TimeUs(hole.start.0.saturating_add(delta_us)),
        length: hole.length,
    }
}

const PITCH_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Pitch class of a MIDI note. MIDI 60 is C (the label `C5` in [`aprint_kernel::midi_label`]).
pub fn pitch_class_name(midi: u8) -> &'static str {
    PITCH_NAMES[(midi % 12) as usize]
}

/// RGB of the shipped color script for this pitch class.
pub fn pitch_rgb(midi: u8) -> (u8, u8, u8) {
    match midi % 12 {
        0 => (0, 0, 255),
        1 => (255, 175, 175),
        2 => (255, 0, 0),
        3 => (255, 255, 255),
        4 => (255, 255, 0),
        5 => (0, 0, 0),
        6 => (255, 200, 0),
        7 => (255, 0, 255),
        8 => (0, 255, 255),
        9 => (0, 255, 0),
        10 => (128, 128, 128),
        _ => (192, 192, 192),
    }
}

/// The create-tool rectangle, locked to one track.
///
/// `y` and `h` are the perforation. A track that stores a length uses that
/// length. Otherwise the width is the drag, raised to the minimum hole length
/// when `constrain_length` is set. A cut passes `constrain_length` as false.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackSpan {
    pub track: TrackIndex,
    pub x_mm: f64,
    pub y_mm: f64,
    pub w_mm: f64,
    pub h_mm: f64,
    /// Width is the length stored on the track, not the drag.
    pub defined_length: bool,
    /// Width was raised to the scale's minimum hole length.
    pub held_at_minimum: bool,
}

/// Rectangle for a create or cut drag that started at `(x0, y0)` and is now at `x1`.
///
/// The row is the track under the press. Vertical movement does not change it.
pub fn track_span(
    scale: &Scale,
    x0: f64,
    y0: f64,
    x1: f64,
    constrain_length: bool,
) -> Option<TrackSpan> {
    let track = track_at(scale, y0)?;
    let def = scale.tracks().get(track.0 as usize)?;
    let axis = scale.track_axis(track).0;
    let h_mm = scale.track_width().0;
    let y_mm = axis - h_mm / 2.0;
    let drag = (x1 - x0).abs();
    let defined = if constrain_length {
        defined_length_mm(def)
    } else {
        None
    };
    let (w_mm, defined_length, held_at_minimum) = if let Some(length) = defined {
        (length, true, false)
    } else if constrain_length {
        match minimum_hole_mm(scale) {
            Some(minimum) if minimum > drag => (minimum, false, true),
            _ => (drag, false, false),
        }
    } else {
        (drag, false, false)
    };
    let x_mm = if x1 < x0 { x0 - w_mm } else { x0 };
    Some(TrackSpan {
        track,
        x_mm,
        y_mm,
        w_mm,
        h_mm,
        defined_length,
        held_at_minimum,
    })
}

/// The punch die, centered on the pointer and locked to one track's perforation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PunchGhost {
    pub track: TrackIndex,
    pub x_mm: f64,
    pub y_mm: f64,
    pub w_mm: f64,
    pub h_mm: f64,
}

/// Contour of a punch of `width_mm` centered at `(x_mm, y_mm)`.
///
/// Height is the track width. The row is the track under the pointer.
pub fn punch_ghost(scale: &Scale, x_mm: f64, y_mm: f64, width_mm: f64) -> Option<PunchGhost> {
    if !x_mm.is_finite() || !y_mm.is_finite() || !width_mm.is_finite() || width_mm <= 0.0 {
        return None;
    }
    let track = track_at(scale, y_mm)?;
    let axis = scale.track_axis(track).0;
    let h_mm = scale.track_width().0;
    Some(PunchGhost {
        track,
        x_mm: x_mm - width_mm / 2.0,
        y_mm: axis - h_mm / 2.0,
        w_mm: width_mm,
        h_mm,
    })
}

/// Punch width after `steps` of one millimetre. Stays between 1 mm and 200 mm.
pub fn nudge_punch_mm(width_mm: f64, steps: i32) -> f64 {
    let base = if width_mm.is_finite() { width_mm } else { 5.0 };
    (base + f64::from(steps)).clamp(1.0, 200.0)
}

/// Nearest track to `y_mm`. The gap between two tracks belongs to the closer one.
pub fn track_at(scale: &Scale, y_mm: f64) -> Option<TrackIndex> {
    let step = scale.intertrack().0;
    if step <= 0.0 {
        return None;
    }
    let index = ((y_mm - scale.first_track_axis().0) / step).round();
    if index < 0.0 {
        return None;
    }
    let index = index as usize;
    if index >= scale.tracks().len() {
        return None;
    }
    u16::try_from(index).ok().map(TrackIndex)
}

fn defined_length_mm(track: &TrackDef) -> Option<f64> {
    let length = match track {
        TrackDef::Percussion { length, .. }
        | TrackDef::RegisterStart { length, .. }
        | TrackDef::RegisterReset { length, .. } => length,
        TrackDef::Note { .. } | TrackDef::Silent => return None,
    };
    length
        .map(|mm| mm.0)
        .filter(|mm| mm.is_finite() && *mm > 0.0)
}

fn minimum_hole_mm(scale: &Scale) -> Option<f64> {
    scale
        .constraints()
        .iter()
        .find_map(|constraint| match constraint {
            Constraint::MinimumHoleLength(mm) if mm.0.is_finite() && mm.0 > 0.0 => Some(mm.0),
            _ => None,
        })
}

/// Screen rectangle of a hole under `view`, in pixels relative to the book area.
pub fn hole_screen_rect(scale: &Scale, hole: &Hole, view: ViewTransform) -> (f64, f64, f64, f64) {
    let rect = hole_rect_mm(scale, hole);
    let (x, y) = view.mm_to_screen(rect.x_mm, rect.y_mm);
    let (x2, y2) = view.mm_to_screen(rect.x_mm + rect.w_mm, rect.y_mm + rect.h_mm);
    (x, y, x2 - x, y2 - y)
}

pub fn fresh_hole_ids(
    existing: impl IntoIterator<Item = aprint_kernel::HoleId>,
    count: usize,
) -> Vec<aprint_kernel::HoleId> {
    let mut next = existing
        .into_iter()
        .map(|id| id.0)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut ids = Vec::with_capacity(count);
    for _ in 0..count {
        ids.push(aprint_kernel::HoleId(next));
        next = next.saturating_add(1);
    }
    ids
}

/// True when applying `edit` would change no hole. Empty merge results look like this.
pub fn edit_changes_holes(edit: &aprint_kernel::Edit) -> bool {
    match edit {
        aprint_kernel::Edit::AddHoles { holes } | aprint_kernel::Edit::RemoveHoles { holes } => {
            !holes.is_empty()
        }
        aprint_kernel::Edit::ReplaceHoles { holes } => !holes.is_empty(),
        aprint_kernel::Edit::Batch { edits } => edits.iter().any(edit_changes_holes),
    }
}

#[cfg(test)]
mod tests {
    use aprint_kernel::{
        Book, Constraint, Hole, HoleId, Mm, ScaleBuilder, TimeUs, TrackDef, TrackIndex,
    };

    use super::*;

    fn sample_scale() -> Scale {
        ScaleBuilder::new("view-test")
            .width(Mm(40.0))
            .first_track_axis(Mm(10.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(4.0))
            .speed_mm_s(10.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: None,
                },
                TrackDef::Note {
                    midi: 64,
                    pipe_stop_group: Some("melody".into()),
                },
            ])
            .build()
            .expect("scale")
    }

    #[test]
    fn a_time_span_selects_overlapping_holes_on_every_track() {
        let mut book = Book::new(sample_scale(), "time");
        let first = book
            .add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(1_000_000)))
            .expect("hole");
        let second = book
            .add_hole(Hole::new(
                TrackIndex(1),
                TimeUs(2_000_000),
                TimeUs(1_000_000),
            ))
            .expect("hole");
        let later = book
            .add_hole(Hole::new(
                TrackIndex(0),
                TimeUs(5_000_000),
                TimeUs(1_000_000),
            ))
            .expect("hole");
        // 10 mm/s: 5 mm is 0.5 s, 25 mm is 2.5 s.
        let picked = holes_in_time_span(&book, 5.0, 25.0);
        assert_eq!(picked, vec![first, second]);
        assert!(!picked.contains(&later));
        assert_eq!(holes_in_time_span(&book, 25.0, 5.0), vec![first, second]);
    }

    #[test]
    fn a_track_span_selects_every_hole_on_those_tracks() {
        let mut book = Book::new(sample_scale(), "tracks");
        let on_first = book
            .add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(1_000_000)))
            .expect("hole");
        let on_second = book
            .add_hole(Hole::new(
                TrackIndex(1),
                TimeUs(2_000_000),
                TimeUs(1_000_000),
            ))
            .expect("hole");
        let also_second = book
            .add_hole(Hole::new(
                TrackIndex(1),
                TimeUs(5_000_000),
                TimeUs(1_000_000),
            ))
            .expect("hole");
        let axis = book.scale().track_axis(TrackIndex(1)).0;
        let picked = holes_on_track_span(&book, axis - 0.5, axis + 0.5);
        assert_eq!(picked, vec![on_second, also_second]);
        assert!(!picked.contains(&on_first));
        let both = holes_on_track_span(&book, 9.0, 15.0);
        assert_eq!(both, vec![on_first, on_second, also_second]);
    }

    #[test]
    fn holes_at_time_are_the_ones_open_then() {
        let mut book = Book::new(sample_scale(), "at");
        let first = book
            .add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(1_000)))
            .expect("hole");
        let second = book
            .add_hole(Hole::new(TrackIndex(1), TimeUs(1_000), TimeUs(500)))
            .expect("hole");
        assert_eq!(holes_at_time(&book, TimeUs(0)), vec![first]);
        assert_eq!(holes_at_time(&book, TimeUs(1_000)), vec![first, second]);
        assert_eq!(holes_at_time(&book, TimeUs(1_200)), vec![second]);
        assert_eq!(holes_at_time(&book, TimeUs(1_500)), vec![second]);
        assert!(holes_at_time(&book, TimeUs(1_501)).is_empty());
    }

    #[test]
    fn reference_edge_follows_the_inverted_view_flag() {
        let upright = sample_scale();
        let top = reference_mark(&upright);
        assert!(!top.at_bottom);
        assert_eq!(top.edge_y_mm, 0.0);
        assert!(top.inner_y_mm > top.edge_y_mm);
        assert_eq!(top.x_mm, 10.0);
        assert!(top.overlaps(-1.0, 20.0, -1.0, 8.0));
        assert!(!top.overlaps(80.0, 120.0, -1.0, 40.0));

        let inverted = ScaleBuilder::new("view-test")
            .width(Mm(40.0))
            .first_track_axis(Mm(10.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(4.0))
            .speed_mm_s(10.0)
            .preferred_viewed_inverted(true)
            .tracks(vec![TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            }])
            .build()
            .expect("scale");
        let bottom = reference_mark(&inverted);
        assert!(bottom.at_bottom);
        assert_eq!(bottom.edge_y_mm, 40.0);
        assert!(bottom.inner_y_mm < bottom.edge_y_mm);
        assert!(bottom.overlaps(0.0, 12.0, 30.0, 40.0));
        assert!(!bottom.overlaps(0.0, 12.0, 0.0, 10.0));
    }

    #[test]
    fn hole_rectangle_follows_time_and_track_axis() {
        let scale = sample_scale();
        let hole = Hole {
            track: TrackIndex(1),
            start: TimeUs(2_000_000),
            length: TimeUs(1_000_000),
        };
        let rect = hole_rect_mm(&scale, &hole);
        assert!((rect.x_mm - scale.time_to_mm(hole.start).0).abs() < 1e-9);
        assert!((rect.w_mm - scale.time_to_mm(hole.length).0).abs() < 1e-9);
        assert!((rect.x_mm - 20.0).abs() < 1e-9);
        assert!((rect.w_mm - 10.0).abs() < 1e-9);
        let axis = scale.track_axis(hole.track).0;
        assert!((rect.y_mm - (axis - scale.track_width().0 / 2.0)).abs() < 1e-9);
        assert!((rect.y_mm - 13.0).abs() < 1e-9);
        assert!((rect.h_mm - 2.0).abs() < 1e-9);

        let view = ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: 3.0,
        };
        let (x, y, w, h) = hole_screen_rect(&scale, &hole, view);
        assert!((x - 60.0).abs() < 1e-6);
        assert!((y - 39.0).abs() < 1e-6);
        assert!((w - 30.0).abs() < 1e-6);
        assert!((h - 6.0).abs() < 1e-6);
        assert!(point_in_rect(20.0, 13.5, &rect));
        assert!(!point_in_rect(19.0, 13.5, &rect));
    }

    #[test]
    fn zoom_keeps_the_millimetre_under_the_cursor() {
        let mut view = ViewTransform {
            origin_x_mm: 10.0,
            origin_y_mm: 4.0,
            px_per_mm: 2.0,
        };
        let before = view.screen_to_mm(30.0, 12.0);
        zoom_about(&mut view, 30.0, 12.0, 1.5);
        let after = view.screen_to_mm(30.0, 12.0);
        assert!((before.0 - after.0).abs() < 1e-9);
        assert!((before.1 - after.1).abs() < 1e-9);
    }

    #[test]
    fn zoom_box_fills_the_view_and_shift_fits_the_old_view_in_the_box() {
        let mut view = ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: 2.0,
        };
        zoom_box(&mut view, (10.0, 10.0, 30.0, 20.0), (200.0, 100.0), false);
        assert!((view.px_per_mm - 10.0).abs() < 1e-9);
        let (x, y) = view.mm_to_screen(20.0, 15.0);
        assert!((x - 100.0).abs() < 1e-6);
        assert!((y - 50.0).abs() < 1e-6);
        let (left, top) = view.mm_to_screen(10.0, 10.0);
        assert!(left.abs() < 1e-6 && top.abs() < 1e-6);

        let mut out = ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: 2.0,
        };
        zoom_box(&mut out, (10.0, 10.0, 30.0, 20.0), (200.0, 100.0), true);
        assert!((out.px_per_mm - 0.4).abs() < 1e-9);
        assert!((100.0 * out.px_per_mm - 40.0).abs() < 1e-6);
        assert!((50.0 * out.px_per_mm - 20.0).abs() < 1e-6);
        let (x, y) = out.mm_to_screen(20.0, 15.0);
        assert!((x - 100.0).abs() < 1e-6);
        assert!((y - 50.0).abs() < 1e-6);
    }

    #[test]
    fn a_short_zoom_drag_stays_on_the_press_and_shift_reverses_it() {
        let mut view = ViewTransform {
            origin_x_mm: 10.0,
            origin_y_mm: 4.0,
            px_per_mm: 2.0,
        };
        let (x_mm, y_mm) = view.screen_to_mm(30.0, 12.0);
        zoom_box(&mut view, (x_mm, y_mm, x_mm, y_mm), (200.0, 100.0), false);
        assert!((view.px_per_mm - 4.0).abs() < 1e-9);
        let after = view.screen_to_mm(30.0, 12.0);
        assert!((x_mm - after.0).abs() < 1e-6);
        assert!((y_mm - after.1).abs() < 1e-6);

        let mut view = ViewTransform {
            origin_x_mm: 10.0,
            origin_y_mm: 4.0,
            px_per_mm: 2.0,
        };
        let (x_mm, y_mm) = view.screen_to_mm(30.0, 12.0);
        zoom_box(&mut view, (x_mm, y_mm, x_mm, y_mm), (200.0, 100.0), true);
        assert!((view.px_per_mm - 1.0).abs() < 1e-9);
        let after = view.screen_to_mm(30.0, 12.0);
        assert!((x_mm - after.0).abs() < 1e-6);
        assert!((y_mm - after.1).abs() < 1e-6);
    }

    #[test]
    fn zoom_box_clamps_and_ignores_a_non_finite_drag() {
        let mut view = ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: 64.0,
        };
        zoom_box(&mut view, (0.0, 0.0, 0.125, 0.125), (200.0, 100.0), false);
        assert!((view.px_per_mm - 500.0).abs() < 1e-9);
        let center = view.mm_to_screen(0.0625, 0.0625);
        assert!((center.0 - 100.0).abs() < 1e-6);
        assert!((center.1 - 50.0).abs() < 1e-6);

        let mut out = ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: 0.125,
        };
        zoom_box(&mut out, (0.0, 0.0, 64.0, 64.0), (200.0, 100.0), true);
        assert!((out.px_per_mm - 0.05).abs() < 1e-9);

        let before = view;
        zoom_box(&mut view, (f64::NAN, 0.0, 1.0, 1.0), (200.0, 100.0), false);
        assert!((view.px_per_mm - before.px_per_mm).abs() < 1e-12);
        assert!((view.origin_x_mm - before.origin_x_mm).abs() < 1e-12);
    }

    #[test]
    fn fit_uses_the_paper_height_and_ignores_a_long_strip() {
        let px = fit_height_px_per_mm(140.0, 10.0, FIT_MARGIN_MM);
        assert!((px - 10.0).abs() < 1e-9);
        let readable = fit_height_px_per_mm(640.0, 200.0, FIT_MARGIN_MM);
        assert!(readable > 3.0);
        assert!(readable > 960.0 / 7_000.0);
    }

    #[test]
    fn follow_keeps_the_playing_time_on_a_long_book() {
        let px = 10.0;
        let width_px = 200.0;
        let length_mm = 1_000.0;
        let at_start = follow_origin_x_mm(0.0, length_mm, width_px, px);
        assert!((at_start - -FIT_MARGIN_MM).abs() < 1e-9);
        let mid = follow_origin_x_mm(500.0, length_mm, width_px, px);
        assert!((mid - 490.0).abs() < 1e-9);
        let at_end = follow_origin_x_mm(length_mm, length_mm, width_px, px);
        assert!((at_end - 980.0).abs() < 1e-9);
        let short = follow_origin_x_mm(5.0, 10.0, width_px, px);
        assert!((short - -FIT_MARGIN_MM).abs() < 1e-9);
    }

    #[test]
    fn follow_uses_the_view_that_shows_the_least_time() {
        let carton = tighter_follow_view(800.0, 2.0, Some((800.0, 1.0)));
        assert_eq!(carton, (800.0, 2.0));
        let score = tighter_follow_view(800.0, 2.0, Some((700.0, 8.0)));
        assert_eq!(score, (700.0, 8.0));
        let alone = tighter_follow_view(800.0, 2.0, None);
        assert_eq!(alone, (800.0, 2.0));
    }

    #[test]
    fn minutes_and_seconds_follow_the_microsecond_clock() {
        assert_eq!(format_minutes_seconds(0), "0:00");
        assert_eq!(format_minutes_seconds(1_000_000), "0:01");
        assert_eq!(format_minutes_seconds(61_000_000), "1:01");
        assert_eq!(format_minutes_seconds(-2_000_000), "-0:02");
    }

    #[test]
    fn paste_places_the_earliest_hole_on_the_playhead() {
        let holes = [
            Hole::new(TrackIndex(0), TimeUs(5_000), TimeUs(100)),
            Hole::new(TrackIndex(1), TimeUs(1_000), TimeUs(100)),
        ];
        let delta = paste_delta_us(&holes, TimeUs(0));
        let moved: Vec<_> = holes
            .iter()
            .map(|hole| shifted_paste(hole, delta))
            .collect();
        let earliest = moved.iter().map(|hole| hole.start.0).min().unwrap();
        assert_eq!(earliest, 0);
        assert_eq!(moved[0].start, TimeUs(4_000));
        assert_eq!(moved[1].start, TimeUs(0));
    }

    #[test]
    fn midi_60_lands_on_the_c_layer() {
        assert_eq!(pitch_class_name(60), "C");
        assert_eq!(pitch_rgb(60), (0, 0, 255));
        assert_eq!(pitch_class_name(61), "C#");
        assert_eq!(aprint_kernel::midi_label(60), "C5");
    }

    #[test]
    fn hit_test_picks_the_later_hole_on_the_same_point() {
        let scale = sample_scale();
        let first = Hole::new(TrackIndex(0), TimeUs(0), TimeUs(2_000_000));
        let second = Hole::new(TrackIndex(0), TimeUs(500_000), TimeUs(100_000));
        let holes = [(HoleId(1), first), (HoleId(2), second)];
        let x = scale.time_to_mm(TimeUs(600_000)).0;
        let y = scale.track_axis(TrackIndex(0)).0;
        assert_eq!(hit_hole(&scale, &holes, x, y), Some(HoleId(2)));
    }

    #[test]
    fn a_stroke_is_omitted_when_the_hole_is_under_two_pixels() {
        assert!(!hole_stroke_visible(1.9, 8.0));
        assert!(!hole_stroke_visible(8.0, 1.9));
        assert!(hole_stroke_visible(2.0, 2.0));
    }

    #[test]
    fn offscreen_tracks_are_not_candidates_for_paint() {
        let scale = sample_scale();
        assert!(track_overlaps_view(&scale, 0, 0.0, 9.0));
        assert!(track_overlaps_view(&scale, 0, 9.0, 0.0));
        assert!(!track_overlaps_view(&scale, 1, 0.0, 11.9));
        assert!(track_overlaps_view(&scale, 1, 12.0, 13.0));
        assert!(!track_overlaps_view(&scale, 0, 12.1, 30.0));
        assert!(!track_overlaps_view(&scale, 8, 0.0, 100.0));
    }

    #[test]
    fn create_rectangle_follows_the_track_and_its_length() {
        let scale = ScaleBuilder::new("create")
            .width(Mm(40.0))
            .first_track_axis(Mm(10.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(4.0))
            .speed_mm_s(10.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: Some("CHANT".into()),
                },
                TrackDef::Percussion {
                    midi: 35,
                    delay: Some(Mm(6.0)),
                    length: Some(Mm(6.0)),
                },
            ])
            .constraints(vec![Constraint::MinimumHoleLength(Mm(5.0))])
            .build()
            .expect("scale");

        let span = track_span(&scale, 10.0, 10.2, 30.0, true).expect("track");
        assert_eq!(span.track, TrackIndex(0));
        assert!((span.y_mm - 9.0).abs() < 1e-9);
        assert!((span.h_mm - 2.0).abs() < 1e-9);
        assert!((span.x_mm - 10.0).abs() < 1e-9);
        assert!((span.w_mm - 20.0).abs() < 1e-9);
        assert!(!span.defined_length);
        assert!(!span.held_at_minimum);

        let short = track_span(&scale, 10.0, 10.0, 12.0, true).expect("short");
        assert!((short.w_mm - 5.0).abs() < 1e-9);
        assert!(short.held_at_minimum);
        assert!(!short.defined_length);

        let left = track_span(&scale, 30.0, 10.0, 10.0, true).expect("left");
        assert!((left.x_mm - 10.0).abs() < 1e-9);
        assert!((left.w_mm - 20.0).abs() < 1e-9);

        let drum = track_span(&scale, 4.0, 14.0, 44.0, true).expect("drum");
        assert_eq!(drum.track, TrackIndex(1));
        assert!((drum.y_mm - 13.0).abs() < 1e-9);
        assert!((drum.h_mm - 2.0).abs() < 1e-9);
        assert!((drum.w_mm - 6.0).abs() < 1e-9);
        assert!(drum.defined_length);
        assert!(!drum.held_at_minimum);

        let cut = track_span(&scale, 4.0, 14.0, 20.0, false).expect("cut");
        assert!((cut.w_mm - 16.0).abs() < 1e-9);
        assert!(!cut.defined_length);
        assert!(!cut.held_at_minimum);

        assert!(track_span(&scale, 0.0, 0.0, 10.0, true).is_none());
    }

    #[test]
    fn punch_ghost_is_centered_on_the_track() {
        let scale = sample_scale();
        let ghost = punch_ghost(&scale, 20.0, 10.2, 5.0).expect("ghost");
        assert_eq!(ghost.track, TrackIndex(0));
        assert!((ghost.x_mm - 17.5).abs() < 1e-9);
        assert!((ghost.y_mm - 9.0).abs() < 1e-9);
        assert!((ghost.w_mm - 5.0).abs() < 1e-9);
        assert!((ghost.h_mm - 2.0).abs() < 1e-9);
        assert!(punch_ghost(&scale, 20.0, 0.0, 5.0).is_none());
        assert!(punch_ghost(&scale, 20.0, 10.0, 0.0).is_none());
        assert!((nudge_punch_mm(5.0, 1) - 6.0).abs() < 1e-9);
        assert!((nudge_punch_mm(5.0, -1) - 4.0).abs() < 1e-9);
        assert!((nudge_punch_mm(1.0, -3) - 1.0).abs() < 1e-9);
        assert!((nudge_punch_mm(200.0, 4) - 200.0).abs() < 1e-9);
    }

    #[test]
    fn fresh_ids_continue_after_the_highest_existing_id() {
        let ids = fresh_hole_ids([HoleId(1), HoleId(4)], 2);
        assert_eq!(ids, vec![HoleId(5), HoleId(6)]);
        assert_eq!(fresh_hole_ids([], 1), vec![HoleId(1)]);
    }
}
