//! Agent calls shared by the studio desk and the MCP adapter.
//!
//! The MCP crate does not import egui. It sends an [`AgentCall`] to the UI
//! thread and waits for an [`AgentReply`]. The catalog is the list of command
//! ids the menus and MCP both use.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

/// Loopback port recorded in the crate layout.
pub const AGENT_PORT: u16 = 9090;

/// One user-facing operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandDesc {
    pub id: &'static str,
    pub label: &'static str,
    pub edits: bool,
}

/// Work posted from the MCP worker to the studio thread.
#[derive(Clone, Debug)]
pub enum AgentCall {
    Query { target: String, args: Value },
    Command { id: String, args: Value },
    View { args: Value },
    Resource { uri: String },
}

/// Answer from the studio thread.
#[derive(Clone, Debug)]
pub struct AgentReply {
    pub ok: bool,
    pub error: Option<String>,
    pub body: Value,
    pub png: Option<Vec<u8>>,
}

impl AgentReply {
    pub fn ok(body: Value) -> Self {
        Self {
            ok: true,
            error: None,
            body,
            png: None,
        }
    }

    pub fn ok_png(body: Value, png: Vec<u8>) -> Self {
        Self {
            ok: true,
            error: None,
            body,
            png: Some(png),
        }
    }

    pub fn err(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            error: Some(message.into()),
            body: json!({}),
            png: None,
        }
    }
}

type AgentWake = Arc<dyn Fn() + Send + Sync>;

/// Handle the MCP worker uses to reach the studio.
#[derive(Clone)]
pub struct AgentClient {
    tx: Sender<(AgentCall, Sender<AgentReply>)>,
    wake: Arc<Mutex<Option<AgentWake>>>,
}

/// Inbox the studio drains on the UI thread.
pub struct AgentInbox {
    rx: Receiver<(AgentCall, Sender<AgentReply>)>,
}

impl AgentClient {
    /// Wakes the studio thread when a call is posted. The studio sets this once.
    pub fn set_wake(&self, wake: AgentWake) {
        if let Ok(mut slot) = self.wake.lock() {
            *slot = Some(wake);
        }
    }

    /// Sends `call` and waits up to `timeout` for the studio.
    pub fn call(&self, call: AgentCall, timeout: Duration) -> AgentReply {
        let (reply_tx, reply_rx) = mpsc::channel();
        if self.tx.send((call, reply_tx)).is_err() {
            return AgentReply::err("studio is closed");
        }
        if let Some(wake) = self.wake.lock().ok().and_then(|slot| slot.clone()) {
            wake();
        }
        match reply_rx.recv_timeout(timeout) {
            Ok(reply) => reply,
            Err(RecvTimeoutError::Timeout) => AgentReply::err("studio did not answer in time"),
            Err(RecvTimeoutError::Disconnected) => AgentReply::err("studio is closed"),
        }
    }
}

impl AgentInbox {
    /// Next call, if one is waiting. Does not block.
    pub fn try_recv(&self) -> Option<(AgentCall, Sender<AgentReply>)> {
        self.rx.try_recv().ok()
    }

    /// Next call, waiting up to `timeout`. Disconnected once every client is gone.
    pub fn recv_timeout(
        &self,
        timeout: Duration,
    ) -> Result<(AgentCall, Sender<AgentReply>), RecvTimeoutError> {
        self.rx.recv_timeout(timeout)
    }
}

/// Pair a client with the inbox the studio owns.
pub fn agent_channel() -> (AgentClient, AgentInbox) {
    let (tx, rx) = mpsc::channel();
    (
        AgentClient {
            tx,
            wake: Arc::new(Mutex::new(None)),
        },
        AgentInbox { rx },
    )
}

/// Command ids this build offers. Search and punch stay absent until those crates exist.
pub fn catalog() -> &'static [CommandDesc] {
    &[
        CommandDesc {
            id: "book.new",
            label: "New book",
            edits: false,
        },
        CommandDesc {
            id: "book.open",
            label: "Open book",
            edits: false,
        },
        CommandDesc {
            id: "book.save",
            label: "Save",
            edits: false,
        },
        CommandDesc {
            id: "book.save_as",
            label: "Save as",
            edits: false,
        },
        CommandDesc {
            id: "book.save_2010",
            label: "Save as 2010",
            edits: false,
        },
        CommandDesc {
            id: "book.close",
            label: "Close book",
            edits: false,
        },
        CommandDesc {
            id: "book.activate",
            label: "Activate book",
            edits: false,
        },
        CommandDesc {
            id: "edit.undo",
            label: "Undo",
            edits: true,
        },
        CommandDesc {
            id: "edit.redo",
            label: "Redo",
            edits: true,
        },
        CommandDesc {
            id: "edit.select_all",
            label: "Select all",
            edits: false,
        },
        CommandDesc {
            id: "edit.clear_selection",
            label: "Clear selection",
            edits: false,
        },
        CommandDesc {
            id: "edit.select",
            label: "Select holes",
            edits: false,
        },
        CommandDesc {
            id: "edit.copy",
            label: "Copy",
            edits: false,
        },
        CommandDesc {
            id: "edit.paste",
            label: "Paste",
            edits: true,
        },
        CommandDesc {
            id: "edit.delete",
            label: "Delete",
            edits: true,
        },
        CommandDesc {
            id: "edit.merge",
            label: "Merge overlaps",
            edits: true,
        },
        CommandDesc {
            id: "edit.transpose",
            label: "Transpose",
            edits: true,
        },
        CommandDesc {
            id: "edit.octave_up",
            label: "Octave up",
            edits: true,
        },
        CommandDesc {
            id: "edit.octave_down",
            label: "Octave down",
            edits: true,
        },
        CommandDesc {
            id: "edit.pick",
            label: "Pick notes",
            edits: true,
        },
        CommandDesc {
            id: "edit.ligature",
            label: "Ligature",
            edits: true,
        },
        CommandDesc {
            id: "hole.add",
            label: "Add hole",
            edits: true,
        },
        CommandDesc {
            id: "hole.add_many",
            label: "Add holes",
            edits: true,
        },
        CommandDesc {
            id: "view.fit",
            label: "Fit",
            edits: false,
        },
        CommandDesc {
            id: "view.scroll",
            label: "Scroll",
            edits: false,
        },
        CommandDesc {
            id: "view.tool",
            label: "Choose tool",
            edits: false,
        },
        CommandDesc {
            id: "view.layer",
            label: "Toggle layer",
            edits: false,
        },
        CommandDesc {
            id: "view.playhead",
            label: "Place playhead",
            edits: false,
        },
        CommandDesc {
            id: "view.score",
            label: "Score",
            edits: false,
        },
        CommandDesc {
            id: "play.start",
            label: "Play",
            edits: false,
        },
        CommandDesc {
            id: "play.stop",
            label: "Stop",
            edits: false,
        },
        CommandDesc {
            id: "play.rewind",
            label: "Rewind",
            edits: false,
        },
        CommandDesc {
            id: "play.preview",
            label: "Preview holes",
            edits: false,
        },
        CommandDesc {
            id: "chord.voice",
            label: "Voice chords",
            edits: false,
        },
        CommandDesc {
            id: "library.open",
            label: "Open instrument folder",
            edits: false,
        },
        CommandDesc {
            id: "instrument.open",
            label: "Open instrument editor",
            edits: false,
        },
        CommandDesc {
            id: "instrument.new",
            label: "New instrument",
            edits: false,
        },
        CommandDesc {
            id: "instrument.select",
            label: "Select instrument",
            edits: false,
        },
        CommandDesc {
            id: "instrument.set",
            label: "Set instrument fields",
            edits: false,
        },
        CommandDesc {
            id: "instrument.save",
            label: "Save instrument",
            edits: false,
        },
        CommandDesc {
            id: "scale.open",
            label: "Open scale",
            edits: false,
        },
        CommandDesc {
            id: "scale.set",
            label: "Set scale paper",
            edits: false,
        },
        CommandDesc {
            id: "scale.add_notes",
            label: "Add note tracks",
            edits: false,
        },
        CommandDesc {
            id: "scale.add_group",
            label: "Add pipe-stop group",
            edits: false,
        },
        CommandDesc {
            id: "sample.add",
            label: "Add WAV sample",
            edits: false,
        },
        CommandDesc {
            id: "sample.map",
            label: "Map sample range",
            edits: false,
        },
        CommandDesc {
            id: "window.scripts",
            label: "Scripts",
            edits: false,
        },
        CommandDesc {
            id: "window.lua_tools",
            label: "Lua tools",
            edits: false,
        },
        CommandDesc {
            id: "window.model",
            label: "Model editor",
            edits: false,
        },
        CommandDesc {
            id: "window.recognition",
            label: "Recognition",
            edits: false,
        },
        CommandDesc {
            id: "window.capture",
            label: "Book image",
            edits: false,
        },
        CommandDesc {
            id: "window.focus",
            label: "Focus window",
            edits: false,
        },
        CommandDesc {
            id: "window.preferences",
            label: "Preferences",
            edits: false,
        },
        CommandDesc {
            id: "window.assistant",
            label: "Assistant",
            edits: false,
        },
        CommandDesc {
            id: "script.run",
            label: "Run script",
            edits: true,
        },
        CommandDesc {
            id: "model.build",
            label: "Build a model",
            edits: false,
        },
        CommandDesc {
            id: "model.script",
            label: "Edit a script box",
            edits: false,
        },
        CommandDesc {
            id: "model.run",
            label: "Run the model",
            edits: true,
        },
        CommandDesc {
            id: "guide.highlight",
            label: "Highlight",
            edits: false,
        },
        CommandDesc {
            id: "guide.clear",
            label: "Clear highlight",
            edits: false,
        },
        CommandDesc {
            id: "midi.scan",
            label: "Scan MIDI",
            edits: false,
        },
        CommandDesc {
            id: "midi.fit",
            label: "Fit MIDI",
            edits: false,
        },
        CommandDesc {
            id: "midi.import",
            label: "Import MIDI",
            edits: false,
        },
        CommandDesc {
            id: "export.wav",
            label: "Export WAV",
            edits: false,
        },
        CommandDesc {
            id: "export.ogg",
            label: "Export Ogg",
            edits: false,
        },
        CommandDesc {
            id: "export.midi",
            label: "Export MIDI",
            edits: false,
        },
        CommandDesc {
            id: "export.pdf",
            label: "Export PDF",
            edits: false,
        },
        CommandDesc {
            id: "export.movie",
            label: "Export movie",
            edits: false,
        },
        CommandDesc {
            id: "job.cancel",
            label: "Stop an export job",
            edits: false,
        },
    ]
}

/// JSON form of [`catalog`].
pub fn catalog_json() -> Value {
    Value::Array(
        catalog()
            .iter()
            .map(|cmd| {
                json!({
                    "id": cmd.id,
                    "label": cmd.label,
                    "edits": cmd.edits,
                })
            })
            .collect(),
    )
}

pub fn command_known(id: &str) -> bool {
    catalog().iter().any(|cmd| cmd.id == id)
}
