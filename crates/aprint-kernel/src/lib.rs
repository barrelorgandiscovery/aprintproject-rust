//! Domain types for a book: scale, holes, events, checkers, and edits.
//!
//! Nothing in this crate reads or writes a file. Callers pass paths at the edge.

#![forbid(unsafe_code)]

mod check;

pub mod book;
pub mod chord;
pub mod command;
pub mod geom;
pub mod imagery;
pub mod instrument;
pub mod midi;
pub mod music;
pub mod profile;
pub mod scale;
pub mod score;
pub mod staff;
pub mod units;

pub use book::{Book, BookError, BookMeta, Event, EventId, Hole, HoleId};
pub use check::{check, Issue, IssueKind};
pub use chord::{
    bass_group_name, chord_group_name, parse_chord, voice_chords, ChordError, ChordSymbol,
    Omission, VoicedNote, Voicing, VoicingOptions, MAX_VOICES,
};
pub use command::{
    add_merged, add_octaves, cut_span, default_ligature_mm, default_pick_mm, ligature_notes,
    merge_overlaps, pick_notes, scale_hole_times, shift_holes_from, transpose_semitones,
    ArrangeError, Edit, OctaveResult, DEFAULT_LIGATURE_MM, DEFAULT_PICK_MM,
};
pub use imagery::{
    band_rows, keep_long_enough, replace_all_holes, track_band_percent, BandKind, CaptureWindow,
    ColumnReader, EdgePoint, ImageryError, RangeInclusiveU32, Sample, SampleSet, SourcePx,
    StripEdges, StripGeometry, DEFAULT_FRAME_STEP, DEFAULT_OVERLAP_PX,
};
pub use instrument::Instrument;
pub use midi::{midi_code, midi_label, MidiCode, MidiNameError};
pub use music::{
    first_bar_us, music_notes, pitch_class_name, read_bar_chords, read_bars, read_chord, read_key,
    upper_line, Bar, BarReading, ChordReading, Key, KeyReading, MusicNote, ReadChord, Spelling,
};
pub use profile::{GroupCapability, PercussionVoice, RegisterCommand, ScaleProfile};
pub use scale::{Constraint, PipeStop, PipeStopGroup, Scale, ScaleBuilder, ScaleError, TrackDef};
pub use score::{score_lanes, ScoreLane, ScoreLaneKind};
pub use staff::{
    clef_bottom_step, diatonic_step, note_nuance, percussion_step, staff_of_track, staff_score,
    ticks_to_thirty_seconds, Accidental, Clef, NoteNuance, Staff, StaffChord, StaffMark, StaffNote,
    StaffRest, StaffScore, DEFAULT_CROCHET_US, TICKS_PER_CROCHET,
};
pub use units::{Mm, TimeUs, TrackIndex};

#[cfg(test)]
mod tests;
