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
            description: "Read the studio. target is session, desk, book, holes, checks, library, instrument, capabilities, catalog, or help. library lists instruments, recent_books, and books.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "target": { "type": "string" },
                    "start_us": { "type": "integer" },
                    "end_us": { "type": "integer" },
                    "topic": { "type": "string" }
                },
                "required": ["target"]
            }),
        },
        ToolSpec {
            name: "command",
            description: "Run one catalog command id. book.open needs args.path or args.name. Other examples: edit.merge, instrument.new, scale.add_notes, sample.add, play.start, window.scripts.",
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
            description: "Show the desk. highlight names a control. hole_ids selects holes. scroll_to_us moves the playhead.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "window": { "type": "string" },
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
    let cursor_cloud =
        config.provider == Provider::Cursor && crate::cursor::uses_cloud_api(&config.base_url);
    if !cursor_cloud && config.model.trim().is_empty() {
        return Err(ClientError::Message("model is empty".into()));
    }
    if cursor_cloud {
        crate::cursor::complete(config, messages, tools, cancel, on_progress)
    } else {
        crate::rig_client::complete(config, messages, tools)
    }
}

/// A short ping used by Preferences.
pub fn ping(config: &ClientConfig) -> Result<String, ClientError> {
    if config.provider == Provider::Cursor && crate::cursor::uses_cloud_api(&config.base_url) {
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
