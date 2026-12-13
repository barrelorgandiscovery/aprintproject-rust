//! Immutable scale: geometry, tracks, pipe stops, and constraints.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::geom;
use crate::midi::MidiCode;
use crate::units::{Mm, TimeUs, TrackIndex};

/// Why [`ScaleBuilder::build`] refused a scale.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ScaleError {
    #[error("scale name is empty")]
    EmptyName,
    #[error("{field} must be positive")]
    NonPositive { field: &'static str },
    #[error("scale has no tracks")]
    EmptyTracks,
}

/// One track on a scale.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackDef {
    Silent,
    Note {
        midi: MidiCode,
        pipe_stop_group: Option<String>,
    },
    Percussion {
        midi: MidiCode,
        delay: Option<Mm>,
        length: Option<Mm>,
    },
    RegisterStart {
        group: String,
        stop: String,
        length: Option<Mm>,
        delay: Option<Mm>,
    },
    RegisterReset {
        group: String,
        length: Option<Mm>,
        delay: Option<Mm>,
    },
}

/// A stop inside a pipe-stop group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PipeStop {
    pub name: String,
    pub register_controlled: bool,
}

/// Named group of pipe stops.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PipeStopGroup {
    pub name: String,
    pub stops: Vec<PipeStop>,
}

/// Manufacturing limit stored on the scale, in millimetres.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Constraint {
    MinimumHoleLength(Mm),
    MinimumInterHoleLength(Mm),
}

/// Scale geometry and track definitions. Construct one with [`ScaleBuilder`].
#[derive(Clone, Debug, PartialEq)]
pub struct Scale {
    name: String,
    width: Mm,
    first_track_axis: Mm,
    track_width: Mm,
    intertrack: Mm,
    speed_mm_s: f64,
    tracks: Vec<TrackDef>,
    pipe_stops: Vec<PipeStopGroup>,
    constraints: Vec<Constraint>,
    informations: String,
    contact: Option<String>,
    state: Option<String>,
    preferred_viewed_inverted: bool,
    book_moving_right_to_left: bool,
    properties: BTreeMap<String, String>,
    rendering: Option<String>,
}

impl Scale {
    /// Starts a builder. Prefer [`ScaleBuilder::new`] when the name is already owned.
    pub fn builder(name: impl Into<String>) -> ScaleBuilder {
        ScaleBuilder::new(name)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn width(&self) -> Mm {
        self.width
    }

    pub fn first_track_axis(&self) -> Mm {
        self.first_track_axis
    }

    pub fn track_width(&self) -> Mm {
        self.track_width
    }

    pub fn intertrack(&self) -> Mm {
        self.intertrack
    }

    pub fn speed_mm_s(&self) -> f64 {
        self.speed_mm_s
    }

    pub fn tracks(&self) -> &[TrackDef] {
        &self.tracks
    }

    pub fn pipe_stops(&self) -> &[PipeStopGroup] {
        &self.pipe_stops
    }

    pub fn constraints(&self) -> &[Constraint] {
        &self.constraints
    }

    pub fn informations(&self) -> &str {
        &self.informations
    }

    pub fn contact(&self) -> Option<&str> {
        self.contact.as_deref()
    }

    pub fn state(&self) -> Option<&str> {
        self.state.as_deref()
    }

    pub fn preferred_viewed_inverted(&self) -> bool {
        self.preferred_viewed_inverted
    }

    pub fn book_moving_right_to_left(&self) -> bool {
        self.book_moving_right_to_left
    }

    pub fn properties(&self) -> &BTreeMap<String, String> {
        &self.properties
    }

    pub fn rendering(&self) -> Option<&str> {
        self.rendering.as_deref()
    }

    /// `time as f64 * speed / 1_000_000`.
    pub fn time_to_mm(&self, time: TimeUs) -> Mm {
        geom::time_to_mm(self.speed_mm_s, time)
    }

    /// `(mm / speed * 1_000_000)` truncated toward zero.
    pub fn mm_to_time(&self, mm: Mm) -> TimeUs {
        geom::mm_to_time(self.speed_mm_s, mm)
    }

    /// `first_track_axis + index * intertrack`.
    pub fn track_axis(&self, index: TrackIndex) -> Mm {
        geom::track_axis(self.first_track_axis, self.intertrack, index)
    }

    /// Copies every field so a caller can change one value and [`ScaleBuilder::build`] again.
    pub fn to_builder(&self) -> ScaleBuilder {
        ScaleBuilder {
            name: self.name.clone(),
            width: self.width,
            first_track_axis: self.first_track_axis,
            track_width: self.track_width,
            intertrack: self.intertrack,
            speed_mm_s: self.speed_mm_s,
            tracks: self.tracks.clone(),
            pipe_stops: self.pipe_stops.clone(),
            constraints: self.constraints.clone(),
            informations: self.informations.clone(),
            contact: self.contact.clone(),
            state: self.state.clone(),
            preferred_viewed_inverted: self.preferred_viewed_inverted,
            book_moving_right_to_left: self.book_moving_right_to_left,
            properties: self.properties.clone(),
            rendering: self.rendering.clone(),
        }
    }
}

/// Speed and millimetre fields are finite after [`ScaleBuilder::build`], so equality is total.
impl Eq for Scale {}

impl Default for Scale {
    /// One note track (MIDI 60) and positive geometry, so track 0 accepts a hole.
    fn default() -> Self {
        ScaleBuilder::new("default")
            .width(Mm(100.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(10.0)
            .tracks(vec![TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            }])
            .build()
            .expect("default scale is valid")
    }
}

/// Builds a [`Scale`]. Dimensions default to zero and fail [`ScaleBuilder::build`] until set.
#[derive(Debug)]
pub struct ScaleBuilder {
    name: String,
    width: Mm,
    first_track_axis: Mm,
    track_width: Mm,
    intertrack: Mm,
    speed_mm_s: f64,
    tracks: Vec<TrackDef>,
    pipe_stops: Vec<PipeStopGroup>,
    constraints: Vec<Constraint>,
    informations: String,
    contact: Option<String>,
    state: Option<String>,
    preferred_viewed_inverted: bool,
    book_moving_right_to_left: bool,
    properties: BTreeMap<String, String>,
    rendering: Option<String>,
}

impl ScaleBuilder {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            width: Mm(0.0),
            first_track_axis: Mm(0.0),
            track_width: Mm(0.0),
            intertrack: Mm(0.0),
            speed_mm_s: 0.0,
            tracks: Vec::new(),
            pipe_stops: Vec::new(),
            constraints: Vec::new(),
            informations: String::new(),
            contact: None,
            state: None,
            preferred_viewed_inverted: false,
            book_moving_right_to_left: true,
            properties: BTreeMap::new(),
            rendering: None,
        }
    }

    /// Replaces the name. An empty name still fails [`ScaleBuilder::build`].
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    pub fn width(mut self, width: Mm) -> Self {
        self.width = width;
        self
    }

    pub fn first_track_axis(mut self, axis: Mm) -> Self {
        self.first_track_axis = axis;
        self
    }

    pub fn track_width(mut self, width: Mm) -> Self {
        self.track_width = width;
        self
    }

    pub fn intertrack(mut self, intertrack: Mm) -> Self {
        self.intertrack = intertrack;
        self
    }

    pub fn speed_mm_s(mut self, speed_mm_s: f64) -> Self {
        self.speed_mm_s = speed_mm_s;
        self
    }

    /// Appends one track. [`ScaleBuilder::tracks`] replaces the whole list.
    pub fn track(mut self, track: TrackDef) -> Self {
        self.tracks.push(track);
        self
    }

    pub fn tracks(mut self, tracks: Vec<TrackDef>) -> Self {
        self.tracks = tracks;
        self
    }

    pub fn pipe_stops(mut self, pipe_stops: Vec<PipeStopGroup>) -> Self {
        self.pipe_stops = pipe_stops;
        self
    }

    /// Appends one constraint. [`ScaleBuilder::constraints`] replaces the whole list.
    pub fn constraint(mut self, constraint: Constraint) -> Self {
        self.constraints.push(constraint);
        self
    }

    pub fn constraints(mut self, constraints: Vec<Constraint>) -> Self {
        self.constraints = constraints;
        self
    }

    pub fn informations(mut self, informations: impl Into<String>) -> Self {
        self.informations = informations.into();
        self
    }

    pub fn contact(mut self, contact: Option<String>) -> Self {
        self.contact = contact;
        self
    }

    pub fn state(mut self, state: Option<String>) -> Self {
        self.state = state;
        self
    }

    pub fn preferred_viewed_inverted(mut self, preferred: bool) -> Self {
        self.preferred_viewed_inverted = preferred;
        self
    }

    pub fn book_moving_right_to_left(mut self, right_to_left: bool) -> Self {
        self.book_moving_right_to_left = right_to_left;
        self
    }

    pub fn properties(mut self, properties: BTreeMap<String, String>) -> Self {
        self.properties = properties;
        self
    }

    pub fn rendering(mut self, rendering: Option<String>) -> Self {
        self.rendering = rendering;
        self
    }

    /// Rejects an empty name, a non-positive dimension or speed, and an empty track list.
    pub fn build(self) -> Result<Scale, ScaleError> {
        if self.name.is_empty() {
            return Err(ScaleError::EmptyName);
        }
        positive(self.width.0, "width")?;
        positive(self.first_track_axis.0, "first track axis")?;
        positive(self.track_width.0, "track width")?;
        positive(self.intertrack.0, "intertrack")?;
        positive(self.speed_mm_s, "speed")?;
        if self.tracks.is_empty() {
            return Err(ScaleError::EmptyTracks);
        }
        Ok(Scale {
            name: self.name,
            width: self.width,
            first_track_axis: self.first_track_axis,
            track_width: self.track_width,
            intertrack: self.intertrack,
            speed_mm_s: self.speed_mm_s,
            tracks: self.tracks,
            pipe_stops: self.pipe_stops,
            constraints: self.constraints,
            informations: self.informations,
            contact: self.contact,
            state: self.state,
            preferred_viewed_inverted: self.preferred_viewed_inverted,
            book_moving_right_to_left: self.book_moving_right_to_left,
            properties: self.properties,
            rendering: self.rendering,
        })
    }
}

fn positive(value: f64, field: &'static str) -> Result<(), ScaleError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(ScaleError::NonPositive { field })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_builder_round_trip_keeps_every_field() {
        let scale = ScaleBuilder::new("Organ")
            .width(Mm(200.0))
            .first_track_axis(Mm(8.0))
            .track_width(Mm(2.5))
            .intertrack(Mm(3.5))
            .speed_mm_s(60.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: Some("CHANT".into()),
                },
                TrackDef::Silent,
            ])
            .pipe_stops(vec![PipeStopGroup {
                name: "CHANT".into(),
                stops: vec![PipeStop {
                    name: "FLUTE".into(),
                    register_controlled: true,
                }],
            }])
            .constraint(Constraint::MinimumHoleLength(Mm(4.0)))
            .informations("notes")
            .contact(Some("PLF".into()))
            .state(Some("INPROGRESS".into()))
            .preferred_viewed_inverted(true)
            .book_moving_right_to_left(false)
            .properties(BTreeMap::from([("central_hole_size".into(), "10".into())]))
            .rendering(Some("default".into()))
            .build()
            .expect("scale");
        let again = scale
            .to_builder()
            .speed_mm_s(55.0)
            .build()
            .expect("rebuild");
        assert_eq!(again.speed_mm_s(), 55.0);
        assert_eq!(again.name(), scale.name());
        assert_eq!(again.tracks(), scale.tracks());
        assert_eq!(again.pipe_stops(), scale.pipe_stops());
        assert_eq!(again.constraints(), scale.constraints());
        assert_eq!(again.informations(), scale.informations());
        assert_eq!(again.contact(), scale.contact());
        assert_eq!(again.state(), scale.state());
        assert_eq!(
            again.preferred_viewed_inverted(),
            scale.preferred_viewed_inverted()
        );
        assert_eq!(
            again.book_moving_right_to_left(),
            scale.book_moving_right_to_left()
        );
        assert_eq!(again.properties(), scale.properties());
        assert_eq!(again.rendering(), scale.rendering());
    }
}
