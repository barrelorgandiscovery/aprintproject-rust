//! Staff reading of a book: one staff per pipe-stop group, plus percussion.
//!
//! Note staves run from the highest mean pitch to the lowest. Percussion is last.
//!
//! The `.book` still stores holes. This model is derived for the score strip.
//! Quantization belongs to the reading. It does not rewrite the holes.

use crate::book::{Book, Event, HoleId};
use crate::midi::MidiCode;
use crate::scale::{Scale, TrackDef};
use crate::units::{TimeUs, TrackIndex};

/// Default crotchet when the book stores no tempo and no pulse can be read.
pub const DEFAULT_CROCHET_US: i64 = 500_000;

/// Ticks in one crotchet. 48 divides eighths, sixteenths, and triplets.
pub const TICKS_PER_CROCHET: u16 = 48;

/// Clef drawn at the left of a staff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clef {
    Treble,
    Bass,
    Percussion,
}

/// Accidental drawn beside a head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accidental {
    None,
    Sharp,
    Natural,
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
    /// Written length in ticks. 48 ticks are one crotchet.
    pub ticks: u16,
    /// Quantized written length in thirty-second notes. At least 1.
    pub thirty_seconds: u16,
    /// Pitch is a sharp on this track.
    pub sharp: bool,
    /// Accidental to draw after measure memory.
    pub accidental: Accidental,
    /// Chord index on this staff, when the note belongs to a chord.
    pub chord: usize,
}

/// Simultaneous heads on one staff, sharing one stem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffChord {
    pub staff: usize,
    pub start: TimeUs,
    /// Written length in ticks. 48 ticks are one crotchet.
    pub ticks: u16,
    /// Indices into [`StaffScore::notes`].
    pub notes: Vec<usize>,
    pub stem_up: bool,
    /// Beam group on this staff, or `None` when the chord is unbeamed.
    pub beam: Option<usize>,
    /// Tuplet figure, usually 3, or 0 when the chord is not in a tuplet.
    pub tuplet: u8,
}

/// A rest in a gap on one staff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffRest {
    pub staff: usize,
    pub start: TimeUs,
    pub length: TimeUs,
    pub ticks: u16,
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
    pub chords: Vec<StaffChord>,
    pub rests: Vec<StaffRest>,
    pub marks: Vec<StaffMark>,
    pub meter_num: u8,
    pub meter_den: u8,
    /// Crotchet used for the reading, in microseconds.
    pub crotchet_us: i64,
}

/// Builds the staff reading of `book`.
pub fn staff_score(book: &Book) -> StaffScore {
    let staves = staff_list(book.scale());
    let tempo = tempo_map(book);
    let (meter_num, meter_den) = meter_of(book);
    let crotchet_us = reading_crotchet(book, &staves, &tempo);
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
                        ticks: 0,
                        thirty_seconds: 1,
                        sharp: is_sharp(*midi),
                        accidental: Accidental::None,
                        chord: 0,
                    }),
                    Some(TrackDef::Percussion { midi, .. }) => notes.push(StaffNote {
                        hole: id,
                        staff: staff_index,
                        midi: *midi,
                        start: hole.start,
                        length: hole.length,
                        ticks: 0,
                        thirty_seconds: 1,
                        sharp: false,
                        accidental: Accidental::None,
                        chord: 0,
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
    let mut chords = build_chords(&staves, &mut notes, crotchet_us);
    apply_beams_and_tuplets(&mut chords, crotchet_us);
    apply_accidentals(&staves, &mut notes, crotchet_us, meter_num);
    let rests = rests_of(&staves, &chords, crotchet_us);
    StaffScore {
        staves,
        notes,
        chords,
        rests,
        marks,
        meter_num,
        meter_den,
        crotchet_us,
    }
}

/// Nuance of one staff note, read from duration and simultaneous octaves.
pub fn note_nuance(score: &StaffScore, note: &StaffNote) -> NoteNuance {
    let octave = score.notes.iter().any(|other| {
        other.hole != note.hole
            && other.start == note.start
            && (i16::from(other.midi) - i16::from(note.midi)).abs() == 12
    });
    let written_us = ticks_to_us(note.ticks, score.crotchet_us);
    NoteNuance {
        picked: note.length.0.saturating_mul(2) < written_us.max(1),
        held: note.ticks >= TICKS_PER_CROCHET.saturating_mul(2),
        octave,
    }
}

/// Staff index of a track, when that track is drawn on a staff.
pub fn staff_of_track(scale: &Scale, track: TrackIndex) -> Option<usize> {
    staff_list(scale)
        .iter()
        .position(|staff| staff.tracks.contains(&track))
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

/// Staff step of a percussion voice, from the bottom line.
pub fn percussion_step(midi: MidiCode) -> i32 {
    match midi {
        35 | 36 => 2,
        38 | 40 => 4,
        81 | 82 => 6,
        _ => 4,
    }
}

/// Thirty-second count of a tick length, for heads, rests, and flags.
pub fn ticks_to_thirty_seconds(ticks: u16) -> u16 {
    let scaled = u32::from(ticks).saturating_mul(8);
    let rounded = (scaled + u32::from(TICKS_PER_CROCHET) / 2) / u32::from(TICKS_PER_CROCHET);
    u16::try_from(rounded.max(1)).unwrap_or(u16::MAX)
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
    staves.sort_by(|left, right| {
        let left_drums = left.clef == Clef::Percussion;
        let right_drums = right.clef == Clef::Percussion;
        left_drums.cmp(&right_drums).then_with(|| {
            staff_mean_midi(scale, right)
                .partial_cmp(&staff_mean_midi(scale, left))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });
    staves
}

fn staff_mean_midi(scale: &Scale, staff: &Staff) -> f32 {
    let mut sum = 0u32;
    let mut count = 0u32;
    for track in &staff.tracks {
        let Some(TrackDef::Note { midi, .. }) = scale.tracks().get(track.0 as usize) else {
            continue;
        };
        sum = sum.saturating_add(u32::from(*midi));
        count = count.saturating_add(1);
    }
    if count == 0 {
        0.0
    } else {
        sum as f32 / count as f32
    }
}

fn clef_for(highest: Option<MidiCode>) -> Clef {
    match highest {
        Some(midi) if midi < 67 => Clef::Bass,
        _ => Clef::Treble,
    }
}

fn tempo_map(book: &Book) -> Vec<(TimeUs, i64)> {
    let mut map = Vec::new();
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

fn reading_crotchet(book: &Book, staves: &[Staff], tempo: &[(TimeUs, i64)]) -> i64 {
    if let Some((_, crotchet)) = tempo.first() {
        return *crotchet;
    }
    infer_crotchet(book, staves).unwrap_or(DEFAULT_CROCHET_US)
}

fn infer_crotchet(book: &Book, staves: &[Staff]) -> Option<i64> {
    let mut onsets = staff_onsets(book, staves, true);
    if onsets.len() < 4 {
        onsets = staff_onsets(book, staves, false);
    }
    if onsets.len() < 4 {
        return None;
    }
    let mut gaps: Vec<i64> = onsets
        .windows(2)
        .map(|pair| pair[1].saturating_sub(pair[0]))
        .filter(|gap| (180_000..=1_200_000).contains(gap))
        .collect();
    if gaps.len() < 3 {
        return None;
    }
    gaps.sort_unstable();
    let median = gaps[gaps.len() / 2];
    if (350_000..=900_000).contains(&median) {
        return Some(median);
    }
    if median < 350_000 {
        let doubled = median.saturating_mul(2);
        if (350_000..=900_000).contains(&doubled) {
            return Some(doubled);
        }
    }
    Some(median)
}

fn staff_onsets(book: &Book, staves: &[Staff], bass_only: bool) -> Vec<i64> {
    let mut onsets = Vec::new();
    for staff in staves {
        let bass = staff.clef == Clef::Bass
            && (staff.name.eq_ignore_ascii_case("BASSE")
                || staff.name.eq_ignore_ascii_case("BASS")
                || staff.name.to_ascii_uppercase().contains("BASS"));
        if bass_only && !bass && staff.clef != Clef::Percussion {
            continue;
        }
        if bass_only && staff.clef == Clef::Percussion {
            for track in &staff.tracks {
                if let Some(TrackDef::Percussion { midi, .. }) =
                    book.scale().tracks().get(track.0 as usize)
                {
                    if !matches!(*midi, 35 | 36) {
                        continue;
                    }
                }
                for (_, hole) in book.holes_on_track(*track) {
                    onsets.push(hole.start.0);
                }
            }
            continue;
        }
        if bass_only && !bass {
            continue;
        }
        for track in &staff.tracks {
            for (_, hole) in book.holes_on_track(*track) {
                onsets.push(hole.start.0);
            }
        }
    }
    onsets.sort_unstable();
    onsets.dedup();
    onsets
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
    ticks_to_thirty_seconds(quantize_ticks(length_us, crotchet_us))
}

/// Nearest tick length on the binary and ternary grid.
pub fn quantize_ticks(length_us: i64, crotchet_us: i64) -> u16 {
    if length_us <= 0 || crotchet_us <= 0 {
        return 6;
    }
    const GRID: [u16; 14] = [6, 8, 12, 16, 18, 24, 32, 36, 48, 64, 72, 96, 144, 192];
    let mut best = GRID[0];
    let mut best_err = i64::MAX;
    for ticks in GRID {
        let expect = ticks_to_us(ticks, crotchet_us);
        let err = (length_us - expect).abs();
        if err < best_err {
            best_err = err;
            best = ticks;
        }
    }
    best
}

fn ticks_to_us(ticks: u16, crotchet_us: i64) -> i64 {
    crotchet_us.saturating_mul(i64::from(ticks)) / i64::from(TICKS_PER_CROCHET)
}

fn is_sharp(midi: MidiCode) -> bool {
    matches!(midi % 12, 1 | 3 | 6 | 8 | 10)
}

fn build_chords(staves: &[Staff], notes: &mut [StaffNote], crotchet_us: i64) -> Vec<StaffChord> {
    let mut chords: Vec<StaffChord> = Vec::new();
    let mut index = 0;
    while index < notes.len() {
        let staff = notes[index].staff;
        let start = notes[index].start;
        let mut members = Vec::new();
        let mut end = notes[index].start.0.saturating_add(notes[index].length.0);
        while index < notes.len() && notes[index].staff == staff && notes[index].start == start {
            end = end.max(notes[index].start.0.saturating_add(notes[index].length.0));
            members.push(index);
            index += 1;
        }
        let next = notes.get(index).and_then(|note| {
            if note.staff == staff {
                Some(note.start.0)
            } else {
                None
            }
        });
        let span = match next {
            Some(next_start) => {
                let onset_span = next_start.saturating_sub(start.0);
                let silence = next_start.saturating_sub(end);
                if silence > crotchet_us && onset_span > crotchet_us.saturating_mul(2) {
                    end.saturating_sub(start.0)
                } else {
                    onset_span
                }
            }
            None => chords
                .last()
                .filter(|prev| prev.staff == staff)
                .map(|prev| start.0.saturating_sub(prev.start.0))
                .filter(|prev_span| *prev_span > 0 && end.saturating_sub(start.0) < *prev_span)
                .unwrap_or_else(|| end.saturating_sub(start.0)),
        };
        let ticks = quantize_ticks(span, crotchet_us);
        let thirty_seconds = ticks_to_thirty_seconds(ticks);
        let chord_index = chords.len();
        let mut steps = Vec::new();
        for &note_index in &members {
            notes[note_index].ticks = ticks;
            notes[note_index].thirty_seconds = thirty_seconds;
            notes[note_index].chord = chord_index;
            let clef = staves
                .get(staff)
                .map(|item| item.clef)
                .unwrap_or(Clef::Treble);
            steps.push(staff_step(clef, notes[note_index].midi));
        }
        let stem_up = stem_up_for(&steps);
        chords.push(StaffChord {
            staff,
            start,
            ticks,
            notes: members,
            stem_up,
            beam: None,
            tuplet: 0,
        });
    }
    chords
}

fn staff_step(clef: Clef, midi: MidiCode) -> i32 {
    if clef == Clef::Percussion {
        percussion_step(midi)
    } else {
        diatonic_step(midi) - clef_bottom_step(clef)
    }
}

fn stem_up_for(steps: &[i32]) -> bool {
    if steps.is_empty() {
        return true;
    }
    let mut farthest = steps[0];
    for &step in steps {
        if (step - 4).abs() > (farthest - 4).abs() {
            farthest = step;
        }
    }
    farthest < 4
}

fn apply_beams_and_tuplets(chords: &mut [StaffChord], crotchet_us: i64) {
    let beat_ticks = i64::from(TICKS_PER_CROCHET);
    let beat_us = crotchet_us.max(1);
    let mut beam_id = 0usize;
    let mut start = 0usize;
    while start < chords.len() {
        let staff = chords[start].staff;
        let mut end = start + 1;
        while end < chords.len() && chords[end].staff == staff {
            end += 1;
        }
        mark_tuplets(&mut chords[start..end], beat_ticks);
        let mut index = start;
        while index < end {
            if chords[index].ticks > 24 {
                index += 1;
                continue;
            }
            let beat_index = chords[index].start.0.div_euclid(beat_us);
            let mut last = index + 1;
            while last < end
                && chords[last].ticks <= 24
                && chords[last].start.0.div_euclid(beat_us) == beat_index
            {
                last += 1;
            }
            if last - index >= 2 {
                for chord in &mut chords[index..last] {
                    chord.beam = Some(beam_id);
                }
                beam_id = beam_id.saturating_add(1);
            }
            index = last;
        }
        start = end;
    }
}

fn mark_tuplets(chords: &mut [StaffChord], beat: i64) {
    let mut index = 0;
    while index < chords.len() {
        if index + 2 < chords.len()
            && chords[index].ticks == 16
            && chords[index + 1].ticks == 16
            && chords[index + 2].ticks == 16
            && span_ticks(&chords[index..index + 3]) == beat
        {
            chords[index].tuplet = 3;
            chords[index + 1].tuplet = 3;
            chords[index + 2].tuplet = 3;
            index += 3;
            continue;
        }
        if index + 5 < chords.len()
            && chords[index..index + 6]
                .iter()
                .all(|chord| chord.ticks == 8)
            && span_ticks(&chords[index..index + 6]) == beat
        {
            for chord in &mut chords[index..index + 6] {
                chord.tuplet = 3;
            }
            index += 6;
            continue;
        }
        index += 1;
    }
}

fn span_ticks(chords: &[StaffChord]) -> i64 {
    chords.iter().map(|chord| i64::from(chord.ticks)).sum()
}

fn apply_accidentals(staves: &[Staff], notes: &mut [StaffNote], crotchet_us: i64, meter_num: u8) {
    let bar = crotchet_us.saturating_mul(i64::from(meter_num.max(1)));
    if bar <= 0 {
        return;
    }
    for (staff_index, staff) in staves.iter().enumerate() {
        if staff.clef == Clef::Percussion {
            continue;
        }
        let mut bar_index = i64::MIN;
        let mut state = [0i8; 80];
        for note in notes.iter_mut().filter(|note| note.staff == staff_index) {
            let current_bar = note.start.0.div_euclid(bar);
            if current_bar != bar_index {
                state = [0; 80];
                bar_index = current_bar;
            }
            let step = diatonic_step(note.midi);
            let slot = usize::try_from(step.clamp(0, 79)).unwrap_or(0);
            let wanted = if note.sharp { 1 } else { 0 };
            note.accidental = if wanted != state[slot] {
                state[slot] = wanted;
                if wanted == 1 {
                    Accidental::Sharp
                } else {
                    Accidental::Natural
                }
            } else {
                Accidental::None
            };
        }
    }
}

fn rests_of(staves: &[Staff], chords: &[StaffChord], crotchet_us: i64) -> Vec<StaffRest> {
    let mut rests = Vec::new();
    for (staff_index, _) in staves.iter().enumerate() {
        let mut cursor = 0i64;
        for chord in chords.iter().filter(|chord| chord.staff == staff_index) {
            let gap = chord.start.0.saturating_sub(cursor);
            if gap >= crotchet_us / 16 {
                let ticks = quantize_ticks(gap, crotchet_us);
                rests.push(StaffRest {
                    staff: staff_index,
                    start: TimeUs(cursor),
                    length: TimeUs(gap),
                    ticks,
                    thirty_seconds: ticks_to_thirty_seconds(ticks),
                });
            }
            cursor = cursor.max(
                chord
                    .start
                    .0
                    .saturating_add(ticks_to_us(chord.ticks, crotchet_us)),
            );
        }
    }
    rests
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
        assert_eq!(score.chords.len(), 2);
    }

    #[test]
    fn a_picked_hole_stays_at_least_one_thirty_second() {
        assert_eq!(quantize_thirty_seconds(10_000, 500_000), 1);
        assert_eq!(quantize_thirty_seconds(500_000, 500_000), 8);
        assert_eq!(quantize_ticks(500_000, 500_000), 48);
        assert_eq!(quantize_ticks(250_000, 500_000), 24);
        assert_eq!(quantize_ticks(166_667, 500_000), 16);
    }

    #[test]
    fn a_short_hole_before_the_next_onset_is_picked() {
        let mut short = book();
        short
            .add_hole(Hole::new(TrackIndex(0), TimeUs(800_000), TimeUs(40_000)))
            .unwrap();
        short
            .add_hole(Hole::new(TrackIndex(0), TimeUs(1_050_000), TimeUs(200_000)))
            .unwrap();
        let score = staff_score(&short);
        let note = score
            .notes
            .iter()
            .find(|note| note.start == TimeUs(800_000))
            .unwrap();
        assert!(note_nuance(&score, note).picked);
        let bass = score.notes.iter().find(|note| note.midi == 48).unwrap();
        assert!(note_nuance(&score, bass).held);
    }

    #[test]
    fn simultaneous_heads_share_one_chord() {
        let scale = ScaleBuilder::new("chord")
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
                    midi: 76,
                    pipe_stop_group: Some("CHANT".into()),
                },
            ])
            .pipe_stops(vec![crate::PipeStopGroup {
                name: "CHANT".into(),
                stops: vec![],
            }])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "chord");
        book.add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(200_000)))
            .unwrap();
        book.add_hole(Hole::new(TrackIndex(1), TimeUs(0), TimeUs(200_000)))
            .unwrap();
        book.add_hole(Hole::new(TrackIndex(0), TimeUs(250_000), TimeUs(200_000)))
            .unwrap();
        let score = staff_score(&book);
        assert_eq!(score.chords.len(), 2);
        assert_eq!(score.chords[0].notes.len(), 2);
        assert_eq!(score.notes[0].chord, score.notes[1].chord);
    }

    #[test]
    fn two_eighths_in_one_beat_share_a_beam() {
        let scale = ScaleBuilder::new("beam")
            .width(Mm(80.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(50.0)
            .tracks(vec![TrackDef::Note {
                midi: 72,
                pipe_stop_group: Some("CHANT".into()),
            }])
            .pipe_stops(vec![crate::PipeStopGroup {
                name: "CHANT".into(),
                stops: vec![],
            }])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "beam");
        book.add_event(
            TimeUs(0),
            crate::Event::Tempo {
                crotchet: TimeUs(500_000),
            },
        );
        book.add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(180_000)))
            .unwrap();
        book.add_hole(Hole::new(TrackIndex(0), TimeUs(250_000), TimeUs(180_000)))
            .unwrap();
        let score = staff_score(&book);
        assert_eq!(score.crotchet_us, 500_000);
        assert_eq!(score.chords.len(), 2);
        assert_eq!(score.chords[0].ticks, 24);
        assert_eq!(score.chords[1].ticks, 24);
        assert_eq!(score.chords[0].beam, score.chords[1].beam);
        assert!(score.chords[0].beam.is_some());
    }

    #[test]
    fn staves_run_from_high_mean_pitch_to_bass_then_percussion() {
        let scale = ScaleBuilder::new("order")
            .width(Mm(80.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(50.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 40,
                    pipe_stop_group: Some("BASSE".into()),
                },
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: Some("ACCOMPAGNEMENT".into()),
                },
                TrackDef::Note {
                    midi: 76,
                    pipe_stop_group: Some("CHANT".into()),
                },
                TrackDef::Percussion {
                    midi: 35,
                    delay: None,
                    length: None,
                },
            ])
            .pipe_stops(vec![
                crate::PipeStopGroup {
                    name: "BASSE".into(),
                    stops: vec![],
                },
                crate::PipeStopGroup {
                    name: "ACCOMPAGNEMENT".into(),
                    stops: vec![],
                },
                crate::PipeStopGroup {
                    name: "CHANT".into(),
                    stops: vec![],
                },
            ])
            .build()
            .expect("scale");
        let book = Book::new(scale, "order");
        let score = staff_score(&book);
        let names: Vec<&str> = score
            .staves
            .iter()
            .map(|staff| staff.name.as_str())
            .collect();
        assert_eq!(names, ["CHANT", "ACCOMPAGNEMENT", "BASSE", "Percussion"]);
    }
}
