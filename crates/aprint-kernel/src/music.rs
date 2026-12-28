//! Musical reading of a book: bars, key, and the chord of each bar.
//!
//! A book stores its tempo and its time signature, and no key signature. The
//! key and the chords are estimates made from the holes. Each one keeps its
//! second candidate and the distance to it, so a caller can say when the
//! reading is not certain.

use crate::book::{Book, Event, HoleId};
use crate::midi::MidiCode;
use crate::scale::TrackDef;
use crate::staff::staff_score;
use crate::units::TimeUs;

/// Bars listed at most. A wrong tempo event could otherwise ask for millions.
const MAX_BARS: usize = 4_000;

/// One note counts for this long at most in the key, so a pedal does not decide it.
const KEY_NOTE_CAP_US: i64 = 2_000_000;

/// Attacks closer than this are one chord. Arrangers stagger them on purpose.
const SAME_ATTACK_US: i64 = 30_000;

const SHARP_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
const FLAT_NAMES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];
const MIXED_NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

/// Krumhansl and Kessler's ratings of the twelve notes in a major and a minor key.
const MAJOR_PROFILE: [f64; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR_PROFILE: [f64; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

/// Added to the keys whose tonic is the last bass note.
const FINAL_BASS_BONUS: f64 = 0.1;

/// Chords the reading looks for. The fuller names come from the arranger.
const READ_QUALITIES: [(&str, &[u8]); 6] = [
    ("", &[0, 4, 7]),
    ("m", &[0, 3, 7]),
    ("7", &[0, 4, 7, 10]),
    ("m7", &[0, 3, 7, 10]),
    ("dim", &[0, 3, 6]),
    ("dim7", &[0, 3, 6, 9]),
];

/// How the black keys are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spelling {
    Sharps,
    Flats,
    /// The usual chord names when no key decides: C#, Eb, F#, Ab, Bb.
    #[default]
    Mixed,
}

/// Name of a pitch class, 0 for C.
pub fn pitch_class_name(class: u8, spelling: Spelling) -> &'static str {
    let index = usize::from(class % 12);
    match spelling {
        Spelling::Sharps => SHARP_NAMES[index],
        Spelling::Flats => FLAT_NAMES[index],
        Spelling::Mixed => MIXED_NAMES[index],
    }
}

/// One sounding note: a hole on a note track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicNote {
    pub hole: HoleId,
    pub track: u16,
    pub midi: MidiCode,
    pub group: Option<String>,
    pub start: i64,
    pub end: i64,
}

/// Notes of the book, by start then pitch. Percussion and registers are left out.
pub fn music_notes(book: &Book) -> Vec<MusicNote> {
    let tracks = book.scale().tracks();
    let mut notes: Vec<MusicNote> = book
        .holes()
        .into_iter()
        .filter_map(|(id, hole)| match tracks.get(usize::from(hole.track.0)) {
            Some(TrackDef::Note {
                midi,
                pipe_stop_group,
            }) => Some(MusicNote {
                hole: id,
                track: hole.track.0,
                midi: *midi,
                group: pipe_stop_group.clone(),
                start: hole.start.0,
                end: hole.start.0.saturating_add(hole.length.0),
            }),
            _ => None,
        })
        .collect();
    notes.sort_by_key(|note| (note.start, note.midi, note.track));
    notes
}

/// One bar, from `start` to `end`. `number` counts from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    pub number: usize,
    pub start: i64,
    pub end: i64,
}

/// Tempo, time signature, and bars.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarReading {
    /// First crotchet of the book, in microseconds.
    pub crotchet_us: i64,
    /// False when the book has no tempo event and the crotchet is a guess.
    pub tempo_stored: bool,
    pub numerator: u8,
    pub denominator: u8,
    /// False when the book has no time signature and 4/4 is assumed.
    pub meter_stored: bool,
    pub bars: Vec<Bar>,
}

/// Lays bars from the first beat to the last hole.
///
/// A time signature starts a bar where it stands. A tempo change inside a bar
/// changes the length of the rest of that bar.
pub fn read_bars(book: &Book) -> BarReading {
    let mut tempos: Vec<(i64, i64)> = Vec::new();
    let mut meters: Vec<(i64, u8, u8)> = Vec::new();
    for (_, time, event) in book.events() {
        match event {
            Event::Tempo { crotchet } if crotchet.0 > 0 => tempos.push((time.0, crotchet.0)),
            Event::Signature {
                numerator,
                denominator,
            } if numerator > 0 && denominator > 0 => meters.push((time.0, numerator, denominator)),
            _ => {}
        }
    }
    let tempo_stored = !tempos.is_empty();
    let meter_stored = !meters.is_empty();
    let crotchet_us = match tempos.first() {
        Some((_, crotchet)) => *crotchet,
        None => staff_score(book).crotchet_us.max(1),
    };
    let (_, numerator, denominator) = meters.first().copied().unwrap_or((0, 4, 4));

    let length = book.length_us().0;
    let snap = crotchet_us / 8;
    let mut bars = Vec::new();
    let mut start = first_bar_start(book, meters.first().map(|(time, _, _)| *time), &tempos);
    while start < length && bars.len() < MAX_BARS {
        let (_, num, den) = meters
            .iter()
            .rev()
            .find(|(time, _, _)| *time <= start.saturating_add(snap))
            .copied()
            .unwrap_or((0, numerator, denominator));
        let crotchets = f64::from(num) * 4.0 / f64::from(den);
        let mut end = advance(&tempos, crotchet_us, start, crotchets);
        if let Some((change, _, _)) = meters
            .iter()
            .find(|(time, _, _)| *time > start.saturating_add(snap) && *time < end)
        {
            end = *change;
        }
        let end = end.max(start + 1);
        bars.push(Bar {
            number: bars.len() + 1,
            start,
            end,
        });
        start = end;
    }
    BarReading {
        crotchet_us,
        tempo_stored,
        numerator,
        denominator,
        meter_stored,
        bars,
    }
}

/// Where the first bar starts. An import leaves room for the registers before
/// the music, and moves the time signature with it. Without any event the first
/// note is the first beat.
fn first_bar_start(book: &Book, meter: Option<i64>, tempos: &[(i64, i64)]) -> i64 {
    let tracks = book.scale().tracks();
    let first_note = book
        .holes()
        .iter()
        .filter(|(_, hole)| {
            matches!(
                tracks.get(usize::from(hole.track.0)),
                Some(TrackDef::Note { .. } | TrackDef::Percussion { .. })
            )
        })
        .map(|(_, hole)| hole.start.0)
        .min()
        .unwrap_or(0);
    let origin = meter
        .or_else(|| tempos.first().map(|(time, _)| *time))
        .unwrap_or(first_note);
    if origin <= first_note {
        origin.max(0)
    } else {
        0
    }
}

/// Time reached `crotchets` after `start`, through the tempo changes on the way.
fn advance(tempos: &[(i64, i64)], first: i64, start: i64, crotchets: f64) -> i64 {
    let mut at = start as f64;
    let mut left = crotchets;
    let mut current = tempos
        .iter()
        .rev()
        .find(|(time, _)| *time <= start)
        .map_or(first, |(_, crotchet)| *crotchet);
    for (time, crotchet) in tempos.iter().filter(|(time, _)| *time > start) {
        let until = (*time as f64 - at) / current as f64;
        if until >= left {
            break;
        }
        left -= until;
        at = *time as f64;
        current = *crotchet;
    }
    (at + left * current as f64).round() as i64
}

/// A major or minor key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    /// Pitch class of the tonic, 0 for C.
    pub tonic: u8,
    pub minor: bool,
}

impl Key {
    /// How this key is usually written.
    pub fn spelling(self) -> Spelling {
        let major = if self.minor {
            (self.tonic + 3) % 12
        } else {
            self.tonic % 12
        };
        match major {
            1 | 3 | 5 | 8 | 10 => Spelling::Flats,
            0 if !self.minor => Spelling::Mixed,
            _ => Spelling::Sharps,
        }
    }

    /// For example `D major` or `Bb minor`.
    pub fn name(self) -> String {
        let mode = if self.minor { "minor" } else { "major" };
        format!("{} {mode}", pitch_class_name(self.tonic, self.spelling()))
    }
}

/// The likely key, the next one, and how far apart they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyReading {
    pub key: Key,
    pub second: Key,
    /// 0 when both candidates fit as well. Under about 0.1 the choice is weak.
    pub margin: f64,
}

/// Estimates the key from how long each note sounds. `None` without notes.
pub fn read_key(notes: &[MusicNote]) -> Option<KeyReading> {
    let mut weight = [0.0f64; 12];
    for note in notes {
        let length = (note.end - note.start).clamp(0, KEY_NOTE_CAP_US);
        weight[usize::from(note.midi % 12)] += length as f64;
    }
    if weight.iter().sum::<f64>() <= 0.0 {
        return None;
    }
    let last_bass = final_bass(notes);
    let mut ranked: Vec<(f64, Key)> = Vec::with_capacity(24);
    for tonic in 0..12u8 {
        for minor in [false, true] {
            let profile = if minor {
                &MINOR_PROFILE
            } else {
                &MAJOR_PROFILE
            };
            let mut score = correlation(&weight, profile, usize::from(tonic));
            if last_bass == Some(tonic) {
                score += FINAL_BASS_BONUS;
            }
            ranked.push((score, Key { tonic, minor }));
        }
    }
    ranked.sort_by(|left, right| right.0.total_cmp(&left.0));
    Some(KeyReading {
        key: ranked[0].1,
        second: ranked[1].1,
        margin: ranked[0].0 - ranked[1].0,
    })
}

/// Pitch class of the lowest note among those that end the piece.
fn final_bass(notes: &[MusicNote]) -> Option<u8> {
    let end = notes.iter().map(|note| note.end).max()?;
    notes
        .iter()
        .filter(|note| end - note.end <= 250_000)
        .map(|note| note.midi)
        .min()
        .map(|midi| midi % 12)
}

fn correlation(weight: &[f64; 12], profile: &[f64; 12], tonic: usize) -> f64 {
    let mean_weight = weight.iter().sum::<f64>() / 12.0;
    let mean_profile = profile.iter().sum::<f64>() / 12.0;
    let (mut both, mut left, mut right) = (0.0, 0.0, 0.0);
    for (step, rating) in profile.iter().enumerate() {
        let a = weight[(tonic + step) % 12] - mean_weight;
        let b = rating - mean_profile;
        both += a * b;
        left += a * a;
        right += b * b;
    }
    let size = (left * right).sqrt();
    if size > 0.0 {
        both / size
    } else {
        0.0
    }
}

/// A root and a chord quality such as `m7`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadChord {
    pub root: u8,
    pub quality: &'static str,
}

impl ReadChord {
    /// For example `Dm7`.
    pub fn name(self, spelling: Spelling) -> String {
        format!("{}{}", pitch_class_name(self.root, spelling), self.quality)
    }
}

/// One pitch, or two a step or a tritone apart, are a melody and not a chord.
fn can_name_a_chord(weight: &[f64; 12]) -> bool {
    let heard: Vec<usize> = (0..12).filter(|class| weight[*class] > 0.0).collect();
    match heard[..] {
        [] | [_] => false,
        [low, high] => {
            let apart = high - low;
            (3..=5).contains(&apart.min(12 - apart))
        }
        _ => true,
    }
}

/// The chord heard between two times.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChordReading {
    pub start: i64,
    pub end: i64,
    pub chord: ReadChord,
    /// The next candidate.
    pub second: ReadChord,
    /// 0 when both candidates fit as well.
    pub margin: f64,
    /// Lowest note that sounds in the window.
    pub bass: MidiCode,
    fit: f64,
}

/// Chord between `start` and `end`. `None` when fewer than two pitch classes sound.
pub fn read_chord(notes: &[MusicNote], start: i64, end: i64) -> Option<ChordReading> {
    let mut weight = [0.0f64; 12];
    let mut bass: Option<MidiCode> = None;
    for note in notes {
        let heard = note.end.min(end) - note.start.max(start);
        // A tail held over from the bar before does not name this bar.
        if heard <= SAME_ATTACK_US.min((end - start) / 8) {
            continue;
        }
        weight[usize::from(note.midi % 12)] += heard as f64;
        bass = Some(bass.map_or(note.midi, |low| low.min(note.midi)));
    }
    let bass = bass?;
    let total: f64 = weight.iter().sum();
    if !can_name_a_chord(&weight) {
        return None;
    }
    let mut ranked: Vec<(f64, ReadChord)> = Vec::with_capacity(72);
    for root in 0..12u8 {
        for (quality, tones) in READ_QUALITIES {
            let mut inside = 0.0;
            let mut missing = 0.0;
            for tone in tones {
                let value = weight[usize::from((root + tone) % 12)];
                inside += value;
                if value <= 0.0 {
                    missing += 1.0;
                }
            }
            let mut fit =
                (2.0 * inside - total) / total - 0.12 * missing - 0.03 * tones.len() as f64;
            if bass % 12 == root {
                fit += 0.08;
            }
            ranked.push((fit, ReadChord { root, quality }));
        }
    }
    ranked.sort_by(|left, right| right.0.total_cmp(&left.0));
    Some(ChordReading {
        start,
        end,
        chord: ranked[0].1,
        second: ranked[1].1,
        margin: ranked[0].0 - ranked[1].0,
        bass,
        fit: ranked[0].0,
    })
}

/// Chords of one bar: one, or two when each half clearly has its own.
pub fn read_bar_chords(notes: &[MusicNote], bar: Bar) -> Vec<ChordReading> {
    let whole = read_chord(notes, bar.start, bar.end);
    let middle = bar.start + (bar.end - bar.start) / 2;
    let halves = (
        read_chord(notes, bar.start, middle),
        read_chord(notes, middle, bar.end),
    );
    if let (Some(first), Some(second)) = halves {
        let better = whole.is_none_or(|whole| (first.fit + second.fit) / 2.0 > whole.fit + 0.15);
        if first.chord != second.chord && better {
            return vec![first, second];
        }
    }
    whole.into_iter().collect()
}

/// The upper line: the highest note of each attack, unless a higher one still sounds.
pub fn upper_line(notes: &[MusicNote]) -> Vec<&MusicNote> {
    let mut line: Vec<&MusicNote> = Vec::new();
    for note in notes {
        match line.last() {
            Some(last) if note.start - last.start <= SAME_ATTACK_US => {
                if note.midi > last.midi {
                    line.pop();
                    line.push(note);
                }
            }
            Some(last) if last.end > note.start + SAME_ATTACK_US && last.midi > note.midi => {}
            _ => line.push(note),
        }
    }
    line
}

/// Length of the first bar, or four crotchets for an empty book.
pub fn first_bar_us(reading: &BarReading) -> TimeUs {
    let crotchets = f64::from(reading.numerator) * 4.0 / f64::from(reading.denominator);
    TimeUs((reading.crotchet_us as f64 * crotchets).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Hole, Mm, ScaleBuilder, TrackIndex};

    /// One track per semitone from C 36 to B 83.
    fn piano(notes: &[(u8, i64, i64)]) -> Book {
        let tracks = (36..84u8)
            .map(|midi| TrackDef::Note {
                midi,
                pipe_stop_group: None,
            })
            .collect();
        let scale = ScaleBuilder::new("piano")
            .width(Mm(300.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(4.0))
            .speed_mm_s(60.0)
            .tracks(tracks)
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "tune");
        for (midi, start, length) in notes {
            book.add_hole(Hole::new(
                TrackIndex(u16::from(midi - 36)),
                TimeUs(*start),
                TimeUs(*length),
            ))
            .expect("hole");
        }
        book
    }

    fn tempo(book: &mut Book, at: i64, crotchet: i64) {
        book.add_event(
            TimeUs(at),
            Event::Tempo {
                crotchet: TimeUs(crotchet),
            },
        );
    }

    fn meter(book: &mut Book, at: i64, numerator: u8, denominator: u8) {
        book.add_event(
            TimeUs(at),
            Event::Signature {
                numerator,
                denominator,
            },
        );
    }

    #[test]
    fn six_eight_bars_last_three_crotchets() {
        let mut book = piano(&[(60, 0, 3_000_000)]);
        tempo(&mut book, 0, 500_000);
        meter(&mut book, 0, 6, 8);
        let reading = read_bars(&book);
        assert!(reading.tempo_stored && reading.meter_stored);
        assert_eq!(reading.bars.len(), 2);
        assert_eq!(reading.bars[1].start, 1_500_000);
        assert_eq!(first_bar_us(&reading), TimeUs(1_500_000));
    }

    #[test]
    fn a_tempo_change_inside_a_bar_moves_the_next_bar() {
        let mut book = piano(&[(60, 0, 5_000_000)]);
        tempo(&mut book, 0, 500_000);
        tempo(&mut book, 1_000_000, 1_000_000);
        meter(&mut book, 0, 4, 4);
        let reading = read_bars(&book);
        assert_eq!(reading.bars[0].end, 3_000_000);
    }

    #[test]
    fn a_new_time_signature_starts_a_bar() {
        let mut book = piano(&[(60, 0, 6_000_000)]);
        tempo(&mut book, 0, 500_000);
        meter(&mut book, 0, 4, 4);
        meter(&mut book, 3_000_000, 3, 4);
        let starts: Vec<i64> = read_bars(&book).bars.iter().map(|bar| bar.start).collect();
        assert_eq!(starts, [0, 2_000_000, 3_000_000, 4_500_000]);
    }

    #[test]
    fn a_book_without_events_says_that_the_tempo_is_a_guess() {
        let reading = read_bars(&piano(&[(60, 0, 500_000)]));
        assert!(!reading.tempo_stored);
        assert!(!reading.meter_stored);
        assert_eq!((reading.numerator, reading.denominator), (4, 4));
        assert!(!reading.bars.is_empty());
    }

    #[test]
    fn the_first_bar_starts_with_the_music() {
        let mut book = piano(&[(60, 133_333, 2_000_000)]);
        assert_eq!(read_bars(&book).bars[0].start, 133_333);
        tempo(&mut book, 0, 500_000);
        meter(&mut book, 133_333, 4, 4);
        assert_eq!(read_bars(&book).bars[0].start, 133_333);
        // An upbeat before the first time signature keeps its own bar.
        book.add_hole(Hole::new(TrackIndex(20), TimeUs(0), TimeUs(100_000)))
            .expect("hole");
        assert_eq!(read_bars(&book).bars[0].start, 0);
        assert_eq!(read_bars(&book).bars[1].start, 133_333);
    }

    #[test]
    fn a_tiny_crotchet_does_not_fill_the_memory() {
        let mut book = piano(&[(60, 0, 60_000_000)]);
        tempo(&mut book, 0, 1);
        assert_eq!(read_bars(&book).bars.len(), MAX_BARS);
    }

    #[test]
    fn a_cadence_gives_its_key() {
        let mut notes = Vec::new();
        for (index, chord) in [[50, 57, 66], [43, 59, 62], [45, 61, 64], [50, 57, 66]]
            .iter()
            .enumerate()
        {
            for midi in chord {
                notes.push((*midi, index as i64 * 1_000_000, 900_000));
            }
        }
        let reading = read_key(&music_notes(&piano(&notes))).expect("key");
        assert_eq!(reading.key.name(), "D major");
        assert!(reading.margin > 0.0);
        assert!(read_key(&[]).is_none());
    }

    #[test]
    fn flat_keys_are_named_with_flats() {
        let key = Key {
            tonic: 10,
            minor: false,
        };
        assert_eq!(key.name(), "Bb major");
        let relative = Key {
            tonic: 7,
            minor: true,
        };
        assert_eq!(relative.spelling(), Spelling::Flats);
        assert_eq!(
            Key {
                tonic: 6,
                minor: true
            }
            .name(),
            "F# minor"
        );
    }

    #[test]
    fn a_dominant_seventh_is_read_with_its_bass() {
        let notes = music_notes(&piano(&[
            (43, 0, 1_000_000),
            (59, 0, 1_000_000),
            (62, 0, 1_000_000),
            (65, 0, 1_000_000),
        ]));
        let reading = read_chord(&notes, 0, 1_000_000).expect("chord");
        assert_eq!(reading.chord.name(Spelling::Mixed), "G7");
        assert_eq!(reading.bass, 43);
        assert!(reading.margin > 0.05);
    }

    #[test]
    fn a_bar_with_two_chords_is_read_in_halves() {
        let notes = music_notes(&piano(&[
            (48, 0, 1_000_000),
            (64, 0, 1_000_000),
            (67, 0, 1_000_000),
            (43, 1_000_000, 1_000_000),
            (59, 1_000_000, 1_000_000),
            (62, 1_000_000, 1_000_000),
        ]));
        let bar = Bar {
            number: 1,
            start: 0,
            end: 2_000_000,
        };
        let names: Vec<String> = read_bar_chords(&notes, bar)
            .iter()
            .map(|reading| reading.chord.name(Spelling::Mixed))
            .collect();
        assert_eq!(names, ["C", "G"]);
    }

    #[test]
    fn one_held_note_is_not_a_chord() {
        let notes = music_notes(&piano(&[(60, 0, 1_000_000)]));
        assert!(read_chord(&notes, 0, 1_000_000).is_none());
    }

    #[test]
    fn the_upper_line_skips_an_accompaniment_under_a_held_note() {
        let book = piano(&[
            (76, 0, 1_500_000),
            (48, 0, 400_000),
            (64, 500_000, 400_000),
            (67, 1_000_000, 400_000),
            (74, 1_500_000, 500_000),
        ]);
        let notes = music_notes(&book);
        let line: Vec<u8> = upper_line(&notes).iter().map(|note| note.midi).collect();
        assert_eq!(line, [76, 74]);
    }

    #[test]
    fn a_lone_melody_step_is_not_a_chord() {
        let line = |second: u8| {
            [(72, 0), (second, 500_000)].map(|(midi, start)| MusicNote {
                hole: HoleId(0),
                track: 0,
                group: None,
                midi,
                start,
                end: start + 500_000,
            })
        };
        assert!(read_chord(&line(71), 0, 1_000_000).is_none());
        assert!(read_chord(&line(70), 0, 1_000_000).is_none());
        assert!(read_chord(&line(76), 0, 1_000_000).is_some());
        assert!(read_chord(&line(67), 0, 1_000_000).is_some());
    }
}
