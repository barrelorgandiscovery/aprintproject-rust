//! Processing graph for the model editor.
//!
//! Boxes, ports, links, and the script interpreter live here. Nothing in this
//! crate opens a window. A [`PipelineHost`] supplies the repository, the book
//! files, and the request to open a book. The studio maps that host onto the
//! open session. A standalone editor maps it onto a folder.

#![forbid(unsafe_code)]

mod book_run;
mod book_tool;
mod describe;
mod document;
mod host;
mod midi_events;
mod model;
mod run;
mod script;
mod template;
mod value;

pub use book_run::{
    check_book_script, run_book_script, run_book_script_limited, BookEffect, BookRun,
    BookScriptLimit, ParamKind, ParamValue, ScriptParam, ScriptReport,
};
pub use book_tool::{
    check_book_tool, BookTool, ToolButton, ToolEffect, ToolOverlay, ToolPointer, ToolReport,
    ToolTurn,
};
pub use describe::{graph_from_json, graph_json};
pub use document::{read_graph, write_graph};
pub use host::{
    share, FolderHost, HostHandle, InMemoryModel, OpenOutcome, PipelineHost, SessionBinding,
};
pub use midi_events::{read_midi_notes, NoteEvent};
pub use model::{
    connect, BlockName, DataType, Direction, Graph, Kind, Link, LinkError, Node, Port,
};
pub use run::{check, run, schedule_order, Issue, Line, Report};
pub use template::{basic_script, book_change, book_script, midi_import_graph, midi_load};

/// Compiles a script box. The error is the compiler's or `ports()`'s.
pub fn compile_script(source: &str, host: &HostHandle) -> Result<(), String> {
    script::ports(source, host).map(|_| ())
}

/// Registered by `aprint-app` when the `pipeline` feature is on.
pub struct PipelineExtension;

impl aprint_host::Extension for PipelineExtension {
    fn id(&self) -> &'static str {
        "pipeline"
    }

    fn book_commands(&self) -> Vec<aprint_host::BookCommandDesc> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests;
