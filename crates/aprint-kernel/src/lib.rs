//! Domain types for a book: scale, holes, events, checkers, and edits.
//!
//! Nothing in this crate reads or writes a file. Callers pass paths at the edge.

#![forbid(unsafe_code)]

mod check;

pub mod book;
pub mod command;
pub mod geom;
pub mod imagery;
pub mod instrument;
pub mod midi;
pub mod profile;
pub mod scale;
pub mod units;

pub use book::{Book, BookError, BookMeta, Event, EventId, Hole, HoleId};
pub use check::{check, Issue, IssueKind};
pub use command::{
    add_merged, cut_span, merge_overlaps, scale_hole_times, shift_holes_from, transpose_semitones,
    Edit,
};
pub use imagery::{
    band_rows, keep_long_enough, replace_all_holes, track_band_percent, BandKind, CaptureWindow,
    ColumnReader, EdgePoint, ImageryError, RangeInclusiveU32, Sample, SampleSet, SourcePx,
    StripEdges, StripGeometry, DEFAULT_FRAME_STEP, DEFAULT_OVERLAP_PX,
};
pub use instrument::Instrument;
pub use midi::{midi_code, midi_label, MidiCode, MidiNameError};
pub use profile::{GroupCapability, PercussionVoice, RegisterCommand, ScaleProfile};
pub use scale::{Constraint, PipeStop, PipeStopGroup, Scale, ScaleBuilder, ScaleError, TrackDef};
pub use units::{Mm, TimeUs, TrackIndex};

#[cfg(test)]
mod tests;
