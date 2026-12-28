//! A graph as short JSON, for an agent that writes one or reads one.
//!
//! The `.model` file keeps positions and every port. An agent names its boxes,
//! writes a link as `box.port`, and gets back what is still missing.

use std::collections::HashMap;

use serde_json::{json, Map, Value};

use crate::host::HostHandle;
use crate::model::{connect, Direction, Graph, Kind, LinkError, Port};
use crate::run::{check, depth_of};
use crate::script;

/// A distributor or a concentrator has one port per track. Past this count the
/// description gives the first and the last name.
const LISTED_PORTS: usize = 12;

const COLUMN: f32 = 300.0;
const ROW: f32 = 180.0;

/// Builds a graph from `boxes` and `links`.
///
/// A box is `{"id": "a name", "kind": "script", …}` with the fields of the
/// `.model` file. A link is `{"from": "a.out", "to": "b.in"}`. A script that
/// does not load, or a link that does not fit, fails the whole graph.
pub fn graph_from_json(boxes: &Value, links: &Value, host: &HostHandle) -> Result<Graph, String> {
    let rows = boxes
        .as_array()
        .filter(|rows| !rows.is_empty())
        .ok_or("a model needs boxes")?;
    let mut graph = Graph::default();
    let mut ids: HashMap<String, u64> = HashMap::new();
    for row in rows {
        let (name, kind) = read_box(row)?;
        if let Kind::Script { source } = &kind {
            script::ports(source, host).map_err(|err| format!("box {name}: {err}"))?;
        }
        let id = graph.add_node(kind, 0.0, 0.0);
        if ids.insert(name.clone(), id).is_some() {
            return Err(format!("two boxes are named {name}"));
        }
    }
    for row in links.as_array().into_iter().flatten() {
        let (from_name, from_port) = read_end(row, "from")?;
        let (to_name, to_port) = read_end(row, "to")?;
        let find = |name: &str| {
            ids.get(name)
                .copied()
                .ok_or_else(|| format!("no box is named {name}"))
        };
        let (from, to) = (find(from_name)?, find(to_name)?);
        connect(&mut graph, from, from_port, to, to_port, host).map_err(|err| {
            format!(
                "link {from_name}.{from_port} to {to_name}.{to_port}: {}",
                link_problem(&err)
            )
        })?;
    }
    place(&mut graph);
    Ok(graph)
}

/// Boxes, links, and what stops a run.
pub fn graph_json(graph: &Graph, host: &HostHandle) -> Value {
    let boxes: Vec<Value> = graph
        .nodes()
        .iter()
        .map(|node| {
            let mut row = json!({
                "id": node.id,
                "title": node.kind.block_name(host).english(),
            });
            if let (Some(row), Ok(Value::Object(fields))) =
                (row.as_object_mut(), serde_json::to_value(&node.kind))
            {
                row.extend(fields);
                match node.kind.ports(host) {
                    Ok(ports) => {
                        row.insert("inputs".into(), ports_json(&ports, Direction::In));
                        row.insert("outputs".into(), ports_json(&ports, Direction::Out));
                    }
                    Err(err) => {
                        row.insert("error".into(), json!(err));
                    }
                }
            }
            row
        })
        .collect();
    let links: Vec<Value> = graph
        .links()
        .iter()
        .map(|link| {
            json!({
                "from": format!("{}.{}", link.from_node, link.from_port),
                "to": format!("{}.{}", link.to_node, link.to_port),
            })
        })
        .collect();
    let issues: Vec<String> = check(graph, host).iter().map(ToString::to_string).collect();
    json!({ "boxes": boxes, "links": links, "issues": issues })
}

fn read_box(row: &Value) -> Result<(String, Kind), String> {
    let row = row.as_object().ok_or("a box must be an object")?;
    let name = row
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty() && !name.contains('.'))
        .ok_or("a box needs an id: a text without a dot")?
        .to_string();
    let kind = row
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("box {name} needs a kind"))?;
    let mut fields = Map::new();
    if kind == "terminal" {
        fields.insert("name".into(), json!(name));
        fields.insert("entry".into(), json!(true));
        fields.insert("text".into(), json!(""));
    }
    if kind == "midi_distributor" {
        fields.insert("first".into(), json!(0));
        fields.insert("last".into(), json!(127));
        fields.insert("channels".into(), json!(""));
    }
    fields.extend(
        row.iter()
            .filter(|(key, _)| *key != "id")
            .map(|(key, value)| (key.clone(), value.clone())),
    );
    let kind = serde_json::from_value(Value::Object(fields))
        .map_err(|err| format!("box {name}: {err}"))?;
    Ok((name, kind))
}

fn read_end<'a>(row: &'a Value, side: &str) -> Result<(&'a str, &'a str), String> {
    row.get(side)
        .and_then(Value::as_str)
        .and_then(|text| text.split_once('.'))
        .ok_or_else(|| format!("a link needs {side} written as box.port"))
}

fn link_problem(err: &LinkError) -> &'static str {
    match err {
        LinkError::MissingNode => "the box does not exist",
        LinkError::MissingPort => "the port does not exist",
        LinkError::SameNode => "a box cannot feed itself",
        LinkError::NotOutput => "the first port is not an output",
        LinkError::NotInput => "the second port is not an input",
        LinkError::IncompatibleType => "the port types differ",
        LinkError::Duplicate => "the link is there twice",
    }
}

fn ports_json(ports: &[Port], direction: Direction) -> Value {
    let ports: Vec<&Port> = ports
        .iter()
        .filter(|port| port.direction == direction)
        .collect();
    if let (true, Some(first), Some(last)) =
        (ports.len() > LISTED_PORTS, ports.first(), ports.last())
    {
        return json!({
            "count": ports.len(),
            "first": first.name,
            "last": last.name,
            "type": last.ty.name(),
        });
    }
    ports
        .iter()
        .map(|port| {
            json!({
                "name": port.name,
                "type": port.ty.name(),
                "optional": port.optional,
            })
        })
        .collect()
}

/// One column per dependency level, so a link reads from left to right.
fn place(graph: &mut Graph) {
    let depths: Vec<(u64, i32)> = graph
        .nodes()
        .iter()
        .map(|node| (node.id, depth_of(graph, node.id)))
        .collect();
    let mut rows: HashMap<i32, f32> = HashMap::new();
    for (id, depth) in depths {
        let row = rows.entry(depth).or_insert(0.0);
        if let Some(node) = graph.node_mut(id) {
            node.x = 40.0 + (depth - 1) as f32 * COLUMN;
            node.y = 40.0 + *row * ROW;
        }
        *row += 1.0;
    }
}
