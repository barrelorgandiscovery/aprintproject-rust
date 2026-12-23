//! The two graphs the model editor can start from.

use crate::model::{connect, DataType, Graph, Kind};

/// A script that reads a book file. The book-change template uses it.
pub fn book_script() -> &'static str {
    r#"
function label()
    return "Read book"
end

function ports()
    return {
        { name = "file", direction = "in", type = "file", optional = false },
        { name = "book", direction = "out", type = "book", optional = false },
    }
end

function run(inputs)
    return { book = book_read(inputs.file) }
end
"#
}

/// Ports for a new script box, before the user replaces them.
pub fn basic_script() -> &'static str {
    r#"
function label()
    return "Script Box"
end

function ports()
    return {
        { name = "in", direction = "in", type = "book", optional = false },
        { name = "out", direction = "out", type = "holes", optional = true },
    }
end

function run(inputs)
    return { out = book_holes(inputs["in"]) }
end
"#
}

/// Entry file, MIDI reader, MIDI distributor, then an unconfigured concentrator
/// and open-book block. The note outputs are left unlinked.
pub fn midi_load() -> Graph {
    let mut graph = Graph::default();
    let entry = graph.add_node(
        Kind::Terminal {
            name: "Input Midi File".into(),
            data: DataType::File,
            entry: true,
            text: String::new(),
        },
        40.0,
        40.0,
    );
    let reader = graph.add_node(Kind::MidiFile, 280.0, 40.0);
    let distributor = graph.add_node(
        Kind::MidiDistributor {
            first: 0,
            last: 127,
            channels: String::new(),
        },
        520.0,
        40.0,
    );
    let concentrator = graph.add_node(
        Kind::Concentrator {
            scale: String::new(),
        },
        280.0,
        220.0,
    );
    let open = graph.add_node(
        Kind::OpenBook {
            instrument: String::new(),
        },
        520.0,
        220.0,
    );
    let host = crate::share(crate::FolderHost::default());
    let _ = connect(&mut graph, entry, "value", reader, "file", &host);
    let _ = connect(&mut graph, reader, "events", distributor, "midi", &host);
    let _ = connect(&mut graph, concentrator, "book", open, "book", &host);
    graph
}

/// MIDI import graph: the file, the current placement, and the instrument.
///
/// Note keys are wired to the tracks chosen by `options`, including octave
/// folding and doubling. The person can then move a wire in the model editor.
pub fn midi_import_graph(
    file_path: &str,
    scale: &aprint_kernel::Scale,
    instrument: &str,
    options: &aprint_formats::MidiImportOptions,
    notes: &[aprint_formats::MidiNote],
    host: &crate::HostHandle,
) -> Result<Graph, String> {
    let mut graph = Graph::default();
    let entry = graph.add_node(
        Kind::Terminal {
            name: "Input Midi File".into(),
            data: DataType::File,
            entry: true,
            text: file_path.to_string(),
        },
        40.0,
        80.0,
    );
    let reader = graph.add_node(Kind::MidiFile, 280.0, 80.0);
    connect(&mut graph, entry, "value", reader, "file", host).map_err(|err| format!("{err:?}"))?;

    let pitched: Vec<u8> = notes
        .iter()
        .filter(|note| note.channel != 9)
        .map(|note| note.key)
        .collect();
    let drums: Vec<u8> = notes
        .iter()
        .filter(|note| note.channel == 9)
        .map(|note| note.key)
        .collect();

    let mut note_dist = None;
    if let (Some(first), Some(last)) =
        (pitched.iter().min().copied(), pitched.iter().max().copied())
    {
        let channels = (0u8..16)
            .filter(|channel| *channel != 9)
            .map(|channel| channel.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let id = graph.add_node(
            Kind::MidiDistributor {
                first,
                last,
                channels,
            },
            540.0,
            40.0,
        );
        connect(&mut graph, reader, "events", id, "midi", host)
            .map_err(|err| format!("{err:?}"))?;
        note_dist = Some(id);
    }
    let mut drum_dist = None;
    if let (Some(first), Some(last)) = (drums.iter().min().copied(), drums.iter().max().copied()) {
        let id = graph.add_node(
            Kind::MidiDistributor {
                first,
                last,
                channels: "9".into(),
            },
            540.0,
            280.0,
        );
        connect(&mut graph, reader, "events", id, "midi", host)
            .map_err(|err| format!("{err:?}"))?;
        drum_dist = Some(id);
    }

    let concentrator = graph.add_node(
        Kind::Concentrator {
            scale: scale.name().to_string(),
        },
        860.0,
        80.0,
    );
    let open = graph.add_node(
        Kind::OpenBook {
            instrument: instrument.to_string(),
        },
        1140.0,
        80.0,
    );
    connect(&mut graph, concentrator, "book", open, "book", host)
        .map_err(|err| format!("{err:?}"))?;

    let fit = aprint_formats::fit_midi(notes, scale, options.clone());
    let mut wired = std::collections::HashSet::new();
    for place in &fit.places {
        let Some(dist) = (if place.channel == 9 {
            drum_dist
        } else {
            note_dist
        }) else {
            continue;
        };
        for track in &place.tracks {
            let key = (dist, place.key, track.0);
            if !wired.insert(key) {
                continue;
            }
            let _ = connect(
                &mut graph,
                dist,
                &place.key.to_string(),
                concentrator,
                &track.0.to_string(),
                host,
            );
        }
    }
    Ok(graph)
}

/// A book file, a script that reads it, an unconfigured distributor, then an
/// unconfigured concentrator and open-book block.
pub fn book_change() -> Graph {
    let mut graph = Graph::default();
    let entry = graph.add_node(
        Kind::Terminal {
            name: "Fichier book en entrée".into(),
            data: DataType::File,
            entry: true,
            text: String::new(),
        },
        40.0,
        40.0,
    );
    let script = graph.add_node(
        Kind::Script {
            source: book_script().into(),
        },
        300.0,
        40.0,
    );
    let distributor = graph.add_node(
        Kind::Distributor {
            scale: String::new(),
        },
        560.0,
        40.0,
    );
    let concentrator = graph.add_node(
        Kind::Concentrator {
            scale: String::new(),
        },
        300.0,
        220.0,
    );
    let open = graph.add_node(
        Kind::OpenBook {
            instrument: String::new(),
        },
        560.0,
        220.0,
    );
    let host = crate::share(crate::FolderHost::default());
    let _ = connect(&mut graph, entry, "value", script, "file", &host);
    let _ = connect(&mut graph, script, "book", distributor, "book", &host);
    let _ = connect(&mut graph, concentrator, "book", open, "book", &host);
    graph
}
