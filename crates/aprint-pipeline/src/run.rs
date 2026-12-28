//! Check, schedule, and run a graph.
//!
//! Only boxes that lead to a sink are run. A box that leads nowhere is left
//! out, and that is not an error. A required input with no link, or a box
//! whose configuration is empty or rejected, stops the run before it starts.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use aprint_kernel::{Book, Hole, TimeUs, TrackIndex};

use crate::host::{HostHandle, OpenOutcome};
use crate::midi_events::read_midi;
use crate::model::{parse_channels, BlockName, Direction, Graph, Kind};
use crate::script;
use crate::value::Value;

/// Why a graph is not ready to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Issue {
    InputUnconnected { port: String, block: BlockName },
    NotConfigured { block: BlockName },
    NoInstrument { block: BlockName },
}

impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InputUnconnected { port, block } => {
                write!(f, "Parameter {port} in {block} is not connected")
            }
            Self::NotConfigured { block } => write!(f, "Step {block} is not configured"),
            Self::NoInstrument { .. } => write!(f, "no instrument selected"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    ExecuteModel,
    Issue(Issue),
    ModelHasErrors,
    Start,
    Executing(BlockName),
    Executed(BlockName),
    Printed(String),
    End { seconds: f64 },
    Failed { block: BlockName, message: String },
    Cancelled,
    StoredBook,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub lines: Vec<Line>,
    pub previews: Vec<(u64, String)>,
}

/// Problems that stop a run. A box that leads nowhere is not listed.
pub fn check(graph: &Graph, host: &HostHandle) -> Vec<Issue> {
    let kept = scheduled(graph, host);
    let mut issues = Vec::new();
    for node in graph.nodes() {
        if !kept.contains(&node.id) {
            continue;
        }
        let name = node.kind.block_name(host);
        match node.kind.configured(host) {
            Err(crate::model::ConfigFault::MissingInstrument) => {
                issues.push(Issue::NoInstrument {
                    block: name.clone(),
                });
            }
            Err(_) => issues.push(Issue::NotConfigured {
                block: name.clone(),
            }),
            Ok(()) => {}
        }
        let Ok(ports) = node.kind.ports(host) else {
            continue;
        };
        for port in ports {
            if port.direction != Direction::In || port.optional {
                continue;
            }
            let linked = graph
                .links()
                .iter()
                .any(|link| link.to_node == node.id && link.to_port == port.name);
            if !linked {
                issues.push(Issue::InputUnconnected {
                    port: port.label.clone(),
                    block: name.clone(),
                });
            }
        }
    }
    issues
}

/// Runs the boxes that lead to a sink. `cancel` is read between boxes.
pub fn run(graph: &Graph, host: &HostHandle, cancel: &AtomicBool) -> Report {
    let mut lines = vec![Line::ExecuteModel];
    let issues = check(graph, host);
    if !issues.is_empty() {
        for issue in issues {
            lines.push(Line::Issue(issue));
        }
        lines.push(Line::ModelHasErrors);
        return Report {
            lines,
            previews: Vec::new(),
        };
    }

    lines.push(Line::Start);
    let started = Instant::now();
    let order = schedule_order(graph, host);
    let mut produced: HashMap<(u64, String), Value> = HashMap::new();
    let mut previews = Vec::new();

    for id in order {
        if cancel.load(Ordering::Relaxed) {
            lines.push(Line::Cancelled);
            return Report { lines, previews };
        }
        let Some(node) = graph.node(id) else {
            continue;
        };
        let block = node.kind.block_name(host);
        lines.push(Line::Executing(block.clone()));
        let inputs = gather_inputs(graph, id, &produced);
        match execute_node(&node.kind, &inputs, host) {
            Ok(step) => {
                for printed in step.printed {
                    lines.push(Line::Printed(printed));
                }
                if step.stored {
                    lines.push(Line::StoredBook);
                }
                if let Some(preview) = step.preview {
                    previews.push((id, preview));
                }
                for (port, value) in step.outputs {
                    produced.insert((id, port), value);
                }
                lines.push(Line::Executed(block));
            }
            Err(message) => {
                lines.push(Line::Failed { block, message });
                return Report { lines, previews };
            }
        }
    }

    lines.push(Line::End {
        seconds: started.elapsed().as_secs_f64(),
    });
    Report { lines, previews }
}

struct Step {
    outputs: HashMap<String, Value>,
    printed: Vec<String>,
    preview: Option<String>,
    stored: bool,
}

fn execute_node(
    kind: &Kind,
    inputs: &HashMap<String, Value>,
    host: &HostHandle,
) -> Result<Step, String> {
    let mut outputs = HashMap::new();
    let mut printed = Vec::new();
    let mut preview = None;
    let mut stored = false;
    match kind {
        Kind::Terminal {
            entry: true,
            data,
            text,
            ..
        } => {
            outputs.insert("value".into(), entry_value(*data, text, host)?);
        }
        Kind::Terminal { entry: false, .. } => {
            let value = inputs.get("value").cloned().unwrap_or(Value::Empty);
            preview = Some(value.preview());
        }
        Kind::MidiFile => {
            let Value::File(path) = inputs.get("file").cloned().unwrap_or(Value::Empty) else {
                return Err("the MIDI file input is empty".into());
            };
            let bytes = fs::read(&path)
                .map_err(|err| format!("Could not read {}: {err}", path.display()))?;
            outputs.insert("events".into(), Value::Midi(read_midi(&bytes)?));
        }
        Kind::Concentrator { .. } => {
            let Ok(ports) = kind.ports(host) else {
                return Err("the concentrator scale is missing".into());
            };
            let mut holes = Vec::new();
            for port in ports {
                if port.direction != Direction::In {
                    continue;
                }
                let Ok(track) = port.name.parse::<u16>() else {
                    continue;
                };
                for mut hole in inputs.get(&port.name).map(Value::holes).unwrap_or_default() {
                    hole.track = TrackIndex(track);
                    holes.push(hole);
                }
            }
            outputs.insert("book".into(), Value::Holes(holes));
        }
        Kind::Distributor { .. } => {
            let incoming = inputs.get("book").cloned().unwrap_or(Value::Empty);
            if !incoming.is_nothing() {
                let holes = incoming.holes();
                let Ok(ports) = kind.ports(host) else {
                    return Err("the distributor scale is missing".into());
                };
                for port in ports {
                    if port.direction != Direction::Out {
                        continue;
                    }
                    let Ok(track) = port.name.parse::<u16>() else {
                        continue;
                    };
                    let on_track: Vec<Hole> = holes
                        .iter()
                        .copied()
                        .filter(|hole| hole.track.0 == track)
                        .collect();
                    outputs.insert(port.name, Value::Holes(on_track));
                }
            }
        }
        Kind::MidiDistributor {
            first,
            last,
            channels,
        } => {
            let accepted = parse_channels(channels)
                .map_err(|_| "the channel list is not made of numbers".to_string())?;
            let notes = match inputs.get("midi") {
                Some(Value::Midi(file)) => file.notes().to_vec(),
                _ => Vec::new(),
            };
            let mut by_note: HashMap<u8, Vec<Hole>> = HashMap::new();
            for note in notes {
                if note.note < *first || note.note > *last {
                    continue;
                }
                if let Some(channels) = &accepted {
                    if !channels.contains(&note.channel) {
                        continue;
                    }
                }
                by_note.entry(note.note).or_default().push(Hole {
                    track: TrackIndex(0),
                    start: TimeUs(note.start_us),
                    length: TimeUs(note.length_us),
                });
            }
            for note in *first..=*last {
                outputs.insert(
                    note.to_string(),
                    Value::Holes(by_note.remove(&note).unwrap_or_default()),
                );
            }
        }
        Kind::OpenBook { instrument } => {
            let incoming = inputs.get("book").cloned().unwrap_or(Value::Empty);
            if !incoming.is_nothing()
                && open_value(host, &incoming, instrument)? == OpenOutcome::Stored
            {
                stored = true;
            }
        }
        Kind::Script { source } => {
            let produced = script::execute(source, inputs, host)?;
            printed = produced.printed;
            outputs = produced.values;
        }
    }
    Ok(Step {
        outputs,
        printed,
        preview,
        stored,
    })
}

fn entry_value(
    data: crate::model::DataType,
    text: &str,
    host: &HostHandle,
) -> Result<Value, String> {
    use crate::model::DataType;
    match data {
        DataType::Text => Ok(Value::Text(text.to_string())),
        DataType::File => Ok(Value::File(std::path::PathBuf::from(text))),
        DataType::Integer => text
            .trim()
            .parse()
            .map(Value::Integer)
            .map_err(|_| format!("'{text}' is not an integer")),
        DataType::Decimal => text
            .trim()
            .parse()
            .map(Value::Decimal)
            .map_err(|_| format!("'{text}' is not a decimal")),
        DataType::Bool => match text.trim() {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            _ => Err(format!("'{text}' is not yes or no")),
        },
        DataType::Scale => host
            .with(|host| host.scale(text.trim()))
            .map(Value::Scale)
            .ok_or_else(|| format!("scale {text} not found")),
        DataType::Book => {
            let path = text.trim();
            if path.is_empty() {
                return Ok(Value::Empty);
            }
            host.with(|host| host.read_book(std::path::Path::new(path)))
                .map(|book| Value::Book(Box::new(book)))
        }
        DataType::Holes | DataType::Midi | DataType::BookOrHoles => Ok(Value::Empty),
    }
}

/// Opens `value` on `instrument`. Events on an incoming book are not copied.
/// Nothing on the input returns [`OpenOutcome::Shown`] without opening a window.
pub(crate) fn open_value(
    host: &HostHandle,
    value: &Value,
    instrument: &str,
) -> Result<OpenOutcome, String> {
    if value.is_nothing() {
        return Ok(OpenOutcome::Shown);
    }
    if instrument.trim().is_empty() {
        return Err("no instrument selected".into());
    }
    let scale = host.with(|host| host.instrument_scale(instrument))?;
    let holes = value.holes();
    let mut book = Book::new(scale, "");
    for hole in holes {
        if usize::from(hole.track.0) >= book.scale().tracks().len() {
            continue;
        }
        book.add_hole(hole).map_err(|err| err.to_string())?;
    }
    host.with(|host| host.open_book(book, instrument))
}

fn gather_inputs(
    graph: &Graph,
    node: u64,
    produced: &HashMap<(u64, String), Value>,
) -> HashMap<String, Value> {
    let mut links: Vec<&crate::model::Link> = graph
        .links()
        .iter()
        .filter(|link| link.to_node == node)
        .collect();
    links.sort_by_key(|link| source_rank(graph, link.from_node));
    let mut inputs = HashMap::new();
    for link in links {
        if let Some(value) = produced.get(&(link.from_node, link.from_port.clone())) {
            match (inputs.get(&link.to_port), value) {
                (Some(Value::Holes(existing)), Value::Holes(more)) => {
                    let mut merged = existing.clone();
                    merged.extend(more.iter().copied());
                    inputs.insert(link.to_port.clone(), Value::Holes(merged));
                }
                _ => {
                    inputs.insert(link.to_port.clone(), value.clone());
                }
            }
        }
    }
    inputs
}

fn source_rank(graph: &Graph, id: u64) -> (i32, u64) {
    (depth_of(graph, id), id)
}

/// Boxes that lead to a sink, producers before consumers. Same depth follows box id.
pub fn schedule_order(graph: &Graph, host: &HostHandle) -> Vec<u64> {
    let kept = scheduled(graph, host);
    let mut ids: Vec<u64> = kept.iter().copied().collect();
    ids.sort_by_key(|id| (depth_of(graph, *id), *id));
    ids
}

fn scheduled(graph: &Graph, host: &HostHandle) -> HashSet<u64> {
    let mut kept = HashSet::new();
    for node in graph.nodes() {
        if is_sink(node, host) {
            walk_upstream(graph, node.id, &mut kept);
        }
    }
    kept
}

fn is_sink(node: &crate::model::Node, host: &HostHandle) -> bool {
    match &node.kind {
        Kind::OpenBook { .. } => true,
        Kind::Terminal { entry: false, .. } => true,
        Kind::Script { source } => match script::ports(source, host) {
            Ok(ports) => {
                ports.iter().any(|port| port.direction == Direction::In)
                    && ports.iter().all(|port| port.direction != Direction::Out)
            }
            Err(_) => false,
        },
        _ => false,
    }
}

fn walk_upstream(graph: &Graph, id: u64, kept: &mut HashSet<u64>) {
    if !kept.insert(id) {
        return;
    }
    for link in graph.links() {
        if link.to_node == id {
            walk_upstream(graph, link.from_node, kept);
        }
    }
}

pub(crate) fn depth_of(graph: &Graph, id: u64) -> i32 {
    fn walk(graph: &Graph, id: u64, seen: &mut HashSet<u64>) -> i32 {
        if !seen.insert(id) {
            return 1;
        }
        let mut max_parent = 0;
        for link in graph.links() {
            if link.to_node == id {
                max_parent = max_parent.max(walk(graph, link.from_node, seen));
            }
        }
        max_parent + 1
    }
    walk(graph, id, &mut HashSet::new())
}
