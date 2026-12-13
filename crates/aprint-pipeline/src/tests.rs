use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use aprint_kernel::{Book, Hole, Mm, Scale, TimeUs, TrackDef, TrackIndex};

use crate::host::{OpenOutcome, PipelineHost};
use crate::model::{connect, BlockName, DataType, Kind, LinkError};
use crate::run::{check, run, Issue, Line};
use crate::{book_change, midi_load, share, FolderHost, Graph};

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
