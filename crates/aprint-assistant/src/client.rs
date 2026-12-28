//! HTTP clients for the providers in [`crate::Provider`].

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
    match config.provider {
        Provider::Anthropic => anthropic(config, messages, tools),
        Provider::Gemini => gemini(config, messages, tools),
        Provider::Cursor if cursor_cloud => {
            crate::cursor::complete(config, messages, tools, cancel, on_progress)
        }
        _ => openai_compat(config, messages, tools),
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

pub(crate) fn http() -> Result<reqwest::blocking::Client, ClientError> {
    reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .map_err(|err| ClientError::Message(err.to_string()))
}

fn openai_compat(
    config: &ClientConfig,
    messages: &[ChatMessage],
    tools: &[ToolSpec],
) -> Result<ModelTurn, ClientError> {
    let base = trim_slash(&config.base_url);
    if base.is_empty() {
        return Err(ClientError::Message("base URL is empty".into()));
    }
    let url = format!("{base}/chat/completions");
    let mut body = json!({
        "model": config.model,
        "messages": openai_messages(messages),
    });
    if !tools.is_empty() {
        body["tools"] = Value::Array(
            tools
                .iter()
                .map(|tool| {
                    json!({
                        "type": "function",
                        "function": {
                            "name": tool.name,
                            "description": tool.description,
                            "parameters": tool.parameters,
                        }
                    })
                })
                .collect(),
        );
    }
    let mut request = http()?.post(url).json(&body);
    if !config.api_key.is_empty() {
        request = request.bearer_auth(&config.api_key);
    }
    let value = send(request)?;
    parse_openai(&value)
}

fn anthropic(
    config: &ClientConfig,
    messages: &[ChatMessage],
    tools: &[ToolSpec],
) -> Result<ModelTurn, ClientError> {
    let base = trim_slash(if config.base_url.is_empty() {
        Provider::Anthropic.default_base_url()
    } else {
        &config.base_url
    });
    let url = format!("{base}/v1/messages");
    let (system, rest) = split_system(messages);
    let mut body = json!({
        "model": config.model,
        "max_tokens": 2048,
        "messages": anthropic_messages(&rest),
    });
    if !system.is_empty() {
        body["system"] = json!(system);
    }
    if !tools.is_empty() {
        body["tools"] = Value::Array(
            tools
                .iter()
                .map(|tool| {
                    json!({
                        "name": tool.name,
                        "description": tool.description,
                        "input_schema": tool.parameters,
                    })
                })
                .collect(),
        );
    }
    let request = http()?
        .post(url)
        .header("x-api-key", &config.api_key)
        .header("anthropic-version", "2023-06-01")
        .json(&body);
    parse_anthropic(&send(request)?)
}

fn gemini(
    config: &ClientConfig,
    messages: &[ChatMessage],
    tools: &[ToolSpec],
) -> Result<ModelTurn, ClientError> {
    let base = trim_slash(if config.base_url.is_empty() {
        Provider::Gemini.default_base_url()
    } else {
        &config.base_url
    });
    let url = format!(
        "{base}/models/{}:generateContent?key={}",
        config.model, config.api_key
    );
    let (system, rest) = split_system(messages);
    let mut body = json!({
        "contents": gemini_contents(&rest),
    });
    if !system.is_empty() {
        body["systemInstruction"] = json!({ "parts": [{ "text": system }] });
    }
    if !tools.is_empty() {
        body["tools"] = json!([{
            "functionDeclarations": tools.iter().map(|tool| json!({
                "name": tool.name,
                "description": tool.description,
                "parameters": tool.parameters,
            })).collect::<Vec<_>>()
        }]);
    }
    parse_gemini(&send(http()?.post(url).json(&body))?)
}

fn send(request: reqwest::blocking::RequestBuilder) -> Result<Value, ClientError> {
    let response = request
        .send()
        .map_err(|err| ClientError::Message(err.to_string()))?;
    let status = response.status();
    let text = response
        .text()
        .map_err(|err| ClientError::Message(err.to_string()))?;
    if !status.is_success() {
        return Err(ClientError::Message(format!("{status}: {text}")));
    }
    serde_json::from_str(&text).map_err(|err| ClientError::Message(err.to_string()))
}

fn openai_messages(messages: &[ChatMessage]) -> Vec<Value> {
    messages
        .iter()
        .map(|message| match message {
            ChatMessage::System(text) => json!({"role": "system", "content": text}),
            ChatMessage::User(text) => json!({"role": "user", "content": text}),
            ChatMessage::Assistant { text, tool_calls } => {
                let mut value = json!({"role": "assistant", "content": text});
                if !tool_calls.is_empty() {
                    value["tool_calls"] = Value::Array(
                        tool_calls
                            .iter()
                            .map(|call| {
                                json!({
                                    "id": call.id,
                                    "type": "function",
                                    "function": {
                                        "name": call.name,
                                        "arguments": call.arguments.to_string(),
                                    }
                                })
                            })
                            .collect(),
                    );
                }
                value
            }
            ChatMessage::Tool { id, content, .. } => json!({
                "role": "tool",
                "tool_call_id": id,
                "content": content,
            }),
        })
        .collect()
}

fn parse_openai(value: &Value) -> Result<ModelTurn, ClientError> {
    let message = value
        .pointer("/choices/0/message")
        .ok_or_else(|| ClientError::Message("missing choices[0].message".into()))?;
    let text = message
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let mut tool_calls = Vec::new();
    if let Some(calls) = message.get("tool_calls").and_then(Value::as_array) {
        for call in calls {
            let id = call
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("call")
                .to_string();
            let name = call
                .pointer("/function/name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let arguments = match call.pointer("/function/arguments") {
                Some(Value::String(raw)) => {
                    serde_json::from_str(raw).unwrap_or(Value::Object(Default::default()))
                }
                Some(other) => other.clone(),
                None => json!({}),
            };
            tool_calls.push(ToolCall {
                id,
                name,
                arguments,
            });
        }
    }
    Ok(ModelTurn { text, tool_calls })
}

fn split_system(messages: &[ChatMessage]) -> (String, Vec<ChatMessage>) {
    let mut system = String::new();
    let mut rest = Vec::new();
    for message in messages {
        match message {
            ChatMessage::System(text) => {
                if !system.is_empty() {
                    system.push('\n');
                }
                system.push_str(text);
            }
            other => rest.push(other.clone()),
        }
    }
    (system, rest)
}

fn anthropic_messages(messages: &[ChatMessage]) -> Vec<Value> {
    let mut out = Vec::new();
    for message in messages {
        match message {
            ChatMessage::System(_) => {}
            ChatMessage::User(text) => out.push(json!({
                "role": "user",
                "content": text,
            })),
            ChatMessage::Assistant { text, tool_calls } => {
                let mut content = Vec::new();
                if !text.is_empty() {
                    content.push(json!({"type": "text", "text": text}));
                }
                for call in tool_calls {
                    content.push(json!({
                        "type": "tool_use",
                        "id": call.id,
                        "name": call.name,
                        "input": call.arguments,
                    }));
                }
                out.push(json!({"role": "assistant", "content": content}));
            }
            ChatMessage::Tool { id, content, .. } => out.push(json!({
                "role": "user",
                "content": [{
                    "type": "tool_result",
                    "tool_use_id": id,
                    "content": content,
                }],
            })),
        }
    }
    out
}

fn parse_anthropic(value: &Value) -> Result<ModelTurn, ClientError> {
    let blocks = value
        .get("content")
        .and_then(Value::as_array)
        .ok_or_else(|| ClientError::Message("missing content".into()))?;
    let mut text = String::new();
    let mut tool_calls = Vec::new();
    for block in blocks {
        match block.get("type").and_then(Value::as_str) {
            Some("text") => {
                if let Some(part) = block.get("text").and_then(Value::as_str) {
                    text.push_str(part);
                }
            }
            Some("tool_use") => tool_calls.push(ToolCall {
                id: block
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("tool")
                    .to_string(),
                name: block
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                arguments: block.get("input").cloned().unwrap_or(json!({})),
            }),
            _ => {}
        }
    }
    Ok(ModelTurn { text, tool_calls })
}

fn gemini_contents(messages: &[ChatMessage]) -> Vec<Value> {
    let mut out = Vec::new();
    for message in messages {
        match message {
            ChatMessage::System(_) => {}
            ChatMessage::User(text) => out.push(json!({
                "role": "user",
                "parts": [{ "text": text }],
            })),
            ChatMessage::Assistant { text, tool_calls } => {
                let mut parts = Vec::new();
                if !text.is_empty() {
                    parts.push(json!({ "text": text }));
                }
                for call in tool_calls {
                    parts.push(json!({
                        "functionCall": {
                            "name": call.name,
                            "args": call.arguments,
                        }
                    }));
                }
                out.push(json!({ "role": "model", "parts": parts }));
            }
            ChatMessage::Tool { name, content, .. } => out.push(json!({
                "role": "user",
                "parts": [{
                    "functionResponse": {
                        "name": name,
                        "response": { "content": content },
                    }
                }],
            })),
        }
    }
    out
}

fn parse_gemini(value: &Value) -> Result<ModelTurn, ClientError> {
    let parts = value
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .ok_or_else(|| ClientError::Message("missing candidates[0].content.parts".into()))?;
    let mut text = String::new();
    let mut tool_calls = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        if let Some(piece) = part.get("text").and_then(Value::as_str) {
            text.push_str(piece);
        }
        if let Some(call) = part.get("functionCall") {
            tool_calls.push(ToolCall {
                id: format!("gemini-{index}"),
                name: call
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                arguments: call.get("args").cloned().unwrap_or(json!({})),
            });
        }
    }
    Ok(ModelTurn { text, tool_calls })
}

pub(crate) fn trim_slash(url: &str) -> String {
    url.trim().trim_end_matches('/').to_string()
}

#[cfg(test)]
mod tests {
    use super::{parse_anthropic, parse_gemini, parse_openai};
    use serde_json::json;

    #[test]
    fn openai_tool_call_is_read() {
        let turn = parse_openai(&json!({
            "choices": [{
                "message": {
                    "content": "",
                    "tool_calls": [{
                        "id": "c1",
                        "function": { "name": "query", "arguments": "{\"target\":\"desk\"}" }
                    }]
                }
            }]
        }))
        .expect("parse");
        assert_eq!(turn.tool_calls[0].name, "query");
        assert_eq!(turn.tool_calls[0].arguments["target"], "desk");
    }

    #[test]
    fn anthropic_text_is_read() {
        let turn = parse_anthropic(&json!({
            "content": [{ "type": "text", "text": "Ready." }]
        }))
        .expect("parse");
        assert_eq!(turn.text, "Ready.");
    }

    #[test]
    fn gemini_function_call_is_read() {
        let turn = parse_gemini(&json!({
            "candidates": [{
                "content": {
                    "parts": [{ "functionCall": { "name": "command", "args": { "id": "edit.merge" } } }]
                }
            }]
        }))
        .expect("parse");
        assert_eq!(turn.tool_calls[0].name, "command");
    }
}
