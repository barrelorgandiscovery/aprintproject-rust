//! Chord symbols, and their notes on the tracks of a scale.
//!
//! An organ plays the notes it has pipes for. [`voice_chords`] turns symbols
//! such as `Dm7` or `G13` into tracks of the open scale, keeps the notes that
//! say what the chord is when it cannot keep them all, and names what it left
//! out.

use thiserror::Error;

use crate::midi::MidiCode;
use crate::music::{pitch_class_name, Spelling};
use crate::scale::{Scale, TrackDef};

/// Notes of the chord group sounding at once, at most.
pub const MAX_VOICES: usize = 6;

/// Octaves tried for one tone. Real groups have two or three.
const MAX_OCTAVES: usize = 4;

/// Below this note a close interval growls.
const LOW_CLOSE_MIDI: MidiCode = 53;

/// A chord symbol this crate cannot read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ChordError {
    #[error("chord symbol is empty")]
    Empty,
    #[error("chord {0} does not start with a note from A to G")]
    Root(String),
    #[error("chord {symbol} has an unknown quality '{quality}'")]
    Quality { symbol: String, quality: String },
    #[error("chord {0} has an unknown bass after the slash")]
    Bass(String),
}

/// A chord read from its symbol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChordSymbol {
    pub text: String,
    /// Pitch class of the root, 0 for C.
    pub root: u8,
    /// Semitones above the root, 14 for a ninth.
    pub tones: Vec<u8>,
    /// Pitch class of the bass: the note after the slash, otherwise the root.
    pub bass: u8,
    spelling: Spelling,
}

impl ChordSymbol {
    fn class(&self, tone: u8) -> u8 {
        (self.root + tone) % 12
    }

    fn name(&self, class: u8) -> String {
        pitch_class_name(class, self.spelling).to_string()
    }
}

/// Qualities and their tones. The first name is the usual one.
const QUALITIES: &[(&[&str], &[u8])] = &[
    (&["", "maj", "M"], &[0, 4, 7]),
    (&["m", "min", "mi", "-"], &[0, 3, 7]),
    (&["5"], &[0, 7]),
    (&["6", "maj6", "M6"], &[0, 4, 7, 9]),
    (&["m6", "min6", "-6"], &[0, 3, 7, 9]),
    (&["69", "6/9"], &[0, 4, 7, 9, 14]),
    (&["7", "dom7"], &[0, 4, 7, 10]),
    (&["maj7", "M7", "ma7", "j7"], &[0, 4, 7, 11]),
    (&["m7", "min7", "mi7", "-7"], &[0, 3, 7, 10]),
    (&["mM7", "mmaj7", "m(maj7)", "-maj7"], &[0, 3, 7, 11]),
    (&["dim", "o"], &[0, 3, 6]),
    (&["dim7", "o7"], &[0, 3, 6, 9]),
    (&["m7b5", "min7b5", "-7b5", "m7(b5)"], &[0, 3, 6, 10]),
    (&["aug", "+", "#5"], &[0, 4, 8]),
    (&["7#5", "+7", "aug7", "7(#5)"], &[0, 4, 8, 10]),
    (&["7b5", "7(b5)"], &[0, 4, 6, 10]),
    (&["9"], &[0, 4, 7, 10, 14]),
    (&["maj9", "M9"], &[0, 4, 7, 11, 14]),
    (&["m9", "min9", "-9"], &[0, 3, 7, 10, 14]),
    (&["add9", "(add9)"], &[0, 4, 7, 14]),
    (&["madd9", "m(add9)"], &[0, 3, 7, 14]),
    (&["7b9", "7(b9)"], &[0, 4, 7, 10, 13]),
    (&["7#9", "7(#9)"], &[0, 4, 7, 10, 15]),
    (&["7#11", "7(#11)"], &[0, 4, 7, 10, 18]),
    (&["11"], &[0, 7, 10, 14, 17]),
    (&["m11", "min11", "-11"], &[0, 3, 7, 10, 14, 17]),
    (&["13"], &[0, 4, 7, 10, 14, 21]),
    (&["7b13", "7(b13)"], &[0, 4, 7, 10, 20]),
    (&["sus2"], &[0, 2, 7]),
    (&["sus4", "sus"], &[0, 5, 7]),
    (&["7sus4", "7sus"], &[0, 5, 7, 10]),
];

/// Reads a symbol: a note, a quality, and an optional bass, as in `Bbm7/F`.
pub fn parse_chord(text: &str) -> Result<ChordSymbol, ChordError> {
    let plain: String = text
        .trim()
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .map(|ch| match ch {
            '♭' => 'b',
            '♯' => '#',
            '°' => 'o',
            '−' | '–' => '-',
            other => other,
        })
        .collect::<String>()
        .replace(['Δ', '△'], "maj7")
        .replace("maj77", "maj7")
        .replace("ø7", "m7b5")
        .replace('ø', "m7b5");
    if plain.is_empty() {
        return Err(ChordError::Empty);
    }
    let (root, rest) = read_note(&plain).ok_or_else(|| ChordError::Root(text.to_string()))?;
    let mut flats = plain[..plain.len() - rest.len()].contains('b');
    let (quality, bass) = match rest.rsplit_once('/') {
        // `6/9` is a quality, and `/F` is a bass.
        Some((quality, low)) if !low.starts_with('9') => {
            let (class, left) = read_note(low).ok_or_else(|| ChordError::Bass(text.to_string()))?;
            if !left.is_empty() {
                return Err(ChordError::Bass(text.to_string()));
            }
            flats |= low.contains('b');
            (quality, class)
        }
        _ => (rest, root),
    };
    let tones = QUALITIES
        .iter()
        .find(|(names, _)| names.contains(&quality))
        .map(|(_, tones)| tones.to_vec())
        .ok_or_else(|| ChordError::Quality {
            symbol: text.to_string(),
            quality: quality.to_string(),
        })?;
    let spelling = if flats {
        Spelling::Flats
    } else if plain[1..].starts_with('#') || is_sharp_chord(root, &tones) {
        Spelling::Sharps
    } else {
        Spelling::Mixed
    };
    Ok(ChordSymbol {
        text: text.trim().to_string(),
        root,
        tones,
        bass,
        spelling,
    })
}

/// Chords such as E or A7, whose third is written with a sharp.
fn is_sharp_chord(root: u8, tones: &[u8]) -> bool {
    tones.contains(&4) && matches!(root, 2 | 4 | 9 | 11)
}

/// Pitch class at the start of `text`, and what follows it.
fn read_note(text: &str) -> Option<(u8, &str)> {
    let letter = text.chars().next()?;
    let class: i32 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = &text[1..];
    if let Some(left) = rest.strip_prefix('#') {
        Some(((class + 1).rem_euclid(12) as u8, left))
    } else if let Some(left) = rest.strip_prefix('b') {
        Some(((class - 1).rem_euclid(12) as u8, left))
    } else {
        Some((class as u8, rest))
    }
}

/// One note of a voicing, on a track of the scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoicedNote {
    pub track: u16,
    pub midi: MidiCode,
}

/// Why a tone of the symbol does not sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Omission {
    /// The group has no pipe for this pitch class.
    NoPipe,
    /// The chord has more tones than the voices asked for.
    Voices,
}

/// A chord placed on the scale.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voicing {
    pub bass: Option<VoicedNote>,
    /// Name of the bass the symbol asks for, when another note replaces it.
    pub bass_replaced: Option<String>,
    /// Chord group, lowest note first.
    pub notes: Vec<VoicedNote>,
    pub omitted: Vec<(String, Omission)>,
}

/// What to voice on.
#[derive(Clone, Debug, Default)]
pub struct VoicingOptions {
    /// Group for the chord. By default the accompaniment, then the counter-melody.
    pub group: Option<String>,
    /// Group for the bass. By default the bass group.
    pub bass_group: Option<String>,
    /// Leave the bass out.
    pub no_bass: bool,
    /// Notes in the chord group. 3 by default.
    pub voices: Option<usize>,
}

/// Name of the bass group, when the scale has one.
pub fn bass_group_name(scale: &Scale) -> Option<String> {
    named_group(scale, &["BASSE", "BASS"])
}

/// Group that carries the chords: the accompaniment, then the counter-melody,
/// then a group that is not the bass.
pub fn chord_group_name(scale: &Scale) -> Option<String> {
    let bass = bass_group_name(scale);
    named_group(scale, &["ACCOMPAGNEMENT", "ACCOMPANIMENT", "CONTRECHAMP"]).or_else(|| {
        scale
            .profile()
            .group_names
            .into_iter()
            .find(|name| Some(name) != bass.as_ref())
    })
}

fn named_group(scale: &Scale, wanted: &[&str]) -> Option<String> {
    let names = scale.profile().group_names;
    wanted.iter().find_map(|want| {
        names
            .iter()
            .find(|name| name.eq_ignore_ascii_case(want))
            .cloned()
    })
}

/// Places each chord on the scale. Notes move as little as possible from one
/// chord to the next.
///
/// `ceilings` gives, for each chord, a note the chord should stay under: the
/// melody. It is a wish, because a small group may have no lower octave.
pub fn voice_chords(
    scale: &Scale,
    chords: &[ChordSymbol],
    ceilings: &[Option<MidiCode>],
    options: &VoicingOptions,
) -> Result<Vec<Voicing>, String> {
    let bass_group = match &options.bass_group {
        Some(name) => Some(known_group(scale, name)?),
        None => bass_group_name(scale),
    };
    let chord_group = match &options.group {
        Some(name) => Some(known_group(scale, name)?),
        None => chord_group_name(scale),
    };
    let mut pool = group_notes(scale, chord_group.as_deref());
    let mut low = match &bass_group {
        Some(name) => group_notes(scale, Some(name)),
        None => Vec::new(),
    };
    if low.is_empty() && !options.no_bass {
        // One group plays everything: its lowest octave is the bass.
        let top = pool.first().map_or(0, |note| note.midi.saturating_add(11));
        let upper: Vec<VoicedNote> = pool.iter().copied().filter(|n| n.midi > top).collect();
        if !upper.is_empty() {
            low = pool.iter().copied().filter(|n| n.midi <= top).collect();
            pool = upper;
        }
    }
    if options.no_bass {
        low.clear();
    }
    if pool.is_empty() {
        return Err("the scale has no note track for this chord".into());
    }
    let voices = options.voices.unwrap_or(3).clamp(1, MAX_VOICES);
    let centre = f64::from(pool[pool.len() / 2].midi);

    let mut voicings: Vec<Voicing> = Vec::with_capacity(chords.len());
    for (index, chord) in chords.iter().enumerate() {
        let before = voicings.last();
        let (bass, bass_replaced) = place_bass(chord, &low, before.and_then(|last| last.bass));
        let covered = bass.map(|note| note.midi % 12);
        let (kept, omitted) = choose_tones(chord, &pool, voices, covered);
        let ceiling = ceilings.get(index).copied().flatten();
        let previous = before.map(|last| last.notes.as_slice()).unwrap_or(&[]);
        voicings.push(Voicing {
            bass,
            bass_replaced,
            notes: place_notes(&kept, &pool, previous, ceiling, centre),
            omitted,
        });
    }
    Ok(voicings)
}

fn known_group(scale: &Scale, name: &str) -> Result<String, String> {
    named_group(scale, &[name]).ok_or_else(|| {
        let names = scale.profile().group_names;
        if names.is_empty() {
            format!("no group {name}: this scale has no groups")
        } else {
            format!("no group {name}. Groups: {}", names.join(", "))
        }
    })
}

/// Note tracks of a group, lowest first, one track per note. Every note track
/// when `group` is `None`.
fn group_notes(scale: &Scale, group: Option<&str>) -> Vec<VoicedNote> {
    let mut notes: Vec<VoicedNote> = scale
        .tracks()
        .iter()
        .enumerate()
        .filter_map(|(index, track)| match track {
            TrackDef::Note {
                midi,
                pipe_stop_group,
            } if group.is_none() || pipe_stop_group.as_deref() == group => Some(VoicedNote {
                track: u16::try_from(index).ok()?,
                midi: *midi,
            }),
            _ => None,
        })
        .collect();
    notes.sort_by_key(|note| (note.midi, note.track));
    notes.dedup_by_key(|note| note.midi);
    notes
}

/// The bass, or the fifth or the third of the chord when it has no pipe.
fn place_bass(
    chord: &ChordSymbol,
    low: &[VoicedNote],
    before: Option<VoicedNote>,
) -> (Option<VoicedNote>, Option<String>) {
    let mut wanted = vec![chord.bass, chord.root];
    for tone in [7u8, 6, 8, 4, 3] {
        if chord.tones.contains(&tone) {
            wanted.push(chord.class(tone));
        }
    }
    for class in wanted {
        let nearest = low
            .iter()
            .filter(|note| note.midi % 12 == class)
            .min_by_key(|note| match before {
                Some(last) => (note.midi.abs_diff(last.midi), note.midi),
                None => (0, note.midi),
            });
        if let Some(note) = nearest {
            let replaced = (class != chord.bass).then(|| chord.name(chord.bass));
            return (Some(*note), replaced);
        }
    }
    let missing = (!low.is_empty()).then(|| chord.name(chord.bass));
    (None, missing)
}

/// Tones to keep, most telling first: third and seventh, then the colour, then
/// the root, then the fifth. The root goes after the fifth of a triad only when
/// the bass already plays it and the chord has more tones than voices.
fn choose_tones(
    chord: &ChordSymbol,
    pool: &[VoicedNote],
    voices: usize,
    bass: Option<u8>,
) -> (Vec<u8>, Vec<(String, Omission)>) {
    let mut tones = chord.tones.clone();
    tones.sort_by_key(|tone| match tone {
        2..=5 => 0u8,
        10 | 11 => 1,
        // The altered fifth and the seventh of a diminished chord name it.
        6 | 8 => 2,
        9 => 2,
        13.. if chord.tones.last() == Some(tone) => 3,
        13.. => 4,
        0 if bass == Some(chord.root) && chord.tones.len() > voices => 7,
        0 => 5,
        _ => 6,
    });
    let mut kept = Vec::new();
    let mut omitted = Vec::new();
    for tone in tones {
        let class = chord.class(tone);
        if !pool.iter().any(|note| note.midi % 12 == class) {
            omitted.push((chord.name(class), Omission::NoPipe));
        } else if kept.len() < voices {
            kept.push(class);
        } else if bass != Some(class) {
            omitted.push((chord.name(class), Omission::Voices));
        }
    }
    (kept, omitted)
}

/// Tries the octaves of each tone and keeps the arrangement that costs least.
fn place_notes(
    classes: &[u8],
    pool: &[VoicedNote],
    previous: &[VoicedNote],
    ceiling: Option<MidiCode>,
    centre: f64,
) -> Vec<VoicedNote> {
    let choices: Vec<Vec<VoicedNote>> = classes
        .iter()
        .map(|class| {
            let mut found: Vec<VoicedNote> = pool
                .iter()
                .copied()
                .filter(|note| note.midi % 12 == *class)
                .collect();
            found.sort_by(|a, b| {
                let far = |note: &VoicedNote| (f64::from(note.midi) - centre).abs();
                far(a).total_cmp(&far(b))
            });
            found.truncate(MAX_OCTAVES);
            found
        })
        .collect();
    let mut best: Option<(f64, Vec<VoicedNote>)> = None;
    let total: usize = choices.iter().map(Vec::len).product();
    for mut number in 0..total {
        let mut notes: Vec<VoicedNote> = choices
            .iter()
            .map(|octaves| {
                let note = octaves[number % octaves.len()];
                number /= octaves.len();
                note
            })
            .collect();
        notes.sort_by_key(|note| note.midi);
        let cost = placement_cost(&notes, previous, ceiling, centre);
        if best.as_ref().is_none_or(|(low, _)| cost < *low) {
            best = Some((cost, notes));
        }
    }
    best.map(|(_, notes)| notes).unwrap_or_default()
}

fn placement_cost(
    notes: &[VoicedNote],
    previous: &[VoicedNote],
    ceiling: Option<MidiCode>,
    centre: f64,
) -> f64 {
    let (Some(first), Some(last)) = (notes.first(), notes.last()) else {
        return 0.0;
    };
    let mut cost = 0.0;
    if previous.is_empty() {
        let middle = notes.iter().map(|note| f64::from(note.midi)).sum::<f64>();
        cost += (middle / notes.len() as f64 - centre).abs();
    }
    for note in notes {
        let move_to = previous
            .iter()
            .map(|old| old.midi.abs_diff(note.midi))
            .min()
            .unwrap_or(0);
        cost += f64::from(move_to);
        if ceiling.is_some_and(|top| note.midi >= top) {
            cost += 40.0;
        }
    }
    let spread = f64::from(last.midi - first.midi);
    cost += (spread - 12.0).max(0.0) * 1.5;
    for pair in notes.windows(2) {
        let gap = pair[1].midi - pair[0].midi;
        if gap == 1 {
            cost += 4.0;
        }
        if gap < 3 && pair[0].midi < LOW_CLOSE_MIDI {
            cost += 8.0;
        }
    }
    cost
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Mm, PipeStopGroup, ScaleBuilder};

    fn note(midi: u8, group: &str) -> TrackDef {
        TrackDef::Note {
            midi,
            pipe_stop_group: (!group.is_empty()).then(|| group.to_string()),
        }
    }

    fn scale(tracks: Vec<TrackDef>, groups: &[&str]) -> Scale {
        ScaleBuilder::new("organ")
            .width(Mm(300.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(4.0))
            .speed_mm_s(60.0)
            .tracks(tracks)
            .pipe_stops(
                groups
                    .iter()
                    .map(|name| PipeStopGroup {
                        name: (*name).to_string(),
                        stops: Vec::new(),
                    })
                    .collect(),
            )
            .build()
            .expect("scale")
    }

    /// Bass C D F G A, no C#, D#, F#, G#; accompaniment 55 to 66 without G#.
    fn organ() -> Scale {
        let mut tracks = vec![TrackDef::RegisterReset {
            group: "CHANT".into(),
            length: None,
            delay: None,
        }];
        tracks.extend([48, 50, 53, 55, 57].map(|midi| note(midi, "BASSE")));
        tracks.extend(
            (55..=66)
                .filter(|midi| *midi != 56)
                .map(|midi| note(midi, "ACCOMPAGNEMENT")),
        );
        tracks.extend((67..=89).map(|midi| note(midi, "CHANT")));
        scale(tracks, &["BASSE", "ACCOMPAGNEMENT", "CHANT"])
    }

    fn voice(scale: &Scale, symbols: &[&str], options: &VoicingOptions) -> Vec<Voicing> {
        let chords: Vec<ChordSymbol> = symbols
            .iter()
            .map(|text| parse_chord(text).expect("symbol"))
            .collect();
        voice_chords(scale, &chords, &[], options).expect("voicing")
    }

    fn classes(voicing: &Voicing) -> Vec<u8> {
        let mut list: Vec<u8> = voicing.notes.iter().map(|note| note.midi % 12).collect();
        list.sort_unstable();
        list
    }

    #[test]
    fn symbols_give_their_tones() {
        for (text, root, tones) in [
            ("C", 0, vec![0, 4, 7]),
            ("Dm7", 2, vec![0, 3, 7, 10]),
            ("Bbmaj7", 10, vec![0, 4, 7, 11]),
            ("B♭Δ", 10, vec![0, 4, 7, 11]),
            ("F#ø", 6, vec![0, 3, 6, 10]),
            ("G13", 7, vec![0, 4, 7, 10, 14, 21]),
            ("C6/9", 0, vec![0, 4, 7, 9, 14]),
            ("E°7", 4, vec![0, 3, 6, 9]),
            ("Cb", 11, vec![0, 4, 7]),
        ] {
            let chord = parse_chord(text).expect(text);
            assert_eq!((chord.root, chord.tones), (root, tones), "{text}");
            assert_eq!(chord.bass, root, "{text}");
        }
        assert_eq!(parse_chord("Bbm7/F").expect("slash").bass, 5);
    }

    #[test]
    fn a_bad_symbol_says_what_is_wrong() {
        assert_eq!(parse_chord(" "), Err(ChordError::Empty));
        assert!(matches!(parse_chord("H7"), Err(ChordError::Root(_))));
        assert!(matches!(parse_chord("ré"), Err(ChordError::Root(_))));
        assert!(matches!(
            parse_chord("Cfoo"),
            Err(ChordError::Quality { .. })
        ));
        assert!(matches!(parse_chord("C/x"), Err(ChordError::Bass(_))));
    }

    #[test]
    fn a_two_five_one_moves_little_and_stays_on_the_group() {
        let organ = organ();
        let voicings = voice(&organ, &["Dm7", "G7", "C"], &VoicingOptions::default());
        for voicing in &voicings {
            assert_eq!(voicing.notes.len(), 3);
            for note in &voicing.notes {
                assert_eq!(
                    organ.tracks()[usize::from(note.track)],
                    self::note(note.midi, "ACCOMPAGNEMENT")
                );
            }
        }
        let bass: Vec<u8> = voicings
            .iter()
            .filter_map(|voicing| voicing.bass.map(|note| note.midi % 12))
            .collect();
        assert_eq!(bass, [2, 7, 0]);
        for pair in voicings.windows(2) {
            for (old, new) in pair[0].notes.iter().zip(&pair[1].notes) {
                // The accompaniment stops at 66, so the last G is below.
                assert!(old.midi.abs_diff(new.midi) <= 4, "{old:?} {new:?}");
            }
        }
    }

    #[test]
    fn the_third_and_the_seventh_come_first() {
        let options = VoicingOptions {
            voices: Some(2),
            ..VoicingOptions::default()
        };
        let voicing = &voice(&organ(), &["G7"], &options)[0];
        assert_eq!(classes(voicing), [5, 11]);
        assert_eq!(voicing.omitted, [("D".to_string(), Omission::Voices)]);
    }

    #[test]
    fn a_missing_pipe_is_named() {
        // The accompaniment has no G#, the third of E, and the bass has no E.
        let voicing = &voice(&organ(), &["E7"], &VoicingOptions::default())[0];
        assert!(voicing.omitted.contains(&("G#".into(), Omission::NoPipe)));
        assert_eq!(voicing.bass_replaced.as_deref(), Some("E"));
        assert_eq!(voicing.bass.map(|note| note.midi % 12), None);
    }

    #[test]
    fn the_fifth_replaces_a_bass_without_a_pipe() {
        let voicing = &voice(&organ(), &["Bb"], &VoicingOptions::default())[0];
        assert_eq!(voicing.bass.map(|note| note.midi), Some(53));
        assert_eq!(voicing.bass_replaced.as_deref(), Some("Bb"));
    }

    #[test]
    fn the_chord_stays_under_the_melody_when_it_can() {
        let chord = parse_chord("C").expect("symbol");
        let options = VoicingOptions {
            group: Some("chant".into()),
            ..VoicingOptions::default()
        };
        let voicings = voice_chords(&organ(), &[chord], &[Some(77)], &options).expect("voicing");
        assert!(voicings[0].notes.iter().all(|note| note.midi < 77));
    }

    #[test]
    fn a_scale_without_groups_keeps_its_low_octave_for_the_bass() {
        let street = scale((48..=86).map(|midi| note(midi, "")).collect(), &[]);
        let voicing = &voice(&street, &["Am"], &VoicingOptions::default())[0];
        assert_eq!(voicing.bass.map(|note| note.midi), Some(57));
        assert!(voicing.notes.iter().all(|note| note.midi > 59));
        assert_eq!(classes(voicing), [0, 4, 9]);
    }

    #[test]
    fn an_unknown_group_lists_the_groups() {
        let options = VoicingOptions {
            group: Some("FLUTE".into()),
            ..VoicingOptions::default()
        };
        let chord = parse_chord("C").expect("symbol");
        let error = voice_chords(&organ(), &[chord], &[], &options).expect_err("group");
        assert!(error.contains("ACCOMPAGNEMENT"), "{error}");
    }

    #[test]
    fn a_thirteenth_keeps_its_colour() {
        let options = VoicingOptions {
            voices: Some(3),
            ..VoicingOptions::default()
        };
        // Third B, seventh F, thirteenth E.
        assert_eq!(classes(&voice(&organ(), &["G13"], &options)[0]), [4, 5, 11]);
    }
}
