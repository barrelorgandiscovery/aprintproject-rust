use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use aprint_kernel::{Book, Hole, Mm, Scale, TimeUs, TrackDef, TrackIndex};

use crate::host::{OpenOutcome, PipelineHost};
use crate::model::{connect, BlockName, DataType, Kind, LinkError};
use crate::run::{check, run, Issue, Line};
use crate::{book_change, midi_import_graph, midi_load, share, FolderHost, Graph};

fn scale(name: &str, notes: &[u8]) -> Scale {
    Scale::builder(name)
        .width(Mm(100.0))
        .first_track_axis(Mm(5.0))
        .track_width(Mm(2.0))
        .intertrack(Mm(3.0))
        .speed_mm_s(10.0)
        .tracks(
            notes
                .iter()
                .map(|midi| TrackDef::Note {
                    midi: *midi,
                    pipe_stop_group: None,
                })
                .collect(),
        )
        .build()
        .expect("scale")
}

struct Fake {
    scales: Vec<Scale>,
    instruments: Vec<(String, Scale)>,
    opened: Arc<Mutex<Vec<(Book, String)>>>,
    outcome: OpenOutcome,
}

impl PipelineHost for Fake {
    fn scale_names(&self) -> Vec<String> {
        self.scales
            .iter()
            .map(|scale| scale.name().to_string())
            .collect()
    }

    fn scale(&self, name: &str) -> Option<Scale> {
        self.scales
            .iter()
            .find(|scale| scale.name() == name)
            .cloned()
    }

    fn instrument_names(&self) -> Vec<String> {
        self.instruments
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    }

    fn instrument_scale(&self, name: &str) -> Result<Scale, String> {
        self.instruments
            .iter()
            .find(|(instrument, _)| instrument == name)
            .map(|(_, scale)| scale.clone())
            .ok_or_else(|| format!("instrument {name} not found"))
    }

    fn read_book(&self, path: &std::path::Path) -> Result<Book, String> {
        crate::host::read_book_file(path)
    }

    fn active_book(&self) -> Option<Book> {
        None
    }

    fn open_book(&mut self, book: Book, instrument: &str) -> Result<OpenOutcome, String> {
        self.opened
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .push((book, instrument.to_string()));
        Ok(self.outcome)
    }
}

fn fake(outcome: OpenOutcome) -> (Fake, crate::HostHandle) {
    let duo = scale("duo", &[60, 62]);
    let opened = Arc::new(Mutex::new(Vec::new()));
    let host = Fake {
        scales: vec![duo.clone()],
        instruments: vec![("Organ".into(), duo)],
        opened: Arc::clone(&opened),
        outcome,
    };
    let handle = share(host);
    (
        Fake {
            scales: Vec::new(),
            instruments: Vec::new(),
            opened,
            outcome,
        },
        handle,
    )
}

fn opened(fake: &Fake) -> Vec<(Book, String)> {
    fake.opened
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .clone()
}

#[test]
fn a_box_cannot_link_to_itself_or_twice_or_across_types() {
    let (_fake, host) = fake(OpenOutcome::Shown);
    let mut graph = Graph::default();
    let midi = graph.add_node(Kind::MidiFile, 0.0, 0.0);
    assert_eq!(
        connect(&mut graph, midi, "events", midi, "file", &host),
        Err(LinkError::SameNode)
    );
    let text = graph.add_node(
        Kind::Terminal {
            name: "Note".into(),
            data: DataType::Text,
            entry: false,
            text: String::new(),
        },
        10.0,
        0.0,
    );
    assert_eq!(
        connect(&mut graph, midi, "events", text, "value", &host),
        Err(LinkError::IncompatibleType)
    );
    let file = graph.add_node(
        Kind::Terminal {
            name: "Input Midi File".into(),
            data: DataType::File,
            entry: true,
            text: String::new(),
        },
        0.0,
        40.0,
    );
    connect(&mut graph, file, "value", midi, "file", &host).expect("link");
    assert_eq!(
        connect(&mut graph, file, "value", midi, "file", &host),
        Err(LinkError::Duplicate)
    );
}

#[test]
fn concentrator_ports_follow_the_scale() {
    let (_fake, host) = fake(OpenOutcome::Shown);
    let kind = Kind::Concentrator {
        scale: "duo".into(),
    };
    let ports = kind.ports(&host).expect("ports");
    assert_eq!(ports.len(), 3);
    assert_eq!(ports[1].label, "Track 1 C5");
    assert_eq!(ports[2].label, "Track 2 D5");
    assert!(ports[1].optional);
}

#[test]
fn midi_distributor_labels_notes_in_range() {
    let (_fake, host) = fake(OpenOutcome::Shown);
    let kind = Kind::MidiDistributor {
        first: 0,
        last: 1,
        channels: String::new(),
    };
    let ports = kind.ports(&host).expect("ports");
    assert_eq!(ports[1].label, "C0(0)");
    assert_eq!(ports[2].label, "C#0(1)");
    assert!(kind.configured(&host).is_ok());
    let bad = Kind::MidiDistributor {
        first: 0,
        last: 1,
        channels: "nope".into(),
    };
    assert!(bad.configured(&host).is_err());
}

#[test]
fn midi_template_asks_for_the_scale_and_the_instrument() {
    let (_fake, host) = fake(OpenOutcome::Shown);
    let graph = midi_load();
    let issues = check(&graph, &host);
    assert!(issues.iter().any(|issue| matches!(
        issue,
        Issue::NotConfigured { block: BlockName::Concentrator { scale } } if scale.is_empty()
    )));
    assert!(issues
        .iter()
        .any(|issue| matches!(issue, Issue::NoInstrument { .. })));
    assert!(!issues
        .iter()
        .any(|issue| matches!(issue, Issue::InputUnconnected { .. })));
    assert_eq!(
        Issue::NoInstrument {
            block: BlockName::OpenBook,
        }
        .to_string(),
        "no instrument selected"
    );
}

#[test]
fn an_unscheduled_box_is_not_an_error_and_does_not_run() {
    let (_fake, host) = fake(OpenOutcome::Shown);
    let mut graph = Graph::default();
    graph.add_node(
        Kind::Script {
            source: r#"
                function ports()
                    return { { name = "text", direction = "out", type = "text", optional = true } }
                end
                function run(inputs)
                    print("unscheduled")
                    return { text = "x" }
                end
            "#
            .into(),
        },
        0.0,
        0.0,
    );
    let entry = graph.add_node(
        Kind::Terminal {
            name: "File".into(),
            data: DataType::File,
            entry: true,
            text: "/tmp/does-not-need-to-exist".into(),
        },
        0.0,
        80.0,
    );
    let open = graph.add_node(
        Kind::OpenBook {
            instrument: "Organ".into(),
        },
        200.0,
        80.0,
    );
    // The file is not a book. Leave the open-book input unconnected so the
    // check fails before the reader would run. The script still must not be
    // reported: it leads nowhere.
    let _ = (entry, open);
    let issues = check(&graph, &host);
    assert!(issues
        .iter()
        .any(|issue| matches!(issue, Issue::InputUnconnected { .. })));
    assert!(!issues
        .iter()
        .any(|issue| matches!(issue, Issue::NotConfigured { .. })));
}

#[test]
fn concentrator_assigns_tracks_and_open_book_drops_events() {
    let (fake, host) = fake(OpenOutcome::Shown);
    let mut graph = Graph::default();
    let script = graph.add_node(
        Kind::Script {
            source: r#"
                function ports()
                    return {
                        { name = "a", direction = "out", type = "holes", optional = true },
                        { name = "b", direction = "out", type = "holes", optional = true },
                    }
                end
                function run(inputs)
                    return {
                        a = holes({ hole(9, 0, 1000) }),
                        b = holes({ hole(9, 5000, 250) }),
                    }
                end
            "#
            .into(),
        },
        0.0,
        0.0,
    );
    let concentrator = graph.add_node(
        Kind::Concentrator {
            scale: "duo".into(),
        },
        200.0,
        0.0,
    );
    let open = graph.add_node(
        Kind::OpenBook {
            instrument: "Organ".into(),
        },
        400.0,
        0.0,
    );
    connect(&mut graph, script, "a", concentrator, "0", &host).unwrap();
    connect(&mut graph, script, "b", concentrator, "1", &host).unwrap();
    connect(&mut graph, concentrator, "book", open, "book", &host).unwrap();
    let report = run(&graph, &host, &AtomicBool::new(false));
    assert!(
        report
            .lines
            .iter()
            .any(|line| matches!(line, Line::End { .. })),
        "{:?}",
        report.lines
    );
    let opened = opened(&fake);
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].1, "Organ");
    let holes = opened[0].0.holes();
    assert_eq!(holes.len(), 2);
    assert_eq!(holes[0].1.track, TrackIndex(0));
    assert_eq!(holes[0].1.start, TimeUs(0));
    assert_eq!(holes[1].1.track, TrackIndex(1));
    assert_eq!(holes[1].1.start, TimeUs(5000));
    assert!(opened[0].0.events().is_empty());
}

#[test]
fn nothing_on_the_open_book_input_opens_no_window() {
    let (fake, host) = fake(OpenOutcome::Shown);
    let mut graph = Graph::default();
    let concentrator = graph.add_node(
        Kind::Concentrator {
            scale: "duo".into(),
        },
        0.0,
        0.0,
    );
    let open = graph.add_node(
        Kind::OpenBook {
            instrument: "Organ".into(),
        },
        200.0,
        0.0,
    );
    connect(&mut graph, concentrator, "book", open, "book", &host).unwrap();
    let report = run(&graph, &host, &AtomicBool::new(false));
    assert!(report
        .lines
        .iter()
        .any(|line| matches!(line, Line::End { .. })));
    assert!(opened(&fake).is_empty());
}

#[test]
fn a_missing_instrument_fails_the_block() {
    let (_fake, host) = fake(OpenOutcome::Shown);
    let mut graph = Graph::default();
    let concentrator = graph.add_node(
        Kind::Concentrator {
            scale: "duo".into(),
        },
        0.0,
        0.0,
    );
    let open = graph.add_node(
        Kind::OpenBook {
            instrument: "Gone".into(),
        },
        200.0,
        0.0,
    );
    let feeder = graph.add_node(
        Kind::Script {
            source: r#"
                function ports()
                    return { { name = "a", direction = "out", type = "holes", optional = true } }
                end
                function run(inputs)
                    return { a = holes({ hole(0, 0, 10) }) }
                end
            "#
            .into(),
        },
        0.0,
        80.0,
    );
    connect(&mut graph, feeder, "a", concentrator, "0", &host).unwrap();
    connect(&mut graph, concentrator, "book", open, "book", &host).unwrap();
    let report = run(&graph, &host, &AtomicBool::new(false));
    assert!(report.lines.iter().any(|line| matches!(
        line,
        Line::Failed { message, .. } if message.contains("instrument Gone not found")
    )));
}

#[test]
fn the_last_value_written_to_an_input_is_the_one_the_box_sees() {
    let (_fake, host) = fake(OpenOutcome::Shown);
    let mut graph = Graph::default();
    let first = graph.add_node(
        Kind::Terminal {
            name: "First".into(),
            data: DataType::Text,
            entry: true,
            text: "one".into(),
        },
        0.0,
        0.0,
    );
    let second = graph.add_node(
        Kind::Terminal {
            name: "Second".into(),
            data: DataType::Text,
            entry: true,
            text: "two".into(),
        },
        0.0,
        40.0,
    );
    let script = graph.add_node(
        Kind::Script {
            source: r#"
                function ports()
                    return {
                        { name = "text", direction = "in", type = "text", optional = false },
                        { name = "out", direction = "out", type = "text", optional = false },
                    }
                end
                function run(inputs)
                    return { out = inputs.text }
                end
            "#
            .into(),
        },
        200.0,
        0.0,
    );
    let sink = graph.add_node(
        Kind::Terminal {
            name: "Seen".into(),
            data: DataType::Text,
            entry: false,
            text: String::new(),
        },
        400.0,
        0.0,
    );
    connect(&mut graph, first, "value", script, "text", &host).unwrap();
    connect(&mut graph, second, "value", script, "text", &host).unwrap();
    connect(&mut graph, script, "out", sink, "value", &host).unwrap();
    let report = run(&graph, &host, &AtomicBool::new(false));
    assert_eq!(report.previews, vec![(sink, "two".into())]);
}

#[test]
fn a_script_can_ask_the_repository_for_instruments() {
    let (_fake, host) = fake(OpenOutcome::Shown);
    let mut graph = Graph::default();
    let script = graph.add_node(
        Kind::Script {
            source: r#"
                function label()
                    return "Names"
                end
                function ports()
                    return { { name = "text", direction = "out", type = "text", optional = false } }
                end
                function run(inputs)
                    local names = repository_instruments()
                    return { text = names[1] }
                end
            "#
            .into(),
        },
        0.0,
        0.0,
    );
    let sink = graph.add_node(
        Kind::Terminal {
            name: "Name".into(),
            data: DataType::Text,
            entry: false,
            text: String::new(),
        },
        200.0,
        0.0,
    );
    connect(&mut graph, script, "text", sink, "value", &host).unwrap();
    let report = run(&graph, &host, &AtomicBool::new(false));
    assert_eq!(report.previews, vec![(sink, "Organ".into())]);
    assert!(graph.node(script).unwrap().kind.block_name(&host).english() == "Names");
}

#[test]
fn distributor_splits_holes_by_track() {
    let (_fake, host) = fake(OpenOutcome::Shown);
    let mut graph = Graph::default();
    let script = graph.add_node(
        Kind::Script {
            source: r#"
                function ports()
                    return { { name = "book", direction = "out", type = "holes", optional = false } }
                end
                function run(inputs)
                    return { book = holes({ hole(0, 0, 10), hole(1, 20, 10) }) }
                end
            "#
            .into(),
        },
        0.0,
        0.0,
    );
    let distributor = graph.add_node(
        Kind::Distributor {
            scale: "duo".into(),
        },
        200.0,
        0.0,
    );
    let low = graph.add_node(
        Kind::Terminal {
            name: "Low".into(),
            data: DataType::Holes,
            entry: false,
            text: String::new(),
        },
        400.0,
        0.0,
    );
    let high = graph.add_node(
        Kind::Terminal {
            name: "High".into(),
            data: DataType::Holes,
            entry: false,
            text: String::new(),
        },
        400.0,
        80.0,
    );
    connect(&mut graph, script, "book", distributor, "book", &host).unwrap();
    connect(&mut graph, distributor, "0", low, "value", &host).unwrap();
    connect(&mut graph, distributor, "1", high, "value", &host).unwrap();
    let report = run(&graph, &host, &AtomicBool::new(false));
    let preview = |id| {
        report
            .previews
            .iter()
            .find(|(node, _)| *node == id)
            .map(|(_, text)| text.as_str())
    };
    assert_eq!(preview(low), Some("1 holes"));
    assert_eq!(preview(high), Some("1 holes"));
}

#[test]
fn midi_import_graph_wires_fitting_notes_to_the_scale() {
    let dir = std::env::temp_dir().join(format!("aprint-import-graph-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("notes.mid");
    let bytes = midi_bytes();
    std::fs::write(&path, &bytes).unwrap();
    let duo = scale("duo", &[60, 62]);
    let opened = Arc::new(Mutex::new(Vec::new()));
    let host = share(Fake {
        scales: vec![duo.clone()],
        instruments: vec![("Organ".into(), duo.clone())],
        opened: Arc::clone(&opened),
        outcome: OpenOutcome::Shown,
    });
    let notes = aprint_formats::scan_midi(&bytes).unwrap().notes;
    let graph = midi_import_graph(
        &path.display().to_string(),
        &duo,
        "Organ",
        &aprint_formats::MidiImportOptions::default(),
        &notes,
        &host,
    )
    .expect("graph");
    let issues = check(&graph, &host);
    assert!(issues.is_empty(), "{issues:?}");
    let report = run(&graph, &host, &AtomicBool::new(false));
    assert!(
        !report
            .lines
            .iter()
            .any(|line| matches!(line, Line::Failed { .. })),
        "{:?}",
        report.lines
    );
    let books = opened.lock().unwrap_or_else(|err| err.into_inner());
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].0.holes().len(), 2);
}

#[test]
fn midi_distributor_keeps_notes_in_range_and_channel() {
    let dir = std::env::temp_dir().join(format!("aprint-pipeline-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("notes.mid");
    std::fs::write(&path, midi_bytes()).unwrap();
    let (_fake, host) = fake(OpenOutcome::Shown);
    let mut graph = Graph::default();
    let entry = graph.add_node(
        Kind::Terminal {
            name: "Input Midi File".into(),
            data: DataType::File,
            entry: true,
            text: path.display().to_string(),
        },
        0.0,
        0.0,
    );
    let reader = graph.add_node(Kind::MidiFile, 180.0, 0.0);
    let distributor = graph.add_node(
        Kind::MidiDistributor {
            first: 60,
            last: 60,
            channels: "0".into(),
        },
        360.0,
        0.0,
    );
    let sink = graph.add_node(
        Kind::Terminal {
            name: "C5".into(),
            data: DataType::Holes,
            entry: false,
            text: String::new(),
        },
        560.0,
        0.0,
    );
    connect(&mut graph, entry, "value", reader, "file", &host).unwrap();
    connect(&mut graph, reader, "events", distributor, "midi", &host).unwrap();
    connect(&mut graph, distributor, "60", sink, "value", &host).unwrap();
    let report = run(&graph, &host, &AtomicBool::new(false));
    assert!(
        report
            .lines
            .iter()
            .any(|line| matches!(line, Line::End { .. })),
        "{:?}",
        report.lines
    );
    assert_eq!(
        report
            .previews
            .iter()
            .find(|(id, _)| *id == sink)
            .map(|(_, text)| text.as_str()),
        Some("1 holes")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_script_imports_a_kar_file_and_writes_a_translated_line() {
    let dir = std::env::temp_dir().join(format!("aprint-kar-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let source_path = dir.join("song.kar");
    let out_path = dir.join("song-fr.kar");
    std::fs::write(&source_path, crate::midi_events::sample_kar()).expect("midi");
    let (_fake, host) = fake(OpenOutcome::Shown);
    let source = r#"
        function ports()
            return {
                { name = "file", direction = "in", type = "file", optional = false },
                { name = "out", direction = "in", type = "text", optional = false },
                { name = "holes", direction = "out", type = "holes", optional = false },
                { name = "missed", direction = "out", type = "integer", optional = false },
                { name = "missed_shifted", direction = "out", type = "integer", optional = false },
            }
        end
        function run(inputs)
            local song = midi_read(inputs.file)
            local scale = repository_scale("duo")
            print(song:title(), song:karaoke(), song:notes()[1].name, song:lyrics()[3].text)
            local translated = {}
            for i, line in ipairs(song:lyrics()) do
                translated[i] = line.text
            end
            translated[3] = "Bon"
            midi_write(midi_lyrics(song, translated), inputs.out)
            local punched, missed = midi_holes(song, scale, 0)
            local _, missed_shifted = midi_holes(song, scale, 2)
            return { holes = punched, missed = #missed, missed_shifted = #missed_shifted }
        end
    "#;
    let mut inputs = std::collections::HashMap::new();
    inputs.insert(
        "file".into(),
        crate::value::Value::File(source_path.clone()),
    );
    inputs.insert(
        "out".into(),
        crate::value::Value::Text(out_path.display().to_string()),
    );
    let produced = crate::script::execute(source, &inputs, &host).expect("script");
    assert_eq!(produced.printed, vec!["Hello\ttrue\tC5\tHel".to_string()]);
    let holes = match produced.values.get("holes") {
        Some(crate::value::Value::Holes(holes)) => holes.clone(),
        other => panic!("holes: {other:?}"),
    };
    assert_eq!(holes.len(), 1);
    assert_eq!(holes[0].track, TrackIndex(0));
    assert_eq!(holes[0].start, TimeUs(0));
    assert_eq!(holes[0].length, TimeUs(500_000));
    assert!(matches!(
        produced.values.get("missed"),
        Some(crate::value::Value::Integer(1))
    ));
    assert!(matches!(
        produced.values.get("missed_shifted"),
        Some(crate::value::Value::Integer(1))
    ));
    let written = std::fs::read(&out_path).expect("written");
    let again = crate::midi_events::read_midi(&written).expect("reread");
    assert_eq!(again.lyrics()[2].text, "Bon");
    assert_eq!(again.title(), "Hello");
    assert_eq!(again.notes().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_script_receives_the_midi_port_with_its_lyrics() {
    let dir = std::env::temp_dir().join(format!("aprint-midi-port-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("song.kar");
    std::fs::write(&path, crate::midi_events::sample_kar()).expect("midi");
    let (_fake, host) = fake(OpenOutcome::Shown);
    let mut graph = Graph::default();
    let entry = graph.add_node(
        Kind::Terminal {
            name: "Input Midi File".into(),
            data: DataType::File,
            entry: true,
            text: path.display().to_string(),
        },
        0.0,
        0.0,
    );
    let reader = graph.add_node(Kind::MidiFile, 160.0, 0.0);
    let script = graph.add_node(
        Kind::Script {
            source: r#"
                function ports()
                    return {
                        { name = "song", direction = "in", type = "midi", optional = false },
                        { name = "out", direction = "out", type = "midi", optional = false },
                    }
                end
                function run(inputs)
                    print(inputs.song:lyric_count(), inputs.song:title(), inputs.song:karaoke())
                    return { out = inputs.song }
                end
            "#
            .into(),
        },
        320.0,
        0.0,
    );
    let distributor = graph.add_node(
        Kind::MidiDistributor {
            first: 60,
            last: 60,
            channels: "0".into(),
        },
        500.0,
        0.0,
    );
    let sink = graph.add_node(
        Kind::Terminal {
            name: "C5".into(),
            data: DataType::Holes,
            entry: false,
            text: String::new(),
        },
        700.0,
        0.0,
    );
    connect(&mut graph, entry, "value", reader, "file", &host).unwrap();
    connect(&mut graph, reader, "events", script, "song", &host).unwrap();
    connect(&mut graph, script, "out", distributor, "midi", &host).unwrap();
    connect(&mut graph, distributor, "60", sink, "value", &host).unwrap();
    let report = run(&graph, &host, &AtomicBool::new(false));
    assert!(
        report
            .lines
            .iter()
            .any(|line| line == &Line::Printed("4\tHello\ttrue".into())),
        "{:?}",
        report.lines
    );
    assert_eq!(
        report
            .previews
            .iter()
            .find(|(id, _)| *id == sink)
            .map(|(_, text)| text.as_str()),
        Some("1 holes")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_host_keeps_the_book_when_no_window_is_attached() {
    let host = share(FolderHost::new(None));
    let mut graph = Graph::default();
    // No repository, so the open-book block cannot resolve an instrument.
    graph.add_node(
        Kind::OpenBook {
            instrument: String::new(),
        },
        0.0,
        0.0,
    );
    let issues = check(&graph, &host);
    assert!(issues
        .iter()
        .any(|issue| matches!(issue, Issue::NoInstrument { .. })));
    assert_eq!(
        Issue::InputUnconnected {
            port: "Virtual Book".into(),
            block: BlockName::OpenBook,
        }
        .to_string(),
        "Parameter Virtual Book in Open VirtualBook in Frame is not connected"
    );
}

#[test]
fn the_model_file_round_trips_boxes_and_links() {
    let graph = book_change();
    let text = crate::write_graph(&graph).unwrap();
    let loaded = crate::read_graph(&text).unwrap();
    assert_eq!(loaded.nodes().len(), graph.nodes().len());
    assert_eq!(loaded.links().len(), graph.links().len());
    assert!(loaded.links().len() >= 3);
}

#[test]
fn a_script_that_does_not_compile_is_not_configured() {
    let (_fake, host) = fake(OpenOutcome::Shown);
    let mut graph = Graph::default();
    let script = graph.add_node(
        Kind::Script {
            source: "this is not a script".into(),
        },
        0.0,
        0.0,
    );
    let sink = graph.add_node(
        Kind::OpenBook {
            instrument: "Organ".into(),
        },
        200.0,
        0.0,
    );
    // The script has no ports, so it cannot be linked. Put it upstream by
    // giving the open-book block a real feeder, and also leave the broken
    // script unlinked: it is not a sink, so it is not an error.
    let feeder = graph.add_node(
        Kind::Script {
            source: r#"
                function ports()
                    return { { name = "book", direction = "out", type = "holes", optional = true } }
                end
                function run(inputs)
                    return { book = holes({}) }
                end
            "#
            .into(),
        },
        0.0,
        80.0,
    );
    connect(&mut graph, feeder, "book", sink, "book", &host).unwrap();
    let _ = script;
    let issues = check(&graph, &host);
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn a_folder_host_uses_the_repository_it_is_given() {
    let host = share(FolderHost::default());
    assert!(host.with(|host| host.repository()).is_none());
    assert!(host.with(|host| host.scale_names()).is_empty());
    let dir = std::env::temp_dir().join(format!("aprint-repo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    host.with(|host| host.set_repository(Some(dir.clone())))
        .expect("folder");
    assert_eq!(host.with(|host| host.repository()), Some(dir.clone()));
    let file = dir.join("not-a-folder.txt");
    std::fs::write(&file, b"x").expect("file");
    assert!(host.with(|host| host.set_repository(Some(file))).is_err());
    assert_eq!(host.with(|host| host.repository()), Some(dir.clone()));
    host.with(|host| host.set_repository(None)).expect("clear");
    assert!(host.with(|host| host.repository()).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_of_instrument_bundles_lists_their_scales() {
    let root = aprint_repository::repository_data_dir();
    let host = share(FolderHost::new(Some(root)));
    let names = host.with(|host| host.scale_names());
    assert!(
        names.iter().any(|name| name == "52 Limonaire"),
        "scale names were {names:?}"
    );
    assert!(
        host.with(|host| host.scale("52 Limonaire")).is_some(),
        "52 Limonaire should resolve from the bundle folder"
    );
    let instruments = host.with(|host| host.instrument_names());
    assert!(
        instruments
            .iter()
            .any(|name| name == "52 Limonaire Fournier"),
        "instrument names were {instruments:?}"
    );
}

#[test]
fn a_folder_host_answers_from_the_in_memory_model() {
    let root = aprint_repository::repository_data_dir();
    let host = FolderHost::new(Some(root));
    let model = host.model();
    assert!(
        model
            .scale_names()
            .iter()
            .any(|name| name == "52 Limonaire"),
        "in-memory scales were {:?}",
        model.scale_names()
    );
    assert!(model.scale("52 Limonaire").is_some());
    assert!(PipelineHost::scale(&host, "52 Limonaire").is_some());
}

#[test]
fn setting_a_repository_loads_the_in_memory_model() {
    let root = aprint_repository::repository_data_dir();
    let mut binding = crate::SessionBinding::default();
    binding
        .set_repository(Some(root))
        .expect("shipped repository");
    assert!(
        binding
            .scale_names()
            .iter()
            .any(|name| name == "52 Limonaire"),
        "binding scales were {:?}",
        binding.scale_names()
    );
    assert!(binding.scale("52 Limonaire").is_some());
}

#[test]
fn remembering_a_repository_keeps_the_studio_snapshot() {
    let mut binding = crate::SessionBinding::default();
    binding.sync(
        Vec::new(),
        vec![("52 Limonaire Fournier".into(), scale("52 Limonaire", &[60]))],
        None,
    );
    binding.remember_repository(Some(aprint_repository::repository_data_dir()));
    assert_eq!(
        binding.repository(),
        Some(aprint_repository::repository_data_dir())
    );
    assert_eq!(binding.scale_names(), vec!["52 Limonaire".to_string()]);
    assert!(binding.scale("52 Limonaire").is_some());
}

#[test]
fn a_studio_snapshot_lists_scales_stored_on_instruments() {
    let mut binding = crate::SessionBinding::default();
    binding.sync(
        Vec::new(),
        vec![("52 Limonaire Fournier".into(), scale("52 Limonaire", &[60]))],
        None,
    );
    let host = share(binding);
    assert_eq!(
        host.with(|host| host.scale_names()),
        vec!["52 Limonaire".to_string()]
    );
    assert_eq!(
        host.with(|host| host.scale("52 Limonaire"))
            .map(|scale| scale.name().to_string()),
        Some("52 Limonaire".into())
    );
}

#[test]
fn a_book_terminal_loads_the_file() {
    let (fake, host) = fake(OpenOutcome::Shown);
    let mut source = Book::new(scale("duo", &[60, 62]), "tune");
    source
        .add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(1_000)))
        .expect("hole");
    let xml = aprint_formats::write_book(&source).expect("xml");
    let path = std::env::temp_dir().join(format!("aprint-terminal-{}.book", std::process::id()));
    std::fs::write(&path, xml).expect("write");

    let mut graph = Graph::default();
    let entry = graph.add_node(
        Kind::Terminal {
            name: "Score".into(),
            data: DataType::Book,
            entry: true,
            text: path.display().to_string(),
        },
        0.0,
        0.0,
    );
    let open = graph.add_node(
        Kind::OpenBook {
            instrument: "Organ".into(),
        },
        80.0,
        0.0,
    );
    connect(&mut graph, entry, "value", open, "book", &host).expect("link");
    let report = run(&graph, &host, &AtomicBool::new(false));
    let _ = std::fs::remove_file(&path);
    assert!(
        !report
            .lines
            .iter()
            .any(|line| matches!(line, Line::Failed { .. })),
        "{:?}",
        report.lines
    );
    let opened = opened(&fake);
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].0.hole_count(), 1);
    assert_eq!(opened[0].1, "Organ");
}

fn midi_bytes() -> Vec<u8> {
    use midly::num::{u15, u28, u4};
    use midly::{Format, Header, Smf, Timing, TrackEvent, TrackEventKind};
    let channel = u4::new(0);
    let other = u4::new(1);
    let track = vec![
        note_on(0, channel, 60),
        note_on(0, other, 60),
        note_on(0, channel, 61),
        note_off(480, channel, 60),
        note_off(0, other, 60),
        note_off(0, channel, 61),
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(midly::MetaMessage::EndOfTrack),
        },
    ];
    let smf = Smf {
        header: Header::new(Format::SingleTrack, Timing::Metrical(u15::new(480))),
        tracks: vec![track],
    };
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes).unwrap();
    bytes
}

fn note_on(delta: u32, channel: midly::num::u4, key: u8) -> midly::TrackEvent<'static> {
    use midly::num::{u28, u7};
    use midly::{MidiMessage, TrackEvent, TrackEventKind};
    TrackEvent {
        delta: u28::new(delta),
        kind: TrackEventKind::Midi {
            channel,
            message: MidiMessage::NoteOn {
                key: u7::new(key),
                vel: u7::new(80),
            },
        },
    }
}

#[test]
fn a_book_script_check_names_the_line_and_does_not_run() {
    let err = crate::check_book_script("function run(\n").expect_err("syntax");
    assert!(err.contains("script"), "{err}");
    let report = crate::check_book_script(
        r#"
        function parameters()
            return { { name = "shift_us", label = "Shift", type = "integer", default = 5 } }
        end
        function run(book, parameters)
            error("must not run during check")
        end
        "#,
    )
    .expect("check");
    assert_eq!(report.parameters.len(), 1);
    assert_eq!(report.parameters[0].name, "shift_us");
    assert!(crate::check_book_script("function title() return 'x' end").is_err());
}

#[test]
fn a_book_script_shifts_holes_and_a_failure_returns_no_effect() {
    let gamut = scale("Organ", &[60, 62]);
    let mut book = Book::new(gamut, "Tune");
    book.add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(1000)))
        .unwrap();
    book.add_hole(Hole::new(TrackIndex(0), TimeUs(500), TimeUs(1000)))
        .unwrap();
    let host = share(FolderHost::default());
    let source = r#"
        function parameters()
            return { { name = "shift_us", type = "integer", default = 10 } }
        end
        function run(book, parameters)
            local shifted = {}
            for _, note in ipairs(book:holes()) do
                shifted[#shifted + 1] = hole(note:track(), note:start() + parameters.shift_us, note:length())
            end
            print("moved", #shifted)
            return { replace_holes = shifted }
        end
    "#;
    let report = crate::check_book_script(source).expect("check");
    let ran =
        crate::run_book_script(source, &book, &[], None, &report.parameters, &host).expect("run");
    assert_eq!(ran.printed, vec!["moved\t2".to_string()]);
    let crate::BookEffect::ReplaceHoles(holes) = ran.effect else {
        panic!("expected holes");
    };
    assert_eq!(holes[0].start, TimeUs(10));
    assert_eq!(holes[1].start, TimeUs(510));

    let broken = "function run() error('nope') end";
    let err = crate::run_book_script(broken, &book, &[], None, &[], &host).expect_err("run");
    assert!(err.contains("nope"), "{err}");

    let select = "function run() return { replace_selection = { hole(0, 0, 10) } } end";
    let err = crate::run_book_script(select, &book, &[], None, &[], &host).expect_err("selection");
    assert!(err.contains("selection"), "{err}");
}

#[test]
fn a_stopped_book_script_returns_no_effect() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    let gamut = scale("Organ", &[60]);
    let book = Book::new(gamut, "Tune");
    let host = share(FolderHost::default());
    let cancel = Arc::new(AtomicBool::new(true));
    let source = "function run() while true do end end";
    let err = crate::run_book_script_limited(
        source,
        &book,
        &[],
        None,
        &[],
        &host,
        crate::BookScriptLimit {
            cancel: &cancel,
            budget: Duration::from_secs(5),
        },
    )
    .expect_err("stop");
    assert!(err.contains("stopped"), "{err}");
    cancel.store(false, Ordering::Relaxed);
    let err = crate::run_book_script_limited(
        source,
        &book,
        &[],
        None,
        &[],
        &host,
        crate::BookScriptLimit {
            cancel: &cancel,
            budget: Duration::from_millis(0),
        },
    )
    .expect_err("budget");
    assert!(err.contains("5 seconds"), "{err}");
}

#[test]
fn holes_merge_matches_the_kernel_merge() {
    let gamut = scale("Organ", &[60]);
    let mut book = Book::new(gamut, "Tune");
    let first = Hole::new(TrackIndex(0), TimeUs(0), TimeUs(1000));
    let second = Hole::new(TrackIndex(0), TimeUs(1000), TimeUs(500));
    book.add_hole(first).unwrap();
    book.add_hole(second).unwrap();
    let mut merged = book.clone();
    aprint_kernel::merge_overlaps(&mut merged).unwrap();
    let host = share(FolderHost::default());
    let source = r#"
        function run(book)
            return { replace_holes = holes_merge(book:holes()) }
        end
    "#;
    let ran = crate::run_book_script(source, &book, &[], None, &[], &host).expect("merge");
    let crate::BookEffect::ReplaceHoles(holes) = ran.effect else {
        panic!("expected holes");
    };
    let kept: Vec<_> = merged.holes().into_iter().map(|(_, hole)| hole).collect();
    assert_eq!(holes, kept);
    assert_eq!(holes.len(), 1);
    assert_eq!(holes[0].length, TimeUs(1500));
}

#[test]
fn the_52_limonaire_example_builds_a_book_from_midi() {
    let root = aprint_repository::repository_data_dir();
    let models = root.join("../models");
    let model = models.join("midi-to-52-limonaire.model");
    let midi = models.join("52-limonaire-example.mid");
    if !midi.is_file() {
        return;
    }
    let host = share(FolderHost::new(Some(root)));
    let text = std::fs::read_to_string(&model).expect("example model");
    let mut graph = crate::read_graph(&text).expect("read model");
    let node = graph.node_mut(1).expect("midi file terminal");
    let Kind::Terminal { text: path, .. } = &mut node.kind else {
        panic!("node 1 is the midi file terminal");
    };
    *path = midi.display().to_string();
    let issues = check(&graph, &host);
    assert!(issues.is_empty(), "{issues:?}");
    let report = run(&graph, &host, &AtomicBool::new(false));
    assert!(
        report
            .lines
            .iter()
            .any(|line| matches!(line, Line::StoredBook)),
        "{:?}",
        report.lines
    );
    assert!(
        !report
            .lines
            .iter()
            .any(|line| matches!(line, Line::Failed { .. } | Line::ModelHasErrors)),
        "{:?}",
        report.lines
    );
}

fn note_off(delta: u32, channel: midly::num::u4, key: u8) -> midly::TrackEvent<'static> {
    use midly::num::{u28, u7};
    use midly::{MidiMessage, TrackEvent, TrackEventKind};
    TrackEvent {
        delta: u28::new(delta),
        kind: TrackEventKind::Midi {
            channel,
            message: MidiMessage::NoteOff {
                key: u7::new(key),
                vel: u7::new(0),
            },
        },
    }
}

#[test]
fn a_graph_in_json_says_what_does_not_fit() {
    use crate::{graph_from_json, graph_json};
    use serde_json::json;

    let host = share(FolderHost::default());
    let script = crate::basic_script();
    let boxes = json!([
        { "id": "file", "kind": "terminal", "data": "file", "text": "tune.mid" },
        { "id": "midi", "kind": "midi_file" },
        { "id": "box", "kind": "script", "source": script },
    ]);
    let links = json!([{ "from": "file.value", "to": "midi.file" }]);
    let graph = graph_from_json(&boxes, &links, &host).expect("graph");
    let shown = graph_json(&graph, &host);
    assert_eq!(shown["boxes"].as_array().map(Vec::len), Some(3));
    assert_eq!(shown["links"].as_array().map(Vec::len), Some(1));
    assert!(graph.nodes()[1].x > graph.nodes()[0].x);

    for (links, expected) in [
        (
            json!([{ "from": "file.value", "to": "midi.nothing" }]),
            "port",
        ),
        (
            json!([{ "from": "file.value", "to": "other.file" }]),
            "other",
        ),
        (
            json!([{ "from": "file.value", "to": "box.in" }]),
            "types differ",
        ),
        (json!([{ "from": "file", "to": "midi.file" }]), "box.port"),
    ] {
        let err = graph_from_json(&boxes, &links, &host).unwrap_err();
        assert!(err.contains(expected), "{err}");
    }
    let broken = json!([{ "id": "box", "kind": "script", "source": "function run(" }]);
    assert!(graph_from_json(&broken, &json!([]), &host)
        .unwrap_err()
        .contains("box box"));
}

#[test]
fn a_book_script_reads_the_tempo_and_the_time_signature() {
    let (_, host) = fake(OpenOutcome::Shown);
    let mut book = Book::new(scale("duo", &[60, 62]), "tune");
    let source = r#"
        function run(book)
            local tempos, meters = book:tempos(), book:signatures()
            if #tempos == 0 then return { replace_holes = {} } end
            local bar = tempos[1].crotchet * 4 * meters[1].numerator // meters[1].denominator
            return { replace_holes = { hole(0, tempos[1].start + bar, 1000) } }
        end
    "#;
    let empty = crate::run_book_script(source, &book, &[], None, &[], &host).expect("run");
    assert!(matches!(empty.effect, crate::BookEffect::ReplaceHoles(holes) if holes.is_empty()));

    book.add_event(
        TimeUs(0),
        aprint_kernel::Event::Tempo {
            crotchet: TimeUs(500_000),
        },
    );
    book.add_event(
        TimeUs(0),
        aprint_kernel::Event::Signature {
            numerator: 6,
            denominator: 8,
        },
    );
    let ran = crate::run_book_script(source, &book, &[], None, &[], &host).expect("run");
    let crate::BookEffect::ReplaceHoles(holes) = ran.effect else {
        panic!("holes");
    };
    assert_eq!(holes[0].start, TimeUs(1_500_000));
}
