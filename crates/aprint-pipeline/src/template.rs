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
