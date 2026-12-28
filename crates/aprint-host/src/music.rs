//! Musical answers for an agent: the reading of a book, and chords on its scale.
//!
//! Both read the book and write nothing. The studio and the in-memory session
//! share them, so an agent sees one format.

use std::collections::BTreeMap;

use aprint_kernel::{
    bass_group_name, chord_group_name, first_bar_us, midi_label, music_notes, parse_chord,
    pitch_class_name, read_bar_chords, read_bars, read_key, upper_line, voice_chords, Bar,
    BarReading, Book, ChordSymbol, Hole, Mm, MusicNote, Omission, Spelling, TimeUs, TrackDef,
    TrackIndex, VoicedNote, VoicingOptions,
};
use serde_json::{json, Map, Value};

/// Bars listed in one answer.
const LISTED_BARS: usize = 160;

/// Notes listed in one answer.
const LISTED_NOTES: usize = 300;

/// Chords voiced in one call.
const MOST_CHORDS: usize = 64;

/// Two chords closer than this are both worth telling the person.
const CLOSE: f64 = 0.05;

/// The same for two keys. The key counts more notes, so it separates better.
const CLOSE_KEYS: f64 = 0.1;

/// Paper left between two chords when the scale gives no minimum.
const DEFAULT_GAP: Mm = Mm(3.0);

/// Tempo, time signature, key, and the chord of each bar.
///
/// `args.start_us` and `args.end_us` limit the bars. With a limit, the answer
/// also lists the notes of that part by group, and its upper line.
pub fn music_json(book: &Book, args: &Value) -> Value {
    let notes = music_notes(book);
    let reading = read_bars(book);
    let key = read_key(&notes);
    let spelling = key.map_or(Spelling::Mixed, |reading| reading.key.spelling());
    let start = args.get("start_us").and_then(Value::as_i64);
    let end = args.get("end_us").and_then(Value::as_i64);
    let from = start.unwrap_or(0);
    let to = end.unwrap_or(i64::MAX);

    let mut bars = reading
        .bars
        .iter()
        .filter(|bar| bar.start < to && bar.end > from);
    let mut chords = Vec::new();
    for bar in bars.by_ref().take(LISTED_BARS) {
        chords.extend(bar_rows(&notes, *bar, spelling));
    }
    let mut body = json!({
        "tempo": {
            "crotchet_us": reading.crotchet_us,
            "crotchets_per_minute": (60_000_000.0 / reading.crotchet_us as f64).round(),
            "source": if reading.tempo_stored { "book" } else { "assumed" },
        },
        "meter": {
            "text": format!("{}/{}", reading.numerator, reading.denominator),
            "source": if reading.meter_stored { "book" } else { "assumed" },
        },
        "bar_count": reading.bars.len(),
        "key": key.map(|reading| json!({
            "name": reading.key.name(),
            "second": reading.second.name(),
            "margin": hundredths(reading.margin),
            "certain": reading.margin >= CLOSE_KEYS,
            "source": "estimate",
        })),
        "chords": chords,
    });
    let Some(object) = body.as_object_mut() else {
        return body;
    };
    if let Some(next) = bars.next() {
        object.insert("next_start_us".into(), json!(next.start));
    }
    if start.is_some() || end.is_some() {
        add_notes(object, book, &notes, from, to);
    }
    body
}

fn bar_rows(notes: &[MusicNote], bar: Bar, spelling: Spelling) -> Vec<Value> {
    let near: Vec<MusicNote> = notes
        .iter()
        .filter(|note| note.start < bar.end && note.end > bar.start)
        .cloned()
        .collect();
    let readings = read_bar_chords(&near, bar);
    if readings.is_empty() {
        return vec![json!({
            "bar": bar.number, "start_us": bar.start, "end_us": bar.end, "chord": null,
        })];
    }
    readings
        .iter()
        .map(|reading| {
            let mut row = json!({
                "bar": bar.number,
                "start_us": reading.start,
                "end_us": reading.end,
                "chord": reading.chord.name(spelling),
                "bass": pitch_class_name(reading.bass % 12, spelling),
            });
            if reading.margin < CLOSE {
                row["or"] = json!(reading.second.name(spelling));
            }
            row
        })
        .collect()
}

/// Notes by group, in time order, then the registers and the upper line.
fn add_notes(
    object: &mut Map<String, Value>,
    book: &Book,
    notes: &[MusicNote],
    from: i64,
    to: i64,
) {
    let heard: Vec<MusicNote> = notes
        .iter()
        .filter(|note| note.start < to && note.end > from)
        .cloned()
        .collect();
    let mut groups: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for note in heard.iter().take(LISTED_NOTES) {
        groups
            .entry(note.group.clone().unwrap_or_else(|| "no group".into()))
            .or_default()
            .push(json!([
                note.hole.0,
                note.track,
                note.midi,
                note.start,
                note.end - note.start
            ]));
    }
    let line: Vec<Value> = upper_line(&heard)
        .into_iter()
        .take(LISTED_NOTES)
        .map(|note| json!([note.start, note.end - note.start, note.midi]))
        .collect();
    object.insert(
        "note_columns".into(),
        json!(["id", "track", "midi", "start_us", "length_us"]),
    );
    object.insert("notes".into(), json!(groups));
    object.insert(
        "upper_line_columns".into(),
        json!(["start_us", "length_us", "midi"]),
    );
    object.insert("upper_line".into(), Value::Array(line));
    if let Some(next) = heard.get(LISTED_NOTES) {
        object.insert("next_start_us".into(), json!(next.start));
    }

    let mut drums = Vec::new();
    let mut registers = Vec::new();
    let mut holes = book.holes();
    holes.retain(|(_, hole)| hole.start.0 < to && hole.start.0 + hole.length.0 > from);
    holes.sort_by_key(|(id, hole)| (hole.start, hole.track, *id));
    for (id, hole) in holes {
        match book.scale().tracks().get(usize::from(hole.track.0)) {
            Some(TrackDef::Percussion { midi, .. }) => drums.push(json!([
                id.0,
                hole.track.0,
                midi,
                hole.start.0,
                hole.length.0
            ])),
            Some(TrackDef::RegisterStart { group, stop, .. }) => {
                registers.push(json!([hole.start.0, format!("open {group} {stop}")]));
            }
            Some(TrackDef::RegisterReset { group, .. }) => {
                registers.push(json!([hole.start.0, format!("reset {group}")]));
            }
            _ => {}
        }
    }
    drums.truncate(LISTED_NOTES);
    registers.truncate(LISTED_NOTES);
    object.insert("percussion".into(), Value::Array(drums));
    object.insert("registers".into(), Value::Array(registers));
}

fn hundredths(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// One chord asked for, with its place in the book.
struct Asked {
    symbol: ChordSymbol,
    start: i64,
    length: i64,
    melody: Option<u8>,
}

/// Chords placed on the scale, and the holes they need.
pub struct VoicedChords {
    pub body: Value,
    /// Holes to add to the book: the tracks that already sound are left out.
    pub holes: Vec<Hole>,
    /// Every hole of the chords, to hear them without the book.
    pub full: Vec<Hole>,
}

/// Puts `args.chords` on the tracks of the open scale. The book is not changed.
///
/// A chord is a symbol, or `{symbol, start_us, length_us, melody_midi}`. A chord
/// without a time follows the one before and lasts until the end of its bar.
pub fn chord_voicing(book: &Book, args: &Value) -> Result<VoicedChords, String> {
    let options = VoicingOptions {
        group: text(args, "group"),
        bass_group: text(args, "bass_group"),
        no_bass: args.get("bass").and_then(Value::as_bool) == Some(false),
        voices: args
            .get("voices")
            .and_then(Value::as_u64)
            .map(|count| usize::try_from(count).unwrap_or(usize::MAX)),
    };
    let asked = asked_chords(book, args)?;
    let chord_group = options
        .group
        .clone()
        .or_else(|| chord_group_name(book.scale()));
    let bass_group = options
        .bass_group
        .clone()
        .or_else(|| bass_group_name(book.scale()));
    let melody: Vec<MusicNote> = music_notes(book)
        .into_iter()
        .filter(|note| !same_group(&note.group, &chord_group))
        .filter(|note| !same_group(&note.group, &bass_group))
        .collect();
    let line = upper_line(&melody);
    let ceilings: Vec<Option<u8>> = asked
        .iter()
        .map(|chord| {
            chord.melody.or_else(|| {
                line.iter()
                    .filter(|note| {
                        note.start < chord.start + chord.length && note.end > chord.start
                    })
                    .map(|note| note.midi)
                    .min()
            })
        })
        .collect();
    let symbols: Vec<ChordSymbol> = asked.iter().map(|chord| chord.symbol.clone()).collect();
    let voicings = voice_chords(book.scale(), &symbols, &ceilings, &options)?;

    let gap = book.scale().profile().min_gap.unwrap_or(DEFAULT_GAP);
    let gap_us = book.scale().mm_to_time(gap).0;
    let mut holes = Vec::new();
    let mut full = Vec::new();
    let mut busy = Vec::new();
    let mut rows = Vec::new();
    for (chord, voicing) in asked.iter().zip(&voicings) {
        // The gap lets a pipe repeated in the next chord speak again.
        let length = (chord.length - gap_us.min(chord.length / 4)).max(1);
        for note in voicing.bass.iter().chain(&voicing.notes) {
            let track = TrackIndex(note.track);
            // A hole that ends where the chord starts is not in the way.
            let inside = TimeUs((chord.length - 2).max(0));
            let taken = book.holes_intersecting(track, TimeUs(chord.start + 1), inside);
            let hole = Hole::new(track, TimeUs(chord.start), TimeUs(length));
            full.push(hole);
            if taken.is_empty() {
                holes.push(hole);
            } else {
                busy.extend(taken.into_iter().map(|id| id.0));
            }
        }
        let mut row = json!({
            "symbol": chord.symbol.text,
            "start_us": chord.start,
            "length_us": length,
            "bass": voicing.bass.map(note_json),
            "notes": voicing.notes.iter().copied().map(note_json).collect::<Vec<_>>(),
        });
        if let Some(name) = &voicing.bass_replaced {
            row["bass_without_pipe"] = json!(name);
        }
        if !voicing.omitted.is_empty() {
            row["left_out"] = voicing
                .omitted
                .iter()
                .map(|(name, why)| {
                    json!({ "note": name, "why": match why {
                        Omission::NoPipe => "no pipe in this group",
                        Omission::Voices => "more tones than voices",
                    }})
                })
                .collect();
        }
        rows.push(row);
    }
    busy.sort_unstable();
    busy.dedup();
    let body = json!({
        "changed": false,
        "group": chord_group,
        "bass_group": if options.no_bass { None } else { bass_group },
        "chords": rows,
        "gap_mm": gap.0,
        "holes": holes.iter().map(hole_json).collect::<Vec<_>>(),
        "already_sounding": busy,
    });
    Ok(VoicedChords { body, holes, full })
}

fn same_group(group: &Option<String>, name: &Option<String>) -> bool {
    match (group, name) {
        (Some(group), Some(name)) => group.eq_ignore_ascii_case(name),
        _ => false,
    }
}

fn note_json(note: VoicedNote) -> Value {
    json!({
        "track": note.track,
        "midi": note.midi,
        "name": midi_label(i32::from(note.midi)),
    })
}

fn hole_json(hole: &Hole) -> Value {
    json!({
        "track": hole.track.0,
        "start_us": hole.start.0,
        "length_us": hole.length.0,
    })
}

fn text(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn asked_chords(book: &Book, args: &Value) -> Result<Vec<Asked>, String> {
    let listed: Vec<Value> = match args.get("chords") {
        Some(Value::Array(rows)) => rows.clone(),
        Some(Value::String(line)) => line
            .split([' ', ',', '|'])
            .filter(|word| !word.is_empty())
            .map(|word| json!(word))
            .collect(),
        _ => Vec::new(),
    };
    if listed.is_empty() {
        return Err("chords is a list of symbols, for example [\"Dm7\", \"G7\", \"C\"]".into());
    }
    if listed.len() > MOST_CHORDS {
        return Err(format!("at most {MOST_CHORDS} chords in one call"));
    }
    let reading = read_bars(book);
    let mut at = args.get("start_us").and_then(Value::as_i64).unwrap_or(0);
    let mut asked = Vec::with_capacity(listed.len());
    for row in &listed {
        let symbol = row
            .as_str()
            .or_else(|| row.get("symbol").and_then(Value::as_str))
            .or_else(|| row.get("chord").and_then(Value::as_str))
            .ok_or("each chord needs a symbol")?;
        let symbol = parse_chord(symbol).map_err(|err| err.to_string())?;
        let start = row.get("start_us").and_then(Value::as_i64).unwrap_or(at);
        let length = row
            .get("length_us")
            .and_then(Value::as_i64)
            .unwrap_or_else(|| rest_of_bar(&reading, start));
        if start < 0 || length <= 0 {
            return Err(format!(
                "{}: start_us cannot be negative and length_us must be positive",
                symbol.text
            ));
        }
        at = start
            .checked_add(length)
            .ok_or_else(|| format!("{}: the time is too large", symbol.text))?;
        asked.push(Asked {
            symbol,
            start,
            length,
            melody: row
                .get("melody_midi")
                .and_then(Value::as_u64)
                .and_then(|midi| u8::try_from(midi).ok()),
        });
    }
    Ok(asked)
}

/// Time from `start` to the end of its bar. A whole bar after the last hole.
fn rest_of_bar(reading: &BarReading, start: i64) -> i64 {
    reading
        .bars
        .iter()
        .find(|bar| bar.start <= start && start < bar.end)
        .map(|bar| bar.end - start)
        .unwrap_or_else(|| first_bar_us(reading).0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::{Event, PipeStopGroup, ScaleBuilder};

    /// Bass C to B, accompaniment 55 to 66, melody 67 to 89, in 3/4 at 120.
    fn waltz() -> Book {
        let groups = [
            ("BASSE", 48..=59),
            ("ACCOMPAGNEMENT", 55..=66),
            ("CHANT", 67..=89),
        ];
        let tracks = groups
            .iter()
            .flat_map(|(name, range)| {
                range.clone().map(|midi| TrackDef::Note {
                    midi,
                    pipe_stop_group: Some((*name).to_string()),
                })
            })
            .collect();
        let scale = ScaleBuilder::new("organ")
            .width(Mm(300.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(4.0))
            .speed_mm_s(60.0)
            .tracks(tracks)
            .pipe_stops(
                groups
                    .iter()
                    .map(|(name, _)| PipeStopGroup {
                        name: (*name).to_string(),
                        stops: Vec::new(),
                    })
                    .collect(),
            )
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "waltz");
        book.add_event(
            TimeUs(0),
            Event::Tempo {
                crotchet: TimeUs(500_000),
            },
        );
        book.add_event(
            TimeUs(0),
            Event::Signature {
                numerator: 3,
                denominator: 4,
            },
        );
        // C E G in the bass and the accompaniment, then a melody G A.
        for (track, start, length) in [
            (0u16, 0, 400_000),
            (17, 500_000, 400_000),
            (21, 500_000, 400_000),
            (24, 0, 1_500_000),
            (26, 1_500_000, 1_500_000),
        ] {
            book.add_hole(Hole::new(TrackIndex(track), TimeUs(start), TimeUs(length)))
                .expect("hole");
        }
        book
    }

    #[test]
    fn a_summary_has_no_notes_and_a_range_has_them() {
        let book = waltz();
        let summary = music_json(&book, &json!({}));
        assert_eq!(summary["meter"]["text"], "3/4");
        assert_eq!(summary["meter"]["source"], "book");
        assert_eq!(summary["tempo"]["crotchets_per_minute"], 120.0);
        assert_eq!(summary["bar_count"], 2);
        assert_eq!(summary["chords"][0]["chord"], "C");
        assert!(summary.get("notes").is_none());

        let part = music_json(&book, &json!({ "start_us": 0, "end_us": 1_500_000 }));
        assert_eq!(part["chords"].as_array().map(Vec::len), Some(1));
        assert_eq!(
            part["notes"]["ACCOMPAGNEMENT"].as_array().map(Vec::len),
            Some(2)
        );
        assert_eq!(part["upper_line"], json!([[0, 1_500_000, 67]]));
    }

    #[test]
    fn a_long_part_says_where_to_continue() {
        let mut book = waltz();
        for index in 0..400i64 {
            book.add_hole(Hole::new(
                TrackIndex(30),
                TimeUs(3_000_000 + index * 200_000),
                TimeUs(100_000),
            ))
            .expect("hole");
        }
        let part = music_json(&book, &json!({ "start_us": 0 }));
        let next = part["next_start_us"].as_i64().expect("next");
        assert_eq!(next, 3_000_000 + (LISTED_NOTES as i64 - 5) * 200_000);
    }

    #[test]
    fn chords_follow_the_bars() {
        let voiced = chord_voicing(
            &waltz(),
            &json!({ "chords": "Dm7 G7", "start_us": 3_000_000 }),
        )
        .expect("voicing");
        let rows = voiced.body["chords"].as_array().expect("rows");
        assert_eq!(rows[1]["start_us"], 4_500_000);
        assert_eq!(voiced.holes.len(), 8);
        // 3 mm at 60 mm/s.
        assert_eq!(rows[0]["length_us"], 1_450_000);
        assert_eq!(voiced.body["changed"], false);
    }

    #[test]
    fn a_sounding_track_is_left_alone() {
        let voiced = chord_voicing(&waltz(), &json!({ "chords": ["C"] })).expect("voicing");
        assert!(voiced.holes.iter().all(|hole| hole.track != TrackIndex(0)));
        assert_eq!(voiced.full.len(), 4);
        assert!(!voiced.body["already_sounding"]
            .as_array()
            .expect("ids")
            .is_empty());
    }

    #[test]
    fn wrong_arguments_say_what_to_send() {
        let book = waltz();
        for (args, word) in [
            (json!({}), "list of symbols"),
            (json!({ "chords": ["X"] }), "A to G"),
            (json!({ "chords": [{ "start_us": 0 }] }), "symbol"),
            (
                json!({ "chords": [{ "symbol": "C", "length_us": 0 }] }),
                "positive",
            ),
            (
                json!({ "chords": ["C"], "group": "FLUTE" }),
                "ACCOMPAGNEMENT",
            ),
        ] {
            let error = chord_voicing(&book, &args).err().expect("error");
            assert!(error.contains(word), "{error}");
        }
    }
}
