//! One chat turn: RAG, studio reads, then the MCP tools until the model answers.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{json, Value};

use crate::client::{
    complete_progress, mcp_tools, ChatMessage, ClientConfig, ClientError, ClientProgress,
};
use crate::rag;

const DEFAULT_MAX_STEPS: usize = 24;

/// Studio tools reached through the internal MCP channel.
pub trait StudioTools: Send + Sync {
    /// Calls one MCP tool: `query`, `command`, or `view`.
    fn call_tool(&self, name: &str, arguments: &Value) -> String;
}

/// What the studio asked the orchestrator to do.
#[derive(Clone, Debug)]
pub struct TurnRequest {
    pub config: ClientConfig,
    pub language: String,
    pub history: Vec<(String, String)>,
    pub user: String,
    pub send_book_summary: bool,
    pub send_hole_list: bool,
    pub max_steps: usize,
}

/// Progress the chat window can show.
#[derive(Clone, Debug)]
pub enum TurnEvent {
    Status(String),
    Partial(String),
    Tool { name: String, detail: String },
}

/// Runs one user turn against the studio MCP tools.
pub fn run_turn(
    tools_client: &dyn StudioTools,
    request: &TurnRequest,
    cancel: &AtomicBool,
    mut on_event: impl FnMut(TurnEvent),
) -> Result<String, ClientError> {
    on_event(TurnEvent::Status("reading".into()));
    let desk = call_query(tools_client, "desk");
    let book = if request.send_book_summary {
        call_query(tools_client, "book")
    } else {
        json!({ "skipped": true })
    };
    let scale = if request.send_book_summary {
        call_query(tools_client, "scale")
    } else {
        json!({ "skipped": true })
    };
    let checks = call_query(tools_client, "checks");
    let holes = if request.send_hole_list {
        call_query(tools_client, "holes")
    } else {
        json!({ "skipped": true })
    };
    let catalog = call_query(tools_client, "catalog");
    let library = call_query(tools_client, "library");
    let instrument = call_query(tools_client, "instrument");
    let capabilities = call_query(tools_client, "capabilities");

    let mut system = String::new();
    system.push_str(
         "You are the APrint Studio assistant. You help with barrel-organ books, scales, instruments, and samples.\n\
         Use query, command, and view. Hole data comes from query, not from a picture.\n\
         An edit is one undo step. After an edit, say that Undo restores the book.\n\
         To build an instrument, read capabilities, then use instrument, scale, and sample commands.\n\
         Follow the retrieved scenario. Creating a book is book.new. Opening a book is book.open.\n\
         After the requested action succeeds, or a command error cannot be fixed in one named step, stop calling tools and reply.\n\
         Do not invent hole counts or uncovered notes. Reply in the person's language: ",
    );
    system.push_str(&request.language);
    system.push_str(".\n");
    system.push_str(&instrument_folder_hint(
        &std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    ));
    system.push('\n');
    system.push_str(&rag::context_block(&request.user));
    system.push_str("\nCurrent desk:\n");
    system.push_str(&desk.to_string());
    system.push_str("\nCurrent book:\n");
    system.push_str(&book.to_string());
    system.push_str("\nCurrent scale:\n");
    system.push_str(&scale.to_string());
    system.push_str("\nChecks:\n");
    system.push_str(&checks.to_string());
    if request.send_hole_list {
        system.push_str("\nHoles:\n");
        system.push_str(&holes.to_string());
    }
    system.push_str("\nCatalog:\n");
    system.push_str(&catalog.to_string());
    system.push_str("\nLibrary:\n");
    system.push_str(&library.to_string());
    system.push_str("\nInstrument:\n");
    system.push_str(&instrument.to_string());
    system.push_str("\nCapabilities:\n");
    system.push_str(&capabilities.to_string());

    let mut messages = vec![ChatMessage::System(system)];
    for (role, text) in &request.history {
        if role == "user" {
            messages.push(ChatMessage::User(text.clone()));
        } else if role == "assistant" {
            messages.push(ChatMessage::Assistant {
                text: text.clone(),
                tool_calls: Vec::new(),
            });
        }
    }
    messages.push(ChatMessage::User(request.user.clone()));

    let tools = mcp_tools();
    let max_steps = if request.max_steps == 0 {
        DEFAULT_MAX_STEPS
    } else {
        request.max_steps
    };
    for _ in 0..max_steps {
        if cancel.load(Ordering::Relaxed) {
            return Err(ClientError::Message("stopped".into()));
        }
        on_event(TurnEvent::Status("thinking".into()));
        let turn = complete_progress(
            &request.config,
            &messages,
            &tools,
            Some(cancel),
            &mut |progress| match progress {
                ClientProgress::Status(status) => on_event(TurnEvent::Status(status)),
                ClientProgress::Partial(text) => on_event(TurnEvent::Partial(text)),
            },
        )?;
        if turn.tool_calls.is_empty() {
            let text = turn.text.trim().to_string();
            if text.is_empty() {
                return Err(ClientError::Message("empty model reply".into()));
            }
            return Ok(text);
        }
        messages.push(ChatMessage::Assistant {
            text: turn.text.clone(),
            tool_calls: turn.tool_calls.clone(),
        });
        for call in turn.tool_calls {
            if cancel.load(Ordering::Relaxed) {
                return Err(ClientError::Message("stopped".into()));
            }
            on_event(TurnEvent::Tool {
                name: call.name.clone(),
                detail: tool_progress(&call.name, &call.arguments),
            });
            let result = run_tool(tools_client, &call.name, &call.arguments);
            messages.push(ChatMessage::Tool {
                id: call.id,
                name: call.name,
                content: result,
            });
        }
    }
    on_event(TurnEvent::Status("thinking".into()));
    messages.push(ChatMessage::User(
        "Stop calling tools. Answer the person now, in their language, using the tool results already returned.".into(),
    ));
    let turn = complete_progress(
        &request.config,
        &messages,
        &[],
        Some(cancel),
        &mut |progress| match progress {
            ClientProgress::Status(status) => on_event(TurnEvent::Status(status)),
            ClientProgress::Partial(text) => on_event(TurnEvent::Partial(text)),
        },
    )?;
    let text = turn.text.trim().to_string();
    if text.is_empty() {
        Err(ClientError::Message("too many tool steps".into()))
    } else {
        Ok(text)
    }
}

fn instrument_folder_hint(cwd: &Path) -> String {
    let default = cwd.join("data/repository");
    format!(
        "If library.instruments is empty, the instrument folder is not open. \
         Open the default repository with library.open and args.path set to {}, \
         which is data/repository relative to the current directory {}.\n",
        default.display(),
        cwd.display()
    )
}

fn tool_progress(name: &str, arguments: &Value) -> String {
    match name {
        "query" => arguments
            .get("target")
            .and_then(Value::as_str)
            .unwrap_or("desk")
            .to_string(),
        "command" => arguments
            .get("id")
            .or_else(|| arguments.get("name"))
            .or_else(|| arguments.get("command"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        "view" => arguments
            .get("window")
            .and_then(Value::as_str)
            .unwrap_or("studio")
            .to_string(),
        other => other.to_string(),
    }
}

fn command_args(arguments: &Value) -> Value {
    let mut args = arguments.get("args").cloned().unwrap_or(json!({}));
    let Some(object) = args.as_object_mut() else {
        return args;
    };
    if let Some(source) = arguments.as_object() {
        for (key, value) in source {
            if key == "id" || key == "args" || object.contains_key(key) {
                continue;
            }
            if (key == "name" || key == "command")
                && value.as_str().is_some_and(|text| text.contains('.'))
            {
                continue;
            }
            object.insert(key.clone(), value.clone());
        }
    }
    args
}

fn call_query(tools: &dyn StudioTools, target: &str) -> Value {
    let text = tools.call_tool("query", &json!({ "target": target }));
    serde_json::from_str(&text).unwrap_or_else(|_| json!({ "text": text }))
}

fn run_tool(tools: &dyn StudioTools, name: &str, arguments: &Value) -> String {
    tools.call_tool(name, &mcp_arguments(name, arguments))
}

fn mcp_arguments(name: &str, arguments: &Value) -> Value {
    match name {
        "query" => {
            let mut args = json!({
                "target": arguments
                    .get("target")
                    .and_then(Value::as_str)
                    .unwrap_or("desk"),
            });
            if let Some(object) = args.as_object_mut() {
                for key in ["book", "start_us", "end_us", "name", "topic"] {
                    if let Some(value) = arguments.get(key) {
                        object.insert(key.to_string(), value.clone());
                    }
                }
            }
            args
        }
        "command" => json!({
            "id": arguments
                .get("id")
                .or_else(|| arguments.get("name"))
                .or_else(|| arguments.get("command"))
                .and_then(Value::as_str)
                .unwrap_or(""),
            "args": command_args(arguments),
        }),
        "view" => arguments.clone(),
        _ => arguments.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::command_args;
    use serde_json::json;

    #[test]
    fn command_keeps_a_top_level_path() {
        let args = command_args(&json!({
            "id": "book.open",
            "path": "tune.book"
        }));
        assert_eq!(args["path"], "tune.book");
    }

    #[test]
    fn command_name_is_not_copied_as_a_path() {
        let args = command_args(&json!({
            "name": "book.open",
            "args": { "name": "52 Limonaire" }
        }));
        assert_eq!(args["name"], "52 Limonaire");
    }

    #[test]
    fn tool_progress_keeps_the_query_target() {
        assert_eq!(
            super::tool_progress("query", &json!({ "target": "book" })),
            "book"
        );
        assert_eq!(
            super::tool_progress("command", &json!({ "id": "edit.merge" })),
            "edit.merge"
        );
    }

    #[test]
    fn missing_instrument_folder_uses_the_default_repository() {
        let hint =
            super::instrument_folder_hint(std::path::Path::new("/home/use/aprintproject-rust"));
        assert!(
            hint.contains("/home/use/aprintproject-rust/data/repository"),
            "{hint}"
        );
        assert!(
            hint.contains("current directory /home/use/aprintproject-rust"),
            "{hint}"
        );
    }

    #[test]
    fn command_arguments_go_through_mcp_shape() {
        let args = super::mcp_arguments(
            "command",
            &json!({
                "id": "book.open",
                "path": "tune.book"
            }),
        );
        assert_eq!(args["id"], "book.open");
        assert_eq!(args["args"]["path"], "tune.book");
    }
}
