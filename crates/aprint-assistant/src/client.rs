//! Chat clients for the providers in [`crate::Provider`].
//!
//! Native chat providers go through Rig. Cursor Cloud Agents keep their own
//! client, because that API is not a chat completion.

use std::sync::atomic::AtomicBool;

use serde_json::{json, Value};

use crate::provider::Provider;

/// Settings for one completion.
#[derive(Clone, Debug)]
pub struct ClientConfig {
    pub provider: Provider,
    pub model: String,
    pub base_url: String,
    pub api_key: String,
}

/// One tool the model may call. Names match MCP: query, command, view.
#[derive(Clone, Debug)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub parameters: Value,
}

/// A tool call returned by the model.
#[derive(Clone, Debug)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

/// One message in the conversation sent to the model.
#[derive(Clone, Debug)]
pub enum ChatMessage {
    System(String),
    User(String),
    Assistant {
        text: String,
        tool_calls: Vec<ToolCall>,
    },
    Tool {
        id: String,
        name: String,
        content: String,
    },
}

/// Model reply: text, tool calls, or both.
#[derive(Clone, Debug, Default)]
pub struct ModelTurn {
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
}

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("{0}")]
    Message(String),
}

/// Live status or partial text from a long completion.
#[derive(Clone, Debug)]
pub enum ClientProgress {
    Status(String),
    Partial(String),
}

/// The three MCP tools, as function schemas.
pub fn mcp_tools() -> Vec<ToolSpec> {
    vec![
        ToolSpec {
            name: "query",
            description: "Read the studio. target is session, desk, book, scale, holes, music, checks, library, instrument, capabilities, tuning, midi, midi_fit, model, jobs, catalog, or help. scale lists tracks with midi and group. holes come in time order with midi, and take start_us, end_us, group, and selected true for the holes the person selected. music gives tempo, time signature, estimated key, and the chord of each bar, with the notes by group when start_us or end_us is set. tuning measures the recordings of an instrument in cents. midi and midi_fit need path or name. book, scale, holes, music, and checks also take path, one .book file, and leave the tabs alone; checks takes files, a list of .book files or folders. jobs follows the exports, with job for one of them. model reads the graph of the model editor. catalog and help accept name or topic; help topic lua gives the script rules.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "target": { "type": "string" },
                    "book": { "type": "integer" },
                    "start_us": { "type": "integer" },
                    "end_us": { "type": "integer" },
                    "group": { "type": "string" },
                    "selected": { "type": "boolean" },
                    "name": { "type": "string" },
                    "topic": { "type": "string" },
                    "path": { "type": "string" },
                    "instrument": { "type": "string" },
                    "files": { "type": "array", "items": { "type": "string" } },
                    "job": { "type": "integer" }
                },
                "required": ["target"]
            }),
        },
        ToolSpec {
            name: "command",
            description: "Run one catalog command id. book.new needs args.instrument. book.open needs args.path or args.name. midi.fit ranks transpositions. midi.import needs confirm after the person accepts. export.wav and export.ogg write a file, say whether they played the recordings or plain tones, and take args.files for several books; book.save_2010 takes args.files with args.folder. hole.add_many adds several holes in one undo. script.run runs Lua on the open book: args.source or args.name, args.parameters, args.dry_run. chord.voice puts args.chords, such as Dm7 and G7, on playable tracks and writes nothing. play.preview plays args.chords or args.holes without writing them. model.build opens a graph from args.boxes and args.links, model.run runs it. Other examples: edit.merge, instrument.select, play.start.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "args": { "type": "object" }
                },
                "required": ["id"]
            }),
        },
        ToolSpec {
            name: "view",
            description: "Show the desk. highlight names a control. hole_ids selects holes. scroll_to_us moves the playhead. include_image asks for a PNG; hole counts still come from query.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "window": { "type": "string" },
                    "include_image": { "type": "boolean" },
                    "highlight": { "type": "string" },
                    "hole_ids": { "type": "array", "items": { "type": "integer" } },
                    "scroll_to_us": { "type": "integer" }
                }
            }),
        },
    ]
}

/// Calls the configured provider once.
pub fn complete(
    config: &ClientConfig,
    messages: &[ChatMessage],
    tools: &[ToolSpec],
) -> Result<ModelTurn, ClientError> {
    complete_progress(config, messages, tools, None, &mut |_| {})
}

/// Same as [`complete`], with cancel and live progress for a long call.
pub fn complete_progress(
    config: &ClientConfig,
    messages: &[ChatMessage],
    tools: &[ToolSpec],
    cancel: Option<&AtomicBool>,
    on_progress: &mut dyn FnMut(ClientProgress),
) -> Result<ModelTurn, ClientError> {
    if config.provider == Provider::Off {
        return Err(ClientError::Message("assistant is off".into()));
    }
    if config.provider.needs_key() && config.api_key.trim().is_empty() {
        return Err(ClientError::Message("API key is missing".into()));
    }
    let mut resolved = config.clone();
    resolved.base_url = config.provider.resolved_base_url(&config.base_url);
    if resolved.model.trim().is_empty() {
        resolved.model = config.provider.default_model().to_string();
    }
    let cursor_cloud =
        resolved.provider == Provider::Cursor && crate::cursor::uses_cloud_api(&resolved.base_url);
    if !cursor_cloud && resolved.model.trim().is_empty() {
        return Err(ClientError::Message("model is empty".into()));
    }
    if cursor_cloud {
        crate::cursor::complete(&resolved, messages, tools, cancel, on_progress)
    } else {
        crate::rig_client::complete(&resolved, messages, tools)
    }
}

/// A short ping used by Preferences.
pub fn ping(config: &ClientConfig) -> Result<String, ClientError> {
    let cursor_url = config.provider.resolved_base_url(&config.base_url);
    if config.provider == Provider::Cursor && crate::cursor::uses_cloud_api(&cursor_url) {
        if config.api_key.trim().is_empty() {
            return Err(ClientError::Message("API key is missing".into()));
        }
        return crate::cursor::ping(config);
    }
    let turn = complete(
        config,
        &[
            ChatMessage::System("Reply with the single word pong.".into()),
            ChatMessage::User("ping".into()),
        ],
        &[],
    )?;
    if turn.text.trim().is_empty() {
        Ok("ok".into())
    } else {
        Ok(turn.text)
    }
}

pub(crate) fn trim_slash(url: &str) -> String {
    url.trim().trim_end_matches('/').to_string()
}
