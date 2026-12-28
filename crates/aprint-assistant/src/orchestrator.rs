//! One chat turn: RAG, studio reads, then the MCP tools until the model answers.

use std::sync::atomic::{AtomicBool, Ordering};

use aprint_host::{AgentCall, AgentClient};
use serde_json::{json, Value};

use crate::client::{
    complete_progress, mcp_tools, ChatMessage, ClientConfig, ClientError, ClientProgress,
};
use crate::rag;

const MAX_STEPS: usize = 12;
const CALL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(8);

/// What the studio asked the orchestrator to do.
#[derive(Clone, Debug)]
pub struct TurnRequest {
    pub config: ClientConfig,
    pub language: String,
    pub history: Vec<(String, String)>,
    pub user: String,
    pub send_book_summary: bool,
    pub send_hole_list: bool,
}

/// Progress the chat window can show.
#[derive(Clone, Debug)]
pub enum TurnEvent {
    Status(String),
    Partial(String),
    Tool { name: String, detail: String },
}

/// Runs one user turn against the studio agent client.
pub fn run_turn(
    client: &AgentClient,
    request: &TurnRequest,
    cancel: &AtomicBool,
    mut on_event: impl FnMut(TurnEvent),
) -> Result<String, ClientError> {
    on_event(TurnEvent::Status("reading".into()));
    let desk = call_query(client, "desk", json!({}));
    let book = if request.send_book_summary {
        call_query(client, "book", json!({}))
    } else {
        json!({ "skipped": true })
    };
    let checks = call_query(client, "checks", json!({}));
    let holes = if request.send_hole_list {
        call_query(client, "holes", json!({}))
    } else {
        json!({ "skipped": true })
    };
    let catalog = call_query(client, "catalog", json!({}));
    let library = call_query(client, "library", json!({}));
    let instrument = call_query(client, "instrument", json!({}));
    let capabilities = call_query(client, "capabilities", json!({}));

    let mut system = String::new();
    system.push_str(
         "You are the APrint Studio assistant. You help with barrel-organ books, scales, instruments, and samples.\n\
         Use query, command, and view. Hole data comes from query, not from a picture.\n\
         An edit is one undo step. After an edit, say that Undo restores the book.\n\
         To build an instrument, read capabilities, then use instrument, scale, and sample commands.\n\
         Do not invent hole counts or uncovered notes. Reply in the person's language: ",
    );
    system.push_str(&request.language);
    system.push_str(".\n\n");
    system.push_str(&rag::context_block(&request.user));
    system.push_str("\nCurrent desk:\n");
    system.push_str(&desk.to_string());
    system.push_str("\nCurrent book:\n");
    system.push_str(&book.to_string());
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
    for _ in 0..MAX_STEPS {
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
            let result = run_tool(client, &call.name, &call.arguments);
            messages.push(ChatMessage::Tool {
                id: call.id,
                name: call.name,
                content: result,
            });
        }
    }
    Err(ClientError::Message("too many tool steps".into()))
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

fn call_query(client: &AgentClient, target: &str, args: Value) -> Value {
    let reply = client.call(
        AgentCall::Query {
            target: target.into(),
            args,
        },
        CALL_TIMEOUT,
    );
    if reply.ok {
        reply.body
    } else {
        json!({ "error": reply.error.unwrap_or_else(|| "query failed".into()) })
    }
}

fn run_tool(client: &AgentClient, name: &str, arguments: &Value) -> String {
    let call = match name {
        "query" => AgentCall::Query {
            target: arguments
                .get("target")
                .and_then(Value::as_str)
                .unwrap_or("desk")
                .to_string(),
            args: arguments.clone(),
        },
        "command" => AgentCall::Command {
            id: arguments
                .get("id")
                .or_else(|| arguments.get("name"))
                .or_else(|| arguments.get("command"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            args: command_args(arguments),
        },
        "view" => AgentCall::View {
            args: arguments.clone(),
        },
        other => {
            return json!({ "error": format!("unknown tool {other}") }).to_string();
        }
    };
    let reply = client.call(call, CALL_TIMEOUT);
    if reply.ok {
        reply.body.to_string()
    } else {
        json!({ "error": reply.error.unwrap_or_else(|| "tool failed".into()) }).to_string()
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
}
