//! The `.model` file is the graph: boxes, links, and configuration.
//!
//! This is our JSON, schema 1. It is not the Java studio's model file.
//! An importer can be added later for files people already have.

use serde::{Deserialize, Serialize};

use crate::model::Graph;

const SCHEMA: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Document {
    schema: u32,
    graph: Graph,
}

pub fn write_graph(graph: &Graph) -> Result<String, String> {
    let document = Document {
        schema: SCHEMA,
        graph: graph.clone(),
    };
    serde_json::to_string_pretty(&document).map_err(|err| err.to_string())
}

pub fn read_graph(text: &str) -> Result<Graph, String> {
    let document: Document = serde_json::from_str(text).map_err(|err| err.to_string())?;
    if document.schema == 0 || document.schema > SCHEMA {
        return Err(format!(
            "model schema {} is not supported by this build",
            document.schema
        ));
    }
    Ok(document.graph)
}
