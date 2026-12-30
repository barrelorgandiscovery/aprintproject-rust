//! Musical queries and commands of an agent: read, voice, hear, and measure.
//!
//! Child of `studio`, next to `agent_desk`. Nothing here edits a book.

use std::collections::{BTreeMap, BTreeSet};

use aprint_host::{chord_voicing, music_json, AgentReply};
use aprint_kernel::{Book, Hole, Scale, TimeUs, TrackDef, TrackIndex};
use aprint_playback::{open_stops, preview_book, sample_pitch, PreviewPlan, FAR_CENTS, NEAR_CENTS};
use aprint_repository::InstrumentSample;
use serde_json::{json, Value};

use super::{InstrumentNote, StudioApp};

/// Two ranks this far apart beat slowly on the same note.
const UNISON_CENTS: f64 = 8.0;

/// A fifth this far from pure is heard as rough on held pipes.
const FIFTH_CENTS: f64 = 10.0;

/// Pairs listed at most.
const LISTED_PAIRS: usize = 24;

impl StudioApp {
    pub(super) fn query_music(&self, args: &Value) -> AgentReply {
        match self.book_for_query(args) {
            Ok((book, _)) => AgentReply::ok(music_json(book, args)),
            Err(err) => AgentReply::err(err),
        }
    }

    /// Measures the recordings of one instrument. `args.name`, or the instrument
    /// in use.
    pub(super) fn query_tuning(&mut self, args: &Value) -> AgentReply {
        self.ensure_instrument_library();
        let requested = args
            .get("name")
            .or_else(|| args.get("instrument"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| self.selected_instrument.clone())
            .or_else(|| self.preferred_instrument_name());
        let Some(requested) = requested else {
            return AgentReply::err("no instrument is open or selected");
        };
        let name =
            match super::agent_desk::match_instrument_name(&self.instrument_names(), &requested) {
                Ok(name) => name,
                Err(err) => return AgentReply::err(err),
            };
        let Some(item) = self
            .instruments
            .iter()
            .find(|item| item.instrument.name == name)
        else {
            return AgentReply::err(format!("unknown instrument {name}"));
        };
        match self.read_samples(item) {
            Ok(samples) if samples.iter().all(|sample| sample.drum) => {
                AgentReply::err(format!("{name} has no recorded pipe to measure"))
            }
            Ok(samples) => AgentReply::ok(tuning_json(&name, &item.instrument.scale, &samples)),
            Err(err) => AgentReply::err(err.to_string()),
        }
    }

    pub(super) fn cmd_chord_voice(&self, args: &Value) -> AgentReply {
        let Some(book) = self.host.active_book() else {
            return AgentReply::err("no active book");
        };
        match chord_voicing(book, args) {
            Ok(voiced) => AgentReply::ok(voiced.body),
            Err(err) => AgentReply::err(err),
        }
    }

    /// Plays holes or chords that are not in the book.
    pub(super) fn cmd_play_preview(&mut self, args: &Value) -> AgentReply {
        match self.play_preview(args) {
            Ok(body) => AgentReply::ok(body),
            Err(err) => AgentReply::err(err),
        }
    }

    fn play_preview(&mut self, args: &Value) -> Result<Value, String> {
        let book = self.host.active_book().ok_or("no active book")?;
        let (holes, voicing) = asked_holes(book, args)?;
        let given_stops = asked_stops(args)?;
        let with_book = args.get("with_book").and_then(Value::as_bool) == Some(true);

        self.ensure_instrument_library();
        let instrument = self.ensure_book_instrument();
        let samples = self.selected_instrument_samples();
        let book = self.host.active_book().ok_or("no active book")?;
        let stops = match given_stops {
            Some(stops) => stops,
            None => usual_stops(book, &holes, &samples),
        };
        let silent = silent_groups(book.scale(), &holes, &stops, &samples);
        let plan = PreviewPlan {
            holes,
            with_book,
            stops,
        };
        let preview = preview_book(book, &plan)?;
        let length = preview.length_us();

        self.halt_audio();
        self.player
            .play(&preview, self.soundfont.as_deref(), TimeUs(0))
            .map_err(|err| format!("could not play: {err}"))?;
        self.preview_end_us = Some(aprint_playback::performance_end(&preview).0);
        self.status = crate::i18n::t().previewing.into();

        let (name, problem) = match instrument {
            InstrumentNote::Ready(name) => (Some(name), None),
            InstrumentNote::Problem(message) => (None, Some(message)),
            InstrumentNote::None => (None, Some("this book names no instrument".to_string())),
        };
        Ok(json!({
            "previewing": true,
            "book_changed": false,
            "seconds": (length.0 as f64 / 100_000.0).round() / 10.0,
            "holes": plan.holes.len(),
            "with_book": with_book,
            "instrument": name,
            "problem": problem,
            "stops": plan.stops.iter()
                .map(|(group, stop)| json!({ "group": group, "stop": stop }))
                .collect::<Vec<_>>(),
            "silent_groups": silent,
            "voicing": voicing,
        }))
    }
}

/// Holes of `args.holes`, or of `args.chords` once voiced.
fn asked_holes(book: &Book, args: &Value) -> Result<(Vec<Hole>, Option<Value>), String> {
    if args.get("chords").is_some() {
        let voiced = chord_voicing(book, args)?;
        let with_book = args.get("with_book").and_then(Value::as_bool) == Some(true);
        let holes = if with_book { voiced.holes } else { voiced.full };
        if holes.is_empty() {
            return Err("no chord tone has a free track here".into());
        }
        let chords = voiced.body.get("chords").cloned();
        return Ok((holes, chords));
    }
    let rows = args
        .get("holes")
        .and_then(Value::as_array)
        .filter(|rows| !rows.is_empty())
        .ok_or("play.preview needs chords or holes")?;
    let track_count = book.scale().tracks().len();
    let holes = rows
        .iter()
        .map(|row| {
            let number = |key: &str| row.get(key).and_then(Value::as_i64);
            let track = number("track").ok_or("each hole needs a track")?;
            let start = number("start_us").unwrap_or(0);
            let length = number("length_us").unwrap_or(200_000);
            let track = u16::try_from(track)
                .ok()
                .filter(|track| usize::from(*track) < track_count)
                .ok_or_else(|| format!("track {track} is not on the scale"))?;
            if start < 0 || length <= 0 {
                return Err("start_us cannot be negative and length_us must be positive".into());
            }
            Ok(Hole::new(TrackIndex(track), TimeUs(start), TimeUs(length)))
        })
        .collect::<Result<Vec<Hole>, String>>()?;
    Ok((holes, None))
}

/// `args.stops` as `[{group, stop}]`. `None` when the caller leaves the choice.
fn asked_stops(args: &Value) -> Result<Option<Vec<(String, String)>>, String> {
    let Some(rows) = args.get("stops").and_then(Value::as_array) else {
        return Ok(None);
    };
    rows.iter()
        .map(|row| {
            let word = |key: &str| row.get(key).and_then(Value::as_str).map(str::to_string);
            word("group")
                .zip(word("stop"))
                .ok_or_else(|| "each stop is {group, stop}".to_string())
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

/// Stops the book has open there. A group that stays silent gets its first stop.
fn usual_stops(book: &Book, holes: &[Hole], samples: &[InstrumentSample]) -> Vec<(String, String)> {
    let at = holes.iter().map(|hole| hole.start).min();
    let mut stops = open_stops(book, at.unwrap_or(TimeUs(0)));
    stops.retain(|(group, stop)| register_track(book.scale(), group, stop));
    for group in silent_groups(book.scale(), holes, &stops, samples) {
        let found = book
            .scale()
            .pipe_stops()
            .iter()
            .filter(|candidate| candidate.name == group)
            .flat_map(|candidate| &candidate.stops)
            .find(|stop| {
                stop.register_controlled
                    && register_track(book.scale(), &group, &stop.name)
                    && has_rank(samples, &format!("{group}-{}", stop.name))
            });
        if let Some(stop) = found {
            stops.push((group, stop.name.clone()));
        }
    }
    stops
}

fn register_track(scale: &Scale, group: &str, stop: &str) -> bool {
    scale.tracks().iter().any(|track| {
        matches!(track, TrackDef::RegisterStart { group: g, stop: s, .. } if g == group && s == stop)
    })
}

fn has_rank(samples: &[InstrumentSample], rank: &str) -> bool {
    samples
        .iter()
        .any(|sample| sample.mapped && !sample.drum && sample.group.eq_ignore_ascii_case(rank))
}

/// Groups among `holes` that no sample answers with these stops. Empty when the
/// instrument has no separate samples, because then nothing is known.
fn silent_groups(
    scale: &Scale,
    holes: &[Hole],
    stops: &[(String, String)],
    samples: &[InstrumentSample],
) -> Vec<String> {
    if samples.is_empty() || has_rank(samples, "DEFAULT") {
        return Vec::new();
    }
    let used: BTreeSet<&String> = holes
        .iter()
        .filter_map(
            |hole| match scale.tracks().get(usize::from(hole.track.0))? {
                TrackDef::Note {
                    pipe_stop_group, ..
                } => pipe_stop_group.as_ref(),
                _ => None,
            },
        )
        .collect();
    used.into_iter()
        .filter(|group| {
            let open = stops
                .iter()
                .filter(|(name, _)| name.eq_ignore_ascii_case(group))
                .any(|(_, stop)| has_rank(samples, &format!("{group}-{stop}")));
            !open && !has_rank(samples, &format!("{group}-DEFAULT"))
        })
        .cloned()
        .collect()
}

/// Measured pitch of each scale note, by rank.
type Ranks = BTreeMap<String, BTreeMap<u8, f64>>;

fn tuning_json(name: &str, scale: &Scale, samples: &[InstrumentSample]) -> Value {
    let (mut ranks, mut away) = measure(scale, samples, NEAR_CENTS);
    if count(&away) > count(&ranks) {
        // Most recordings are far from their labels: the scale is transposed.
        (ranks, away) = measure(scale, samples, FAR_CENTS);
    }
    let every: Vec<f64> = ranks.values().flat_map(BTreeMap::values).copied().collect();
    let rows: Vec<Value> = ranks
        .iter()
        .map(|(rank, notes)| {
            let cents: Vec<f64> = notes.values().copied().collect();
            json!({
                "rank": rank,
                "lowest_cents": whole(cents.iter().copied().fold(f64::INFINITY, f64::min)),
                "highest_cents": whole(cents.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
                "mean_cents": mean(&cents).map(whole),
                "notes": notes.iter().map(|(midi, cents)| json!([midi, whole(*cents)]))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    let away: BTreeMap<&String, Vec<&u8>> = away
        .iter()
        .map(|(rank, notes)| (rank, notes.keys().collect()))
        .collect();
    json!({
        "instrument": name,
        "reference": "equal temperament, A = 440 Hz",
        "measured_on": "the recordings of this instrument, which may have been retuned. It is not a measure of the organ itself.",
        "mean_cents": mean(&every).map(whole),
        "note_columns": ["midi", "cents"],
        "ranks": rows,
        "not_near_label": away,
        "rough_unisons": unisons(&ranks),
        "rough_fifths": fifths(&ranks),
    })
}

/// Pitch of each rank, then the notes without a clear pitch within `reach`.
fn measure(scale: &Scale, samples: &[InstrumentSample], reach: f64) -> (Ranks, Ranks) {
    let mut ranks = Ranks::new();
    let mut away = Ranks::new();
    for sample in samples.iter().filter(|s| s.mapped && !s.drum) {
        let covered: BTreeSet<u8> = scale
            .tracks()
            .iter()
            .filter_map(|track| match track {
                TrackDef::Note {
                    midi,
                    pipe_stop_group,
                } if (sample.key_lo..=sample.key_hi).contains(midi)
                    && rank_serves(&sample.group, pipe_stop_group.as_deref()) =>
                {
                    Some(*midi)
                }
                _ => None,
            })
            .collect();
        if covered.is_empty() {
            continue;
        }
        let (list, cents) = match sample_pitch(&sample.bytes, sample.root, reach) {
            Some(pitch) => (&mut ranks, pitch.cents),
            None => (&mut away, 0.0),
        };
        list.entry(sample.group.clone())
            .or_default()
            .extend(covered.into_iter().map(|midi| (midi, cents)));
    }
    (ranks, away)
}

fn count(ranks: &Ranks) -> usize {
    ranks.values().map(BTreeMap::len).sum()
}

fn mean(cents: &[f64]) -> Option<f64> {
    (!cents.is_empty()).then(|| cents.iter().sum::<f64>() / cents.len() as f64)
}

/// Whether a rank such as `CHANT-FLUTE` plays the notes of `group`.
fn rank_serves(rank: &str, group: Option<&str>) -> bool {
    rank.is_empty()
        || rank == "DEFAULT"
        || group.is_some_and(|group| {
            rank.strip_prefix(group)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
        })
}

fn whole(cents: f64) -> i64 {
    cents.round() as i64
}

/// Same note, two ranks, far enough apart to beat.
fn unisons(ranks: &Ranks) -> Vec<Value> {
    let list: Vec<_> = ranks.iter().collect();
    let mut rows = Vec::new();
    for (index, (first, notes)) in list.iter().enumerate() {
        for (second, others) in &list[index + 1..] {
            for (midi, cents) in notes.iter() {
                let Some(other) = others.get(midi) else {
                    continue;
                };
                if (cents - other).abs() >= UNISON_CENTS {
                    rows.push((
                        (cents - other).abs(),
                        json!({
                            "midi": midi,
                            "ranks": [first, second],
                            "apart_cents": whole((cents - other).abs()),
                        }),
                    ));
                }
            }
        }
    }
    worst(rows)
}

/// Fifths inside one rank, compared with the pure fifth of 702 cents.
fn fifths(ranks: &Ranks) -> Vec<Value> {
    let mut rows = Vec::new();
    for (rank, notes) in ranks {
        for (midi, cents) in notes {
            let Some(upper) = midi.checked_add(7).and_then(|midi| notes.get(&midi)) else {
                continue;
            };
            let error = 700.0 + upper - cents - 701.955;
            if error.abs() >= FIFTH_CENTS {
                rows.push((
                    error.abs(),
                    json!({
                        "rank": rank,
                        "midi": [midi, midi + 7],
                        "from_pure_cents": whole(error),
                    }),
                ));
            }
        }
    }
    worst(rows)
}

fn worst(mut rows: Vec<(f64, Value)>) -> Vec<Value> {
    rows.sort_by(|left, right| right.0.total_cmp(&left.0));
    rows.into_iter()
        .take(LISTED_PAIRS)
        .map(|(_, row)| row)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_host::Host;

    fn limonaire() -> StudioApp {
        let root = aprint_repository::repository_data_dir();
        let mut app = StudioApp::new(Host::new(), Some(root), None, None, None, None);
        app.ensure_instrument_library();
        let scale = app
            .instruments
            .iter()
            .find(|item| item.instrument.name == "52 Limonaire Fournier")
            .expect("limonaire")
            .instrument
            .scale
            .clone();
        let mut book = Book::new(scale, "tune");
        book.meta_mut().instrument_name = "52 Limonaire Fournier".into();
        app.host.open_book(book, None);
        app
    }

    fn samples(app: &mut StudioApp) -> Vec<InstrumentSample> {
        app.ensure_book_instrument();
        app.selected_instrument_samples()
    }

    #[test]
    fn a_melody_group_without_a_stop_gets_one() {
        let mut app = limonaire();
        let samples = samples(&mut app);
        let book = app.host.active_book().expect("book");
        let voiced = chord_voicing(book, &json!({ "chords": ["C"], "group": "CHANT" }))
            .expect("voicing")
            .holes;
        assert_eq!(
            silent_groups(book.scale(), &voiced, &[], &samples),
            ["CHANT"]
        );
        let stops = usual_stops(book, &voiced, &samples);
        assert_eq!(stops.len(), 1);
        assert_eq!(stops[0].0, "CHANT");
        assert!(silent_groups(book.scale(), &voiced, &stops, &samples).is_empty());
    }

    #[test]
    fn a_previewed_chord_is_heard() {
        let mut app = limonaire();
        let samples = samples(&mut app);
        let book = app.host.active_book().expect("book");
        let (holes, _) =
            asked_holes(book, &json!({ "chords": ["F"], "group": "CHANT" })).expect("holes");
        let plan = PreviewPlan {
            stops: usual_stops(book, &holes, &samples),
            holes,
            with_book: false,
        };
        let preview = preview_book(book, &plan).expect("preview");
        let pcm = aprint_playback::render_pcm(&preview, app.soundfont.as_deref()).expect("sound");
        assert!(pcm.iter().any(|sample| sample.abs() > 0.01));
        assert_eq!(app.host.active_book().expect("book").hole_count(), 0);
    }

    #[test]
    fn the_limonaire_bass_rank_keeps_one_measured_pitch() {
        let mut app = limonaire();
        let reply = app.query_tuning(&json!({ "name": "52 Limonaire" }));
        assert!(reply.ok, "{:?}", reply.error);
        let ranks = reply.body["ranks"].as_array().expect("ranks");
        let bass = ranks
            .iter()
            .find(|rank| rank["rank"] == "BASSE-DEFAULT")
            .expect("bass");
        let lowest = bass["lowest_cents"].as_i64().expect("cents");
        let highest = bass["highest_cents"].as_i64().expect("cents");
        assert!((-45..=-30).contains(&lowest), "{lowest}");
        assert!((-45..=-30).contains(&highest), "{highest}");
        assert_eq!(bass["notes"].as_array().map(Vec::len), Some(8));
    }

    #[test]
    fn wrong_preview_arguments_are_named() {
        let app = limonaire();
        let book = app.host.active_book().expect("book");
        for (args, word) in [
            (json!({}), "chords or holes"),
            (json!({ "holes": [{ "track": 900 }] }), "900"),
            (json!({ "holes": [{ "start_us": 0 }] }), "track"),
            (
                json!({ "holes": [{ "track": 1, "length_us": 0 }] }),
                "positive",
            ),
        ] {
            let error = asked_holes(book, &args).expect_err("error");
            assert!(error.contains(word), "{error}");
        }
        assert!(asked_stops(&json!({ "stops": [{ "group": "CHANT" }] })).is_err());
    }

    #[test]
    fn rough_pairs_are_measured_from_the_ranks() {
        let ranks: Ranks = BTreeMap::from([
            ("A".to_string(), BTreeMap::from([(60, -6.0), (67, 9.0)])),
            ("B".to_string(), BTreeMap::from([(60, 4.0)])),
        ]);
        assert_eq!(unisons(&ranks)[0]["apart_cents"], 10);
        assert_eq!(fifths(&ranks)[0]["from_pure_cents"], 13);
        assert!(rank_serves("CHANT-FLUTE", Some("CHANT")));
        assert!(!rank_serves("CHANT3-DEFAULT", Some("CHANT")));
    }
}
