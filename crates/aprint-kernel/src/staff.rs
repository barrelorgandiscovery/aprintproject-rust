//! Staff reading of a book: one staff per pipe-stop group, plus percussion.
//!
//! The `.book` still stores holes. This model is derived for the score strip.
//! Quantization belongs to the reading. It does not rewrite the holes.

use crate::book::{Book, Event, HoleId};
use crate::midi::MidiCode;
use crate::scale::{Scale, TrackDef};
use crate::units::{TimeUs, TrackIndex};

/// Default crotchet when the book stores no tempo, matching MIDI import.
pub const DEFAULT_CROCHET_US: i64 = 500_000;

/// Clef drawn at the left of a staff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clef {
    Treble,
    Bass,
    Percussion,
}

/// One staff of the score.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Staff {
    /// Pipe-stop group, percussion, or the scale name.
    pub name: String,
    pub clef: Clef,
    /// Tracks whose holes land on this staff.
    pub tracks: Vec<TrackIndex>,
}

/// One note head, tied to the hole that produced it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffNote {
    pub hole: HoleId,
    pub staff: usize,
    pub midi: MidiCode,
    pub start: TimeUs,
    pub length: TimeUs,
    /// Quantized length in thirty-second notes. At least 1.
    pub thirty_seconds: u16,
    pub sharp: bool,
}

/// A rest in a gap on one staff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffRest {
    pub staff: usize,
    pub start: TimeUs,
    pub length: TimeUs,
    pub thirty_seconds: u16,
}

/// A register hole shown as a mark above the system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffMark {
    pub hole: HoleId,
    pub start: TimeUs,
    pub label: String,
}

/// How a note is meant to be heard on the organ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteNuance {
    /// Short hole: the pipe speaks again.
    pub picked: bool,
    /// Long hole: the pipe stays open, as after a ligature.
    pub held: bool,
    /// Another note at the same start, twelve semitones away.
    pub octave: bool,
}

/// Derived staff reading of one book.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffScore {
    pub staves: Vec<Staff>,
    pub notes: Vec<StaffNote>,
    pub rests: Vec<StaffRest>,
    pub marks: Vec<StaffMark>,
    pub meter_num: u8,
    pub meter_den: u8,
}

/// Builds the staff reading of `book`.
pub fn staff_score(book: &Book) -> StaffScore {
    let staves = staff_list(book.scale());
    let tempo = tempo_map(book);
    let (meter_num, meter_den) = meter_of(book);
    let mut notes = Vec::new();
    let mut marks = Vec::new();
    for (staff_index, staff) in staves.iter().enumerate() {
        for track in &staff.tracks {
            for (id, hole) in book.holes_on_track(*track) {
                match book.scale().tracks().get(track.0 as usize) {
                    Some(TrackDef::Note { midi, .. }) => notes.push(StaffNote {
                        hole: id,
                        staff: staff_index,
                        midi: *midi,
                        start: hole.start,
                        length: hole.length,
                        thirty_seconds: quantize_thirty_seconds(
                            hole.length.0,
                            crotchet_at(&tempo, hole.start),
                        ),
                        sharp: midi % 12 == 1
                            || midi % 12 == 3
                            || midi % 12 == 6
                            || midi % 12 == 8
                            || midi % 12 == 10,
                    }),
                    Some(TrackDef::Percussion { midi, .. }) => notes.push(StaffNote {
                        hole: id,
                        staff: staff_index,
                        midi: *midi,
                        start: hole.start,
                        length: hole.length,
                        thirty_seconds: quantize_thirty_seconds(
                            hole.length.0,
                            crotchet_at(&tempo, hole.start),
                        ),
                        sharp: false,
                    }),
                    _ => {}
                }
            }
        }
    }
    for (index, track) in book.scale().tracks().iter().enumerate() {
        let Ok(index) = u16::try_from(index) else {
            continue;
        };
        let label = match track {
            TrackDef::RegisterStart { stop, .. } => stop.clone(),
            TrackDef::RegisterReset { group, .. } => format!("{group} reset"),
            _ => continue,
        };
        for (id, hole) in book.holes_on_track(TrackIndex(index)) {
            marks.push(StaffMark {
                hole: id,
                start: hole.start,
                label: label.clone(),
            });
        }
    }
    notes.sort_by_key(|note| (note.staff, note.start, note.midi, note.hole));
    marks.sort_by_key(|mark| (mark.start, mark.hole));
    let rests = rests_of(&staves, &notes, &tempo);
    StaffScore {
        staves,
        notes,
        rests,
        marks,
        meter_num,
        meter_den,
    }
}

/// Nuance of one staff note, read from duration and simultaneous octaves.
pub fn note_nuance(score: &StaffScore, note: &StaffNote) -> NoteNuance {
    let octave = score.notes.iter().any(|other| {
        other.hole != note.hole
            && other.start == note.start
            && (i16::from(other.midi) - i16::from(note.midi)).abs() == 12
    });
    NoteNuance {
        picked: note.thirty_seconds <= 2,
        held: note.thirty_seconds >= 16,
        octave,
    }
}

/// Staff index of a track, when that track is drawn on a staff.
pub fn staff_of_track(scale: &Scale, track: TrackIndex) -> Option<usize> {
    staff_list(scale)
        .iter()
        .position(|staff| staff.tracks.contains(&track))
}

fn staff_list(scale: &Scale) -> Vec<Staff> {
    let mut staves = Vec::new();
    let mut grouped = vec![false; scale.tracks().len()];
    for group in scale.pipe_stops() {
        if group.name.is_empty() {
            continue;
        }
        let mut tracks = Vec::new();
        let mut highest = None;
        for (index, track) in scale.tracks().iter().enumerate() {
            let TrackDef::Note {
                midi,
                pipe_stop_group: Some(name),
            } = track
            else {
                continue;
            };
            if name != &group.name {
                continue;
            }
            let Ok(index) = u16::try_from(index) else {
                continue;
            };
            grouped[index as usize] = true;
            tracks.push(TrackIndex(index));
            highest = Some(highest.map_or(*midi, |high: MidiCode| high.max(*midi)));
        }
        if tracks.is_empty() {
            continue;
        }
        staves.push(Staff {
            name: group.name.clone(),
            clef: clef_for(highest),
            tracks,
        });
    }
    let mut leftover = Vec::new();
    let mut leftover_high = None;
    for (index, track) in scale.tracks().iter().enumerate() {
        if grouped.get(index).copied().unwrap_or(false) {
            continue;
        }
        let TrackDef::Note { midi, .. } = track else {
            continue;
        };
        let Ok(index) = u16::try_from(index) else {
            continue;
        };
        leftover.push(TrackIndex(index));
        leftover_high = Some(leftover_high.map_or(*midi, |high: MidiCode| high.max(*midi)));
    }
    if !leftover.is_empty() {
        staves.push(Staff {
            name: scale.name().to_string(),
            clef: clef_for(leftover_high),
            tracks: leftover,
        });
    }
    let mut drums = Vec::new();
    for (index, track) in scale.tracks().iter().enumerate() {
        if matches!(track, TrackDef::Percussion { .. }) {
            if let Ok(index) = u16::try_from(index) {
                drums.push(TrackIndex(index));
            }
        }
    }
    if !drums.is_empty() {
        staves.push(Staff {
            name: "Percussion".into(),
            clef: Clef::Percussion,
            tracks: drums,
        });
    }
    staves
}

fn clef_for(highest: Option<MidiCode>) -> Clef {
    match highest {
        Some(midi) if midi < 67 => Clef::Bass,
        _ => Clef::Treble,
    }
}

fn tempo_map(book: &Book) -> Vec<(TimeUs, i64)> {
    let mut map = vec![(TimeUs(0), DEFAULT_CROCHET_US)];
    for (_, time, event) in book.events() {
        if let Event::Tempo { crotchet } = event {
            if crotchet.0 > 0 {
                map.push((time, crotchet.0));
            }
        }
    }
    map.sort_by_key(|(time, _)| *time);
    map
}

fn crotchet_at(tempo: &[(TimeUs, i64)], time: TimeUs) -> i64 {
    tempo
        .iter()
        .rev()
        .find(|(at, _)| at.0 <= time.0)
        .map(|(_, crotchet)| *crotchet)
        .unwrap_or(DEFAULT_CROCHET_US)
}

fn meter_of(book: &Book) -> (u8, u8) {
    book.events()
        .into_iter()
        .find_map(|(_, _, event)| match event {
            Event::Signature {
                numerator,
                denominator,
            } if numerator > 0 && denominator > 0 => Some((numerator, denominator)),
            _ => None,
        })
        .unwrap_or((4, 4))
}

/// Nearest thirty-second. A sounding hole is at least one thirty-second.
pub fn quantize_thirty_seconds(length_us: i64, crotchet_us: i64) -> u16 {
    if length_us <= 0 || crotchet_us <= 0 {
        return 1;
    }
    let unit = (crotchet_us / 8).max(1);
    let rounded = (length_us + unit / 2) / unit;
    u16::try_from(rounded.max(1)).unwrap_or(u16::MAX)
}

fn rests_of(staves: &[Staff], notes: &[StaffNote], tempo: &[(TimeUs, i64)]) -> Vec<StaffRest> {
    let mut rests = Vec::new();
    for (staff_index, _) in staves.iter().enumerate() {
        let mut cursor = 0i64;
        for note in notes.iter().filter(|note| note.staff == staff_index) {
            let gap = note.start.0.saturating_sub(cursor);
            let thirty_seconds = quantize_thirty_seconds(gap, crotchet_at(tempo, TimeUs(cursor)));
            if gap > 0 && thirty_seconds >= 1 && gap >= crotchet_at(tempo, TimeUs(cursor)) / 16 {
                rests.push(StaffRest {
                    staff: staff_index,
                    start: TimeUs(cursor),
                    length: TimeUs(gap),
                    thirty_seconds,
                });
            }
            cursor = cursor.max(note.start.0.saturating_add(note.length.0));
        }
    }
    rests
}

/// Diatonic staff step of a MIDI note. C is 0 in each octave.
pub fn diatonic_step(midi: MidiCode) -> i32 {
    const STEP: [i32; 12] = [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6];
    i32::from(midi / 12) * 7 + STEP[(midi % 12) as usize]
}

/// Bottom-line diatonic step for a clef.
pub fn clef_bottom_step(clef: Clef) -> i32 {
    match clef {
        Clef::Treble => diatonic_step(64),
        Clef::Bass | Clef::Percussion => diatonic_step(43),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{Book, Hole};
    use crate::scale::{ScaleBuilder, TrackDef};
    use crate::units::Mm;

    fn book() -> Book {
        let scale = ScaleBuilder::new("staff")
            .width(Mm(80.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(50.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 72,
                    pipe_stop_group: Some("CHANT".into()),
                },
                TrackDef::Note {
                    midi: 48,
                    pipe_stop_group: Some("BASSE".into()),
                },
                TrackDef::RegisterStart {
                    group: "CHANT".into(),
                    stop: "FLUTE".into(),
                    length: None,
                    delay: None,
                },
            ])
            .pipe_stops(vec![
                crate::PipeStopGroup {
                    name: "CHANT".into(),
                    stops: vec![],
                },
                crate::PipeStopGroup {
                    name: "BASSE".into(),
                    stops: vec![],
                },
            ])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "staff");
        book.add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(500_000)))
            .unwrap();
        book.add_hole(Hole::new(TrackIndex(1), TimeUs(0), TimeUs(1_000_000)))
            .unwrap();
        book.add_hole(Hole::new(TrackIndex(2), TimeUs(0), TimeUs(100_000)))
            .unwrap();
        book
    }

    #[test]
    fn staff_model_keeps_hole_ids_and_quantizes_a_crotchet() {
        let score = staff_score(&book());
        assert_eq!(score.staves.len(), 2);
        assert_eq!(score.staves[0].name, "CHANT");
        assert_eq!(score.staves[0].clef, Clef::Treble);
        assert_eq!(score.staves[1].clef, Clef::Bass);
        assert_eq!(score.notes.len(), 2);
        assert_eq!(score.notes[0].midi, 72);
        assert_eq!(score.notes[0].thirty_seconds, 8);
        assert_eq!(score.notes[1].thirty_seconds, 16);
        assert_eq!(score.marks.len(), 1);
        assert_eq!(score.marks[0].label, "FLUTE");
        assert_eq!(score.meter_num, 4);
    }

    #[test]
    fn a_picked_hole_stays_at_least_one_thirty_second() {
        assert_eq!(quantize_thirty_seconds(10_000, 500_000), 1);
        assert_eq!(quantize_thirty_seconds(500_000, 500_000), 8);
    }

    #[test]
    fn a_short_note_is_picked_and_a_half_note_is_held() {
        let score = staff_score(&book());
        let chant = score.notes.iter().find(|note| note.midi == 72).unwrap();
        let bass = score.notes.iter().find(|note| note.midi == 48).unwrap();
        assert!(!note_nuance(&score, chant).held);
        assert!(note_nuance(&score, bass).held);
        let mut short = book();
        let id = short
            .add_hole(Hole::new(TrackIndex(0), TimeUs(800_000), TimeUs(40_000)))
            .unwrap();
        let score = staff_score(&short);
        let note = score.notes.iter().find(|note| note.hole == id).unwrap();
        assert!(note_nuance(&score, note).picked);
    }
}
