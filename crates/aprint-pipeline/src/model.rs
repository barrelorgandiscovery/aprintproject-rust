//! Boxes, dynamic ports, and the links between them.

use std::fmt;

use aprint_kernel::{midi_label, TrackDef};
use serde::{Deserialize, Serialize};

use crate::host::HostHandle;
use crate::script;

/// Value that may travel across a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataType {
    Text,
    Integer,
    Decimal,
    Bool,
    Scale,
    Book,
    File,
    Holes,
    Midi,
    /// A book or a list of holes. Both are accepted.
    BookOrHoles,
}

impl DataType {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "text" => Self::Text,
            "integer" => Self::Integer,
            "decimal" => Self::Decimal,
            "bool" => Self::Bool,
            "scale" => Self::Scale,
            "book" => Self::Book,
            "file" => Self::File,
            "holes" => Self::Holes,
            "midi" => Self::Midi,
            "book_or_holes" => Self::BookOrHoles,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Integer => "integer",
            Self::Decimal => "decimal",
            Self::Bool => "bool",
            Self::Scale => "scale",
            Self::Book => "book",
            Self::File => "file",
            Self::Holes => "holes",
            Self::Midi => "midi",
            Self::BookOrHoles => "book_or_holes",
        }
    }

    /// Whether a value of `incoming` may be written into a port of this type.
    pub fn accepts(self, incoming: Self) -> bool {
        self == incoming
            || matches!(
                (self, incoming),
                (Self::BookOrHoles, Self::Book | Self::Holes)
            )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    In,
    Out,
}

/// One connection point on a box. The name stays stable when the label changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Port {
    pub name: String,
    pub label: String,
    pub direction: Direction,
    pub ty: DataType,
    pub optional: bool,
}

/// Name shown on the box and in the execution log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockName {
    MidiFile,
    Concentrator { scale: String },
    Distributor { scale: String },
    MidiDistributor,
    OpenBook,
    Terminal { name: String },
    Script { label: String },
}

impl BlockName {
    pub fn english(&self) -> String {
        match self {
            Self::MidiFile => "Midi File Reading".into(),
            Self::Concentrator { scale } if scale.is_empty() => "Concentrator".into(),
            Self::Concentrator { scale } => format!("Concentrator-{scale}"),
            Self::Distributor { scale } if scale.is_empty() => "Distributor".into(),
            Self::Distributor { scale } => format!("Distributor-{scale}"),
            Self::MidiDistributor => "Midi Distributor".into(),
            Self::OpenBook => "Open VirtualBook in Frame".into(),
            Self::Terminal { name } if name.is_empty() => "Terminal".into(),
            Self::Terminal { name } => name.clone(),
            Self::Script { label } if label.is_empty() => "Script Box".into(),
            Self::Script { label } => label.clone(),
        }
    }
}

impl fmt::Display for BlockName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.english())
    }
}

/// What a box computes. Ports are derived from this and from the host.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Kind {
    Terminal {
        name: String,
        data: DataType,
        entry: bool,
        text: String,
    },
    MidiFile,
    Concentrator {
        scale: String,
    },
    Distributor {
        scale: String,
    },
    MidiDistributor {
        first: u8,
        last: u8,
        channels: String,
    },
    OpenBook {
        instrument: String,
    },
    Script {
        source: String,
    },
}

impl Kind {
    pub fn block_name(&self, host: &HostHandle) -> BlockName {
        match self {
            Self::Terminal { name, .. } => BlockName::Terminal { name: name.clone() },
            Self::MidiFile => BlockName::MidiFile,
            Self::Concentrator { scale } => BlockName::Concentrator {
                scale: scale.clone(),
            },
            Self::Distributor { scale } => BlockName::Distributor {
                scale: scale.clone(),
            },
            Self::MidiDistributor { .. } => BlockName::MidiDistributor,
            Self::OpenBook { .. } => BlockName::OpenBook,
            Self::Script { source } => BlockName::Script {
                label: script::label(source, host).unwrap_or_default(),
            },
        }
    }

    pub fn ports(&self, host: &HostHandle) -> Result<Vec<Port>, String> {
        Ok(match self {
            Self::Terminal {
                name, data, entry, ..
            } => vec![Port {
                name: "value".into(),
                label: name.clone(),
                direction: if *entry {
                    Direction::Out
                } else {
                    Direction::In
                },
                ty: *data,
                optional: false,
            }],
            Self::MidiFile => vec![
                Port {
                    name: "file".into(),
                    label: "File".into(),
                    direction: Direction::In,
                    ty: DataType::File,
                    optional: false,
                },
                Port {
                    name: "events".into(),
                    label: "Events".into(),
                    direction: Direction::Out,
                    ty: DataType::Midi,
                    optional: true,
                },
            ],
            Self::Concentrator { scale } => concentrator_ports(scale, host),
            Self::Distributor { scale } => distributor_ports(scale, host),
            Self::MidiDistributor {
                first,
                last,
                channels,
            } => midi_distributor_ports(*first, *last, channels)?,
            Self::OpenBook { .. } => vec![Port {
                name: "book".into(),
                label: "Virtual Book".into(),
                direction: Direction::In,
                ty: DataType::BookOrHoles,
                optional: false,
            }],
            Self::Script { source } => script::ports(source, host)?,
        })
    }

    /// Empty or rejected configuration. A resolved scale and a compiling script pass.
    pub fn configured(&self, host: &HostHandle) -> Result<(), ConfigFault> {
        match self {
            Self::Terminal { name, .. } => {
                if name.trim().is_empty() {
                    Err(ConfigFault::MissingName)
                } else {
                    Ok(())
                }
            }
            Self::MidiFile => Ok(()),
            Self::Concentrator { scale } | Self::Distributor { scale } => {
                if scale.is_empty() || host.with(|host| host.scale(scale)).is_none() {
                    Err(ConfigFault::MissingScale)
                } else {
                    Ok(())
                }
            }
            Self::MidiDistributor {
                first,
                last,
                channels,
            } => {
                if first > last {
                    return Err(ConfigFault::BadChannels);
                }
                parse_channels(channels)
                    .map(|_| ())
                    .map_err(|_| ConfigFault::BadChannels)
            }
            Self::OpenBook { instrument } => {
                if instrument.trim().is_empty() {
                    Err(ConfigFault::MissingInstrument)
                } else {
                    Ok(())
                }
            }
            Self::Script { source } => script::ports(source, host)
                .map(|_| ())
                .map_err(ConfigFault::Script),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigFault {
    MissingName,
    MissingScale,
    MissingInstrument,
    BadChannels,
    Script(String),
}

fn concentrator_ports(scale_name: &str, host: &HostHandle) -> Vec<Port> {
    let mut ports = vec![Port {
        name: "book".into(),
        label: "Virtual Book".into(),
        direction: Direction::Out,
        ty: DataType::BookOrHoles,
        optional: true,
    }];
    if let Some(scale) = host.with(|host| host.scale(scale_name)) {
        for (index, track) in scale.tracks().iter().enumerate() {
            let number = index + 1;
            ports.push(Port {
                name: index.to_string(),
                label: format!("Track {number} {}", track_caption(track)),
                direction: Direction::In,
                ty: DataType::Holes,
                optional: true,
            });
        }
    }
    ports
}

fn distributor_ports(scale_name: &str, host: &HostHandle) -> Vec<Port> {
    let mut ports = vec![Port {
        name: "book".into(),
        label: "Virtual Book".into(),
        direction: Direction::In,
        ty: DataType::BookOrHoles,
        optional: false,
    }];
    if let Some(scale) = host.with(|host| host.scale(scale_name)) {
        for (index, track) in scale.tracks().iter().enumerate() {
            let number = index + 1;
            ports.push(Port {
                name: index.to_string(),
                label: format!("Track {number}-{}", track_caption(track)),
                direction: Direction::Out,
                ty: DataType::Holes,
                optional: true,
            });
        }
    }
    ports
}

fn midi_distributor_ports(first: u8, last: u8, channels: &str) -> Result<Vec<Port>, String> {
    parse_channels(channels).map_err(|_| "the channel list is not made of numbers".to_string())?;
    if first > last {
        return Err("the first note is after the last note".into());
    }
    let mut ports = vec![Port {
        name: "midi".into(),
        label: "Midi In".into(),
        direction: Direction::In,
        ty: DataType::Midi,
        optional: false,
    }];
    for note in first..=last {
        ports.push(Port {
            name: note.to_string(),
            label: format!("{}({note})", midi_label(i32::from(note))),
            direction: Direction::Out,
            ty: DataType::Holes,
            optional: true,
        });
    }
    Ok(ports)
}

pub fn parse_channels(text: &str) -> Result<Option<Vec<u8>>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let mut channels = Vec::new();
    for part in text.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(());
        }
        channels.push(part.parse::<u8>().map_err(|_| ())?);
    }
    Ok(Some(channels))
}

fn track_caption(track: &TrackDef) -> String {
    match track {
        TrackDef::Note { midi, .. } | TrackDef::Percussion { midi, .. } => {
            midi_label(i32::from(*midi))
        }
        TrackDef::RegisterStart { stop, .. } => stop.clone(),
        TrackDef::RegisterReset { group, .. } => group.clone(),
        TrackDef::Silent => "-".into(),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: u64,
    pub x: f32,
    pub y: f32,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub id: u64,
    pub from_node: u64,
    pub from_port: String,
    pub to_node: u64,
    pub to_port: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    nodes: Vec<Node>,
    links: Vec<Link>,
    next_id: u64,
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            links: Vec::new(),
            next_id: 1,
        }
    }
}

impl Graph {
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn links(&self) -> &[Link] {
        &self.links
    }

    pub fn node(&self, id: u64) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub fn node_mut(&mut self, id: u64) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    pub fn add_node(&mut self, kind: Kind, x: f32, y: f32) -> u64 {
        let id = self.allocate();
        self.nodes.push(Node { id, x, y, kind });
        id
    }

    pub fn remove_node(&mut self, id: u64) {
        self.nodes.retain(|node| node.id != id);
        self.links
            .retain(|link| link.from_node != id && link.to_node != id);
    }

    pub fn remove_link(&mut self, id: u64) {
        self.links.retain(|link| link.id != id);
    }

    /// Drops links whose ports disappeared after a configuration change.
    pub fn retain_live_links(&mut self, host: &HostHandle) {
        let graph = self.clone();
        self.links.retain(|link| ports_match(&graph, link, host));
    }

    fn allocate(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    pub(crate) fn insert_link(&mut self, link: Link) {
        self.links.push(link);
    }

    pub(crate) fn allocate_id(&mut self) -> u64 {
        self.allocate()
    }
}

fn ports_match(graph: &Graph, link: &Link, host: &HostHandle) -> bool {
    let Some(from) = graph.node(link.from_node) else {
        return false;
    };
    let Some(to) = graph.node(link.to_node) else {
        return false;
    };
    let Ok(from_ports) = from.kind.ports(host) else {
        return false;
    };
    let Ok(to_ports) = to.kind.ports(host) else {
        return false;
    };
    let Some(source) = from_ports.iter().find(|port| port.name == link.from_port) else {
        return false;
    };
    let Some(target) = to_ports.iter().find(|port| port.name == link.to_port) else {
        return false;
    };
    source.direction == Direction::Out
        && target.direction == Direction::In
        && target.ty.accepts(source.ty)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkError {
    MissingNode,
    MissingPort,
    SameNode,
    NotOutput,
    NotInput,
    IncompatibleType,
    Duplicate,
}

/// Links an output to an input. The two boxes must differ, the types must
/// agree, and the same pair of ports is linked only once.
pub fn connect(
    graph: &mut Graph,
    from_node: u64,
    from_port: &str,
    to_node: u64,
    to_port: &str,
    host: &HostHandle,
) -> Result<u64, LinkError> {
    if from_node == to_node {
        return Err(LinkError::SameNode);
    }
    let from = graph.node(from_node).ok_or(LinkError::MissingNode)?;
    let to = graph.node(to_node).ok_or(LinkError::MissingNode)?;
    let from_ports = from.kind.ports(host).map_err(|_| LinkError::MissingPort)?;
    let to_ports = to.kind.ports(host).map_err(|_| LinkError::MissingPort)?;
    let source = from_ports
        .iter()
        .find(|port| port.name == from_port)
        .ok_or(LinkError::MissingPort)?;
    let target = to_ports
        .iter()
        .find(|port| port.name == to_port)
        .ok_or(LinkError::MissingPort)?;
    if source.direction != Direction::Out {
        return Err(LinkError::NotOutput);
    }
    if target.direction != Direction::In {
        return Err(LinkError::NotInput);
    }
    if !target.ty.accepts(source.ty) {
        return Err(LinkError::IncompatibleType);
    }
    if graph.links.iter().any(|link| {
        link.from_node == from_node
            && link.from_port == from_port
            && link.to_node == to_node
            && link.to_port == to_port
    }) {
        return Err(LinkError::Duplicate);
    }
    let id = graph.allocate_id();
    graph.insert_link(Link {
        id,
        from_node,
        from_port: from_port.to_string(),
        to_node,
        to_port: to_port.to_string(),
    });
    Ok(id)
}
