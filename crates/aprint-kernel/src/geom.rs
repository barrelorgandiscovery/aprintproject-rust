//! Conversions shared by the canvas and later punch planning.
//!
//! Millimetres become microseconds with truncation toward zero, the same cast
//! as Java `(long)`. Microseconds become millimetres as `time * speed / 1_000_000`.

use crate::units::{Mm, TimeUs, TrackIndex};

/// `time_us as f64 * speed_mm_s / 1_000_000`.
pub fn time_to_mm(speed_mm_s: f64, time: TimeUs) -> Mm {
    Mm(time.0 as f64 * speed_mm_s / 1_000_000.0)
}

/// `(mm / speed_mm_s * 1_000_000)` truncated toward zero.
pub fn mm_to_time(speed_mm_s: f64, mm: Mm) -> TimeUs {
    TimeUs((mm.0 / speed_mm_s * 1_000_000.0) as i64)
}

/// Axis of a track: `first + index * intertrack`.
pub fn track_axis(first: Mm, intertrack: Mm, index: TrackIndex) -> Mm {
    Mm(first.0 + f64::from(index.0) * intertrack.0)
}

/// Java `Hole.isIntersect` on two time spans, ignoring track.
///
/// Overlap is `NOT (a.start > b.start + b.length OR a.start + a.length < b.start)`.
/// Touching at an endpoint counts. Lengths are added in `i128` so the sum does not wrap.
pub(crate) fn time_spans_intersect(
    a_start: i64,
    a_length: i64,
    b_start: i64,
    b_length: i64,
) -> bool {
    let a_start = i128::from(a_start);
    let a_end = a_start + i128::from(a_length);
    let b_start = i128::from(b_start);
    let b_end = b_start + i128::from(b_length);
    !(a_start > b_end || a_end < b_start)
}
