use std::collections::BTreeMap;
use std::path::PathBuf;

use aprint_formats::{
    export_midi, fit_midi, import_midi, import_midi_with, rank_transpositions, read_book,
    read_gamme, read_midi_notes, recover_place, scan_midi, write_book, write_book_2010,
    write_gamme, MidiImportOptions, MissKind, RecoverHow,
};
use aprint_kernel::{
    midi_label, Book, Constraint, Event, Hole, Mm, PipeStop, PipeStopGroup, Scale, ScaleBuilder,
    TimeUs, TrackDef, TrackIndex,
};
use midly::num::{u15, u24, u28, u4, u7};
use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
}

fn note_midi(scale: &Scale, index: usize) -> u8 {
    match &scale.tracks()[index] {
        TrackDef::Note { midi, .. } => *midi,
        other => panic!("track {index} is {other:?}"),
    }
}

fn base_builder(name: &str, tracks: Vec<TrackDef>) -> ScaleBuilder {
    ScaleBuilder::new(name)
        .width(Mm(200.0))
        .first_track_axis(Mm(8.0))
        .track_width(Mm(2.0))
        .intertrack(Mm(3.0))
        .speed_mm_s(45.0)
        .tracks(tracks)
}

#[test]
fn gamme_v6_round_trip() {
    assert_eq!(midi_label(60), "C5");
    let mut properties = BTreeMap::new();
    properties.insert("origin".to_string(), "synthetic".to_string());
    let scale = base_builder(
        "Round",
        vec![
            TrackDef::Note {
                midi: 60,
                pipe_stop_group: Some("MELODY".into()),
            },
            TrackDef::Note {
                midi: 62,
                pipe_stop_group: None,
            },
            TrackDef::Silent,
            TrackDef::Percussion {
                midi: 36,
                delay: Some(Mm(1.5)),
                length: Some(Mm(4.0)),
            },
            TrackDef::RegisterStart {
                group: "MELODY".into(),
                stop: "Flute".into(),
                length: Some(Mm(3.0)),
                delay: Some(Mm(0.5)),
            },
            TrackDef::RegisterReset {
                group: "MELODY".into(),
                length: None,
                delay: None,
            },
        ],
    )
    .pipe_stops(vec![PipeStopGroup {
        name: "MELODY".into(),
        stops: vec![
            PipeStop {
                name: "Flute".into(),
                register_controlled: true,
            },
            PipeStop {
                name: "Bourdon".into(),
                register_controlled: false,
            },
        ],
    }])
    .constraints(vec![
        Constraint::MinimumHoleLength(Mm(2.5)),
        Constraint::MinimumInterHoleLength(Mm(1.25)),
    ])
    .informations("line1\nline2")
    .contact(Some("patrice@example.com".into()))
    .state(Some("COMPLETED".into()))
    .preferred_viewed_inverted(true)
    .book_moving_right_to_left(true)
    .properties(properties)
    .rendering(Some("paper".into()))
    .build()
    .unwrap();

    let text = write_gamme(&scale).unwrap();
    assert!(text.contains("version=6"), "{text}");
    assert!(text.contains("0=C4"), "{text}");
    assert!(text.contains("registerset=\n"), "{text}");
    assert!(text.contains("infos=line1<EOL>line2"), "{text}");
    assert!(text.contains("rightToLeft=true"), "{text}");
    assert!(text.contains("property.0=origin|synthetic"), "{text}");

    let loaded = read_gamme(&text).unwrap();
    assert_eq!(loaded, scale);
}

#[test]
fn gamme_v0_and_v1_have_no_octave_shift() {
    let v0 = read_gamme(&fixture("gamme_v0.gamme")).unwrap();
    assert_eq!(v0.name(), "V0");
    assert_eq!(v0.width(), Mm(100.0));
    assert_eq!(note_midi(&v0, 0), 60);

    let v1 = read_gamme(&fixture("gamme_v1.gamme")).unwrap();
    assert_eq!(v1.name(), "V1");
    assert_eq!(note_midi(&v1, 0), 62);
}

#[test]
fn gamme_v2_adds_twelve() {
    let v2 = read_gamme(&fixture("gamme_v2.gamme")).unwrap();
    assert_eq!(v2.name(), "V2");
    assert_eq!(note_midi(&v2, 0), 72);
    assert_eq!(v2.informations(), "version two");
}

#[test]
fn missing_version_is_zero_and_other_versions_fail() {
    let text = "\
width=100
name=Bare
intertrack=3
firsttrackoffset=5
perforationwidth=2
speed=40
tracknumber=1
0=C5
";
    assert_eq!(note_midi(&read_gamme(text).unwrap(), 0), 60);
    let rejected = text.replacen("width", "version=7\nwidth", 1);
    assert!(read_gamme(&rejected).is_err());
}

#[test]
fn book_2016_round_trip_and_2010_save() {
    let scale = base_builder(
        "BookScale",
        vec![
            TrackDef::Note {
                midi: 60,
                pipe_stop_group: Some("MELODY".into()),
            },
            TrackDef::Percussion {
                midi: 36,
                delay: Some(Mm(1.0)),
                length: None,
            },
            TrackDef::RegisterStart {
                group: "MELODY".into(),
                stop: "Flute".into(),
                length: Some(Mm(2.0)),
                delay: Some(Mm(0.5)),
            },
            TrackDef::RegisterReset {
                group: "MELODY".into(),
                length: None,
                delay: None,
            },
        ],
    )
    .pipe_stops(vec![PipeStopGroup {
        name: "MELODY".into(),
        stops: vec![PipeStop {
            name: "Flute".into(),
            register_controlled: true,
        }],
    }])
    .contact(Some("ada@example.com".into()))
    .state(Some("COMPLETED".into()))
    .informations("Fish & Chips")
    .preferred_viewed_inverted(true)
    .book_moving_right_to_left(true)
    .rendering(Some("paper".into()))
    .build()
    .unwrap();

    let mut book = Book::new(scale, "My Book");
    {
        let meta = book.meta_mut();
        meta.author = "Ada".into();
        meta.arranger = "Lovelace".into();
        meta.genre = "waltz".into();
        meta.instrument_name = "27 key".into();
        meta.description = "Fish & Chips".into();
    }
    book.add_hole(Hole {
        track: TrackIndex(0),
        start: TimeUs(1_000),
        length: TimeUs(50_000),
    })
    .unwrap();
    book.add_hole(Hole {
        track: TrackIndex(1),
        start: TimeUs(2_000),
        length: TimeUs(10_000),
    })
    .unwrap();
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
    book.add_event(
        TimeUs(1_000_000),
        Event::Marker {
            name: "Verse".into(),
        },
    );

    let xml = write_book(&book).unwrap();
    assert!(
        xml.contains("http://barrelorgandiscovery.org/virtualbook/2016"),
        "{xml}"
    );
    assert!(xml.contains(">C5<"), "{xml}");
    // APrint Java looks a drum up by name and does not read a number.
    assert!(xml.contains("<mididef>BASS_DRUM_1</mididef>"), "{xml}");
    let loaded = read_book(&xml).unwrap();
    assert_eq!(loaded, book);

    let old = write_book_2010(&book).unwrap();
    assert!(
        old.contains("http://barrelorgandiscovery.org/virtualbook/2010"),
        "{old}"
    );
    assert!(old.contains("<mididef>BASS_DRUM_1</mididef>"), "{old}");
    let loaded_old = read_book(&old).unwrap();
    assert_eq!(loaded_old, book);
}

#[test]
fn book_2012_and_2014_fixtures_load() {
    let book = read_book(&fixture("book_2012.xml")).unwrap();
    assert_eq!(book.title(), "Book 2012");
    assert_eq!(note_midi(book.scale(), 0), 60);
    let holes = book.holes();
    assert_eq!(holes.len(), 1);
    assert_eq!(holes[0].1.track, TrackIndex(0));
    assert_eq!(holes[0].1.start, TimeUs(0));
    assert_eq!(holes[0].1.length, TimeUs(1_000_000));

    let book = read_book(&fixture("book_2014.xml")).unwrap();
    assert_eq!(book.title(), "Book 2014");
    assert_eq!(book.meta().author, "Ada");
    match &book.scale().tracks()[1] {
        TrackDef::Percussion { midi: 35, .. } => {}
        other => panic!("expected acoustic bass drum, got {other:?}"),
    }
    let events = book.events();
    assert!(events.iter().any(|(_, _, event)| matches!(
        event,
        Event::Tempo { crotchet } if crotchet.0 == 500_000
    )));
    assert!(events.iter().any(|(_, _, event)| matches!(
        event,
        Event::Signature {
            numerator: 4,
            denominator: 4
        }
    )));
}

#[test]
fn drum_mididef_accepts_a_leading_integer() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<virtualBook xmlns="http://barrelorgandiscovery.org/virtualbook/2016"
              xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
              title="Drums">
  <scale name="Drums">
    <infos><contact></contact><state></state><description></description></infos>
    <definition>
      <speed>40</speed>
      <width>100</width>
      <firsttrackdistance>5</firsttrackdistance>
      <intertrackdistance>3</intertrackdistance>
      <defaulttrackheight>2</defaulttrackheight>
      <tracks>
        <track xsi:type="TrackDrum">
          <no>0</no>
          <mididef>36 Bass Drum 1</mididef>
        </track>
      </tracks>
      <tracknb>1</tracknb>
    </definition>
  </scale>
  <holes></holes>
</virtualBook>"#;
    let book = read_book(xml).unwrap();
    match &book.scale().tracks()[0] {
        TrackDef::Percussion { midi: 36, .. } => {}
        other => panic!("expected midi 36, got {other:?}"),
    }
}

#[test]
fn midi_round_trip_of_matched_holes() {
    let scale = base_builder(
        "Midi",
        vec![TrackDef::Note {
            midi: 60,
            pipe_stop_group: None,
        }],
    )
    .build()
    .unwrap();
    let data = tiny_midi(&[(0, 60, 0, 480), (0, 62, 480, 960)]);
    let imported = import_midi(&data, &scale, 0).unwrap();
    assert_eq!(imported.unmatched.len(), 1);
    assert_eq!(imported.unmatched[0].midi, 62);
    assert_eq!(imported.unmatched[0].channel, 0);
    assert_eq!(imported.unmatched[0].kind, MissKind::OutOfRange);
    assert_eq!(imported.book.holes().len(), 1);

    let exported = export_midi(&imported.book).unwrap();
    let again = import_midi(&exported, &scale, 0).unwrap();
    assert_eq!(hole_keys(&imported.book), hole_keys(&again.book));
    assert!(!hole_keys(&imported.book).is_empty());
}

#[test]
fn midi_semitones_and_percussion_channel() {
    let scale = base_builder(
        "Midi",
        vec![
            TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            },
            TrackDef::Percussion {
                midi: 36,
                delay: None,
                length: None,
            },
        ],
    )
    .build()
    .unwrap();
    let shifted = tiny_midi(&[(0, 58, 0, 480)]);
    let imported = import_midi(&shifted, &scale, 2).unwrap();
    assert!(imported.unmatched.is_empty());
    assert_eq!(imported.book.holes()[0].1.track, TrackIndex(0));

    let drums = tiny_midi(&[(9, 36, 0, 240), (0, 36, 240, 480)]);
    let imported = import_midi(&drums, &scale, 0).unwrap();
    assert_eq!(imported.book.holes().len(), 1);
    assert_eq!(imported.book.holes()[0].1.track, TrackIndex(1));
    assert_eq!(imported.unmatched.len(), 1);
    assert_eq!(imported.unmatched[0].midi, 36);
}

#[test]
fn an_imported_percussion_is_punched_ahead_of_its_strike() {
    // 4.5 mm at 45 mm/s is 100 ms.
    let scale = base_builder(
        "Midi",
        vec![TrackDef::Percussion {
            midi: 36,
            delay: Some(Mm(4.5)),
            length: Some(Mm(4.5)),
        }],
    )
    .build()
    .unwrap();
    // Strikes at 0 and at 500 ms. Nothing can be punched before the book.
    let data = tiny_midi(&[(9, 36, 0, 48), (9, 36, 480, 960)]);
    let imported = import_midi(&data, &scale, 0).unwrap();
    assert_eq!(
        hole_keys(&imported.book),
        vec![(0, 0, 100_000), (0, 400_000, 100_000)]
    );

    let notes = read_midi_notes(&export_midi(&imported.book).unwrap()).unwrap();
    let strikes: Vec<i64> = notes.iter().map(|note| note.start.0).collect();
    assert_eq!(strikes, vec![100_000, 500_000]);
}

#[test]
fn midi_scan_lists_closed_notes_and_the_range() {
    let data = tiny_midi(&[(0, 60, 0, 480), (0, 62, 480, 960)]);
    let scan = scan_midi(&data).unwrap();
    assert_eq!(scan.notes.len(), 2);
    assert_eq!(scan.lowest, Some(60));
    assert_eq!(scan.highest, Some(62));
    assert_eq!(read_midi_notes(&data).unwrap(), scan.notes);
    assert!(scan.duration.0 > 0);
    assert_eq!(scan.channels, vec![0]);
    assert_eq!(scan.percussion_notes, 0);
}

#[test]
fn midi_fit_names_notes_outside_the_scale() {
    let scale = base_builder(
        "Midi",
        vec![TrackDef::Note {
            midi: 60,
            pipe_stop_group: None,
        }],
    )
    .build()
    .unwrap();
    let notes = read_midi_notes(&tiny_midi(&[(0, 60, 0, 480), (0, 62, 480, 960)])).unwrap();
    let fit = fit_midi(&notes, &scale, MidiImportOptions::default());
    assert_eq!(fit.matched, 1);
    assert_eq!(fit.unmatched, 1);
    assert_eq!(fit.pitches.len(), 1);
    assert_eq!(fit.pitches[0].midi, 62);
    assert_eq!(fit.pitches[0].kind, MissKind::OutOfRange);
}

#[test]
fn midi_rank_prefers_the_shift_that_lands_on_the_scale() {
    let scale = base_builder(
        "Midi",
        vec![TrackDef::Note {
            midi: 60,
            pipe_stop_group: None,
        }],
    )
    .build()
    .unwrap();
    let notes = read_midi_notes(&tiny_midi(&[(0, 59, 0, 480)])).unwrap();
    let ranked = rank_transpositions(&notes, &scale, 12);
    assert_eq!(ranked[0].semitones, 1);
    assert_eq!(ranked[0].matched, 1);
}

#[test]
fn midi_octave_fold_places_the_same_pitch_class() {
    let scale = base_builder(
        "Midi",
        vec![TrackDef::Note {
            midi: 60,
            pipe_stop_group: None,
        }],
    )
    .build()
    .unwrap();
    let data = tiny_midi(&[(0, 72, 0, 480)]);
    let plain = import_midi(&data, &scale, 0).unwrap();
    assert_eq!(plain.unmatched.len(), 1);
    let folded = import_midi_with(
        &data,
        &scale,
        MidiImportOptions {
            semitones: 0,
            fold_octaves: true,
            double_groups: Vec::new(),
        },
    )
    .unwrap();
    assert!(folded.unmatched.is_empty());
    assert_eq!(folded.book.holes()[0].1.track, TrackIndex(0));
}

#[test]
fn recover_place_folds_an_octave_then_falls_back_to_the_nearest_track() {
    let scale = base_builder(
        "Midi",
        vec![
            TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            },
            TrackDef::Note {
                midi: 64,
                pipe_stop_group: None,
            },
        ],
    )
    .build()
    .unwrap();
    let folded = recover_place(&scale, 72, 0).expect("fold");
    assert_eq!(folded.how, RecoverHow::FoldOctave);
    assert_eq!(folded.midi, 60);
    assert_eq!(folded.track, TrackIndex(0));
    let nearest = recover_place(&scale, 62, 0).expect("nearest");
    assert_eq!(nearest.how, RecoverHow::Nearest);
    assert_eq!(nearest.midi, 60);
    assert!(recover_place(&scale, 60, 0).is_none());
}

#[test]
fn midi_doubling_punches_the_same_pitch_on_another_stop() {
    let scale = base_builder(
        "Double",
        vec![
            TrackDef::Note {
                midi: 60,
                pipe_stop_group: Some("CHANT".into()),
            },
            TrackDef::Note {
                midi: 60,
                pipe_stop_group: Some("CONTRECHAMP".into()),
            },
        ],
    )
    .pipe_stops(vec![
        PipeStopGroup {
            name: "CHANT".into(),
            stops: Vec::new(),
        },
        PipeStopGroup {
            name: "CONTRECHAMP".into(),
            stops: Vec::new(),
        },
    ])
    .build()
    .unwrap();
    let data = tiny_midi(&[(0, 60, 0, 480)]);
    let plain = import_midi(&data, &scale, 0).unwrap();
    assert_eq!(plain.book.holes().len(), 1);
    let doubled = import_midi_with(
        &data,
        &scale,
        MidiImportOptions {
            semitones: 0,
            fold_octaves: false,
            double_groups: vec!["CONTRECHAMP".into()],
        },
    )
    .unwrap();
    assert_eq!(doubled.book.holes().len(), 2);
}

#[test]
fn midi_rank_counts_bass_notes_on_the_bass_stop() {
    let scale = base_builder(
        "Bass",
        vec![
            TrackDef::Note {
                midi: 48,
                pipe_stop_group: Some("BASSE".into()),
            },
            TrackDef::Note {
                midi: 60,
                pipe_stop_group: Some("CHANT".into()),
            },
        ],
    )
    .pipe_stops(vec![
        PipeStopGroup {
            name: "BASSE".into(),
            stops: Vec::new(),
        },
        PipeStopGroup {
            name: "CHANT".into(),
            stops: Vec::new(),
        },
    ])
    .build()
    .unwrap();
    let notes = read_midi_notes(&tiny_midi(&[(0, 48, 0, 480), (0, 60, 0, 480)])).unwrap();
    let fit = fit_midi(&notes, &scale, MidiImportOptions::default());
    assert_eq!(fit.bass_notes, 1);
    assert_eq!(fit.bass_on_bass, 1);
    let ranked = rank_transpositions(&notes, &scale, 12);
    assert!(ranked
        .iter()
        .any(|row| row.semitones == 0 && row.bass_on_bass == 1));
}

fn hole_keys(book: &Book) -> Vec<(u16, i64, i64)> {
    book.holes()
        .into_iter()
        .map(|(_, hole)| (hole.track.0, hole.start.0, hole.length.0))
        .collect()
}

/// `(channel, key, start_tick, end_tick)` at 480 ppq and 500_000 µs per quarter.
fn tiny_midi(notes: &[(u8, u8, u32, u32)]) -> Vec<u8> {
    let mut events = vec![
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::Tempo(u24::new(500_000))),
        },
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::Lyric(b"la")),
        },
    ];
    let mut cursor = 0u32;
    let mut spans: Vec<(u32, bool, u8, u8)> = Vec::new();
    for (channel, key, start, end) in notes {
        spans.push((*start, true, *channel, *key));
        spans.push((*end, false, *channel, *key));
    }
    spans.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    for (tick, on, channel, key) in spans {
        let delta = tick - cursor;
        cursor = tick;
        let message = if on {
            MidiMessage::NoteOn {
                key: u7::new(key),
                vel: u7::new(64),
            }
        } else {
            MidiMessage::NoteOff {
                key: u7::new(key),
                vel: u7::new(64),
            }
        };
        events.push(TrackEvent {
            delta: u28::new(delta),
            kind: TrackEventKind::Midi {
                channel: u4::new(channel),
                message,
            },
        });
    }
    events.push(TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });
    let smf = Smf {
        header: Header::new(Format::SingleTrack, Timing::Metrical(u15::new(480))),
        tracks: vec![events],
    };
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes).unwrap();
    bytes
}
