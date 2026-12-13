use std::collections::BTreeMap;

use crate::{Constraint, FormatError, Mm, PipeStopGroup, Scale, ScaleBuilder, TrackDef};

/// Fields collected by a reader before the kernel builder is called.
pub(crate) struct ScaleParts {
    pub name: String,
    pub width: f64,
    pub first_track_axis: f64,
    pub track_width: f64,
    pub intertrack: f64,
    pub speed_mm_s: f64,
    pub tracks: Vec<TrackDef>,
    pub pipe_stops: Vec<PipeStopGroup>,
    pub constraints: Vec<Constraint>,
    pub informations: String,
    pub contact: Option<String>,
    pub state: Option<String>,
    pub preferred_viewed_inverted: bool,
    pub book_moving_right_to_left: bool,
    pub properties: BTreeMap<String, String>,
    pub rendering: Option<String>,
}

pub(crate) fn build_scale(parts: ScaleParts) -> Result<Scale, FormatError> {
    ScaleBuilder::new(parts.name)
        .width(Mm(parts.width))
        .first_track_axis(Mm(parts.first_track_axis))
        .track_width(Mm(parts.track_width))
        .intertrack(Mm(parts.intertrack))
        .speed_mm_s(parts.speed_mm_s)
        .tracks(parts.tracks)
        .pipe_stops(parts.pipe_stops)
        .constraints(parts.constraints)
        .informations(parts.informations)
        .contact(parts.contact)
        .state(parts.state)
        .preferred_viewed_inverted(parts.preferred_viewed_inverted)
        .book_moving_right_to_left(parts.book_moving_right_to_left)
        .properties(parts.properties)
        .rendering(parts.rendering)
        .build()
        .map_err(|err| FormatError::message(err.to_string()))
}

/// Shortest round-trip decimal, the same contract as Java `Double.toString` for finite values.
pub(crate) fn fmt_f64(value: f64) -> String {
    format!("{value:?}")
}

pub(crate) fn non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
