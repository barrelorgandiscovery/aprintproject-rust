//! Readers and writers for `.gamme` scales, virtual-book XML, and MIDI files.
//!
//! Scale files are accepted from version 0 through 6. Writing always emits
//! version 6. Book XML is dispatched on the namespace (2010, 2012, 2014, 2016).
//! The normal save writes 2016; [`write_book_2010`] writes the old namespace.

#![forbid(unsafe_code)]

mod bookimage;
mod bookxml;
mod error;
mod gamme;
mod midi;
mod scale_build;

pub use bookimage::{
    bookimage_tile_count, read_bookimage_tile, write_bookimage, BookImageWriter, BookTile,
};
pub use bookxml::{read_book, write_book, write_book_2010};
pub use error::FormatError;
pub use gamme::{read_gamme, write_gamme};
pub use midi::{
    double_targets, export_midi, fit_midi, import_midi, import_midi_with, punched_hole,
    rank_transpositions, read_midi_notes, recover_place, scale_coverage, scan_midi, DoubleTarget,
    GroupCoverage, MidiFit, MidiImport, MidiImportOptions, MidiNote, MidiScan, MissKind, NotePlace,
    RecoverHow, RecoverPlace, ScaleCoverage, TransposeFit, UnmatchedNote, UnmatchedPitch,
};

pub use aprint_kernel::{bass_group_name, Book, Scale, TimeUs, TrackIndex};

pub(crate) use aprint_kernel::{
    midi_code, midi_label, BookMeta, Constraint, Event, Hole, Mm, PipeStop, PipeStopGroup,
    ScaleBuilder, TrackDef,
};
