//! Cursor Cloud Agents API. Official chat path: URL plus a user API key.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::client::{ChatMessage, ClientConfig, ClientError, ModelTurn, ToolCall, ToolSpec};

const DEFAULT_ROOT: &str = "https://api.cursor.com";
const POLL: Duration = Duration::from_secs(1);
const WAIT: Duration = Duration::from_secs(180);

struct Session {
    api_key: String,
    root: String,
    agent_id: Option<String>,
}

static SESSION: Mutex<Session> = Mutex::new(Session {
    api_key: String::new(),
    root: String::new(),
    agent_id: None,
});

/// True when `base_url` is the official Cursor API, or empty (the default).
pub fn uses_cloud_api(base_url: &str) -> bool {
    let root = root_url(base_url);
    root.eq_ignore_ascii_case(DEFAULT_ROOT)
}

/// Checks the API key with `GET /v1/me`.
pub fn ping(config: &ClientConfig) -> Result<String, ClientError> {
    let root = root_url(&config.base_url);
    let value = get(config, &format!("{root}/v1/me"))?;
    let name = value
        .get("apiKeyName")
        .and_then(Value::as_str)
        .unwrap_or("ok");
    Ok(name.to_string())
}

/// One Cloud Agents turn. Follow-ups reuse the same agent.
pub fn complete(
    config: &ClientConfig,
    messages: &[ChatMessage],
    tools: &[ToolSpec],
) -> Result<ModelTurn, ClientError> {
    let root = root_url(&config.base_url);
    let mut session = SESSION
        .lock()
        .map_err(|_| ClientError::Message("cursor session lock".into()))?;
    if session.api_key != config.api_key || session.root != root {
        archive_locked(&session.api_key, &session.root, &session.agent_id);
        session.api_key = config.api_key.clone();
        session.root = root.clone();
        session.agent_id = None;
    }
    let prompt = full_prompt(messages, tools);
    let (agent_id, run_id) = if let Some(agent_id) = session.agent_id.clone() {
        let run_id = follow_up(config, &root, &agent_id, &prompt)?;
        (agent_id, run_id)
    } else {
        create_agent(config, &root, &prompt)?
    };
    session.agent_id = Some(agent_id.clone());
    let text = wait_run(config, &root, &agent_id, &run_id)?;
    Ok(parse_reply(&text))
}

fn root_url(base_url: &str) -> String {
    let mut url = base_url.trim().trim_end_matches('/').to_string();
    if url.is_empty() {
        return DEFAULT_ROOT.into();
    }
    if let Some(stripped) = url.strip_suffix("/v1") {
        url = stripped.trim_end_matches('/').to_string();
    }
    url
}

fn full_prompt(messages: &[ChatMessage], tools: &[ToolSpec]) -> String {
    let mut out = String::from(
        "You are the APrint Studio assistant running through the Cursor API.\n\
         Do not edit files, do not run a shell, and do not clone a repository.\n\
         Act only with the tools below. The studio runs those tools on this computer.\n\
         The SYSTEM block already contains desk, book, catalog, library, instrument, and capabilities.\n\
         Do not query those again unless you need a fresh state after a command.\n\
         After the needed tools have run, reply with plain text. Do not repeat the same query.\n\
         query target checks lists book problems. There is no target book.problems.\n\
         To open a book, use command book.open with args.path from library.books or library.recent_books, or args.name such as 52 Limonaire.\n\
         When a studio action is still required, reply with only this JSON:\n\
         {\"tool_calls\":[{\"id\":\"call-1\",\"name\":\"command\",\"arguments\":{\"id\":\"book.open\",\"args\":{\"name\":\"52 Limonaire\"}}}]}\n\
         When the request is done, reply with plain text in the person's language.\n\nTools:\n",
    );
    for tool in tools {
        out.push_str("- ");
        out.push_str(tool.name);
        out.push_str(": ");
        out.push_str(tool.description);
        out.push('\n');
    }
    out.push_str("\nConversation:\n");
    out.push_str(&render_messages(messages));
    out
}

fn render_messages(messages: &[ChatMessage]) -> String {
    let mut out = String::new();
    for message in messages {
        match message {
            ChatMessage::System(text) => {
                out.push_str("SYSTEM:\n");
                out.push_str(text);
                out.push('\n');
            }
            ChatMessage::User(text) => {
                out.push_str("USER:\n");
                out.push_str(text);
                out.push('\n');
            }
            ChatMessage::Assistant { text, tool_calls } => {
                out.push_str("ASSISTANT:\n");
                out.push_str(text);
                out.push('\n');
                for call in tool_calls {
                    out.push_str("TOOL_CALL ");
                    out.push_str(&call.name);
                    out.push(' ');
                    out.push_str(&call.arguments.to_string());
                    out.push('\n');
                }
            }
            ChatMessage::Tool { name, content, .. } => {
                out.push_str("TOOL ");
                out.push_str(name);
                out.push_str(":\n");
                out.push_str(content);
                out.push('\n');
            }
        }
    }
    out
}

fn create_agent(
    config: &ClientConfig,
    root: &str,
    prompt: &str,
) -> Result<(String, String), ClientError> {
    let mut body = json!({
        "prompt": { "text": prompt },
        "name": "APrint Studio assistant",
    });
    if !config.model.trim().is_empty() {
        body["model"] = json!({ "id": config.model.trim() });
    }
    let value = post(config, &format!("{root}/v1/agents"), &body)?;
    let agent_id = value
        .pointer("/agent/id")
        .and_then(Value::as_str)
        .ok_or_else(|| ClientError::Message("Cursor create agent: missing agent id".into()))?
        .to_string();
    let run_id = value
        .pointer("/run/id")
        .and_then(Value::as_str)
        .or_else(|| value.pointer("/agent/latestRunId").and_then(Value::as_str))
        .ok_or_else(|| ClientError::Message("Cursor create agent: missing run id".into()))?
        .to_string();
    Ok((agent_id, run_id))
}

fn follow_up(
    config: &ClientConfig,
    root: &str,
    agent_id: &str,
    prompt: &str,
) -> Result<String, ClientError> {
    let value = post(
        config,
        &format!("{root}/v1/agents/{agent_id}/runs"),
        &json!({ "prompt": { "text": prompt } }),
    )?;
    value
        .pointer("/run/id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| ClientError::Message("Cursor follow-up: missing run id".into()))
}

fn wait_run(
    config: &ClientConfig,
    root: &str,
    agent_id: &str,
    run_id: &str,
) -> Result<String, ClientError> {
    let started = Instant::now();
    loop {
        let value = get(
            config,
            &format!("{root}/v1/agents/{agent_id}/runs/{run_id}"),
        )?;
        let status = value.get("status").and_then(Value::as_str).unwrap_or("");
        match status {
            "FINISHED" => {
                return Ok(value
                    .get("result")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string());
            }
            "ERROR" | "CANCELLED" | "EXPIRED" => {
                let detail = value
                    .get("result")
                    .and_then(Value::as_str)
                    .unwrap_or(status);
                return Err(ClientError::Message(format!("Cursor run {detail}")));
            }
            _ => {}
        }
        if started.elapsed() > WAIT {
            return Err(ClientError::Message("Cursor run timed out".into()));
        }
        std::thread::sleep(POLL);
    }
}

fn archive_locked(api_key: &str, root: &str, agent_id: &Option<String>) {
    let Some(agent_id) = agent_id else {
        return;
    };
    if api_key.is_empty() || root.is_empty() {
        return;
    }
    let Ok(client) = http() else {
        return;
    };
    let _ = client
        .post(format!("{root}/v1/agents/{agent_id}/archive"))
        .bearer_auth(api_key.trim())
        .json(&json!({}))
        .send();
}

fn get(config: &ClientConfig, url: &str) -> Result<Value, ClientError> {
    send(http()?.get(url).bearer_auth(config.api_key.trim()))
}

fn post(config: &ClientConfig, url: &str, body: &Value) -> Result<Value, ClientError> {
    send(
        http()?
            .post(url)
            .bearer_auth(config.api_key.trim())
            .json(body),
    )
}

fn http() -> Result<reqwest::blocking::Client, ClientError> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|err| ClientError::Message(err.to_string()))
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
        return Err(ClientError::Message(format!("HTTP {status}: {text}")));
    }
    if text.trim().is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(&text).map_err(|err| ClientError::Message(err.to_string()))
}

/// Reads a Cursor reply: tool JSON, or plain text for the person.
pub fn parse_reply(text: &str) -> ModelTurn {
    let candidate = json_candidate(text);
    if let Ok(value) = serde_json::from_str::<Value>(candidate) {
        if let Some(calls) = value.get("tool_calls").and_then(Value::as_array) {
            let tool_calls = calls
                .iter()
                .enumerate()
                .filter_map(|(index, call)| {
                    let function = call.get("function").unwrap_or(call);
                    let name = function
                        .get("name")
                        .or_else(|| call.get("name"))
                        .or_else(|| call.get("tool"))
                        .and_then(Value::as_str)?
                        .to_string();
                    Some(ToolCall {
                        id: call
                            .get("id")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                            .unwrap_or_else(|| format!("call-{}", index + 1)),
                        name,
                        arguments: normalize_arguments(call),
                    })
                })
                .collect::<Vec<_>>();
            if !tool_calls.is_empty() {
                return ModelTurn {
                    text: String::new(),
                    tool_calls,
                };
            }
        }
    }
    ModelTurn {
        text: text.trim().to_string(),
        tool_calls: Vec::new(),
    }
}

fn normalize_arguments(call: &Value) -> Value {
    let function = call.get("function").unwrap_or(call);
    let mut arguments = function
        .get("arguments")
        .or_else(|| function.get("parameters"))
        .or_else(|| call.get("arguments"))
        .or_else(|| call.get("parameters"))
        .or_else(|| call.get("args"))
        .cloned()
        .unwrap_or(json!({}));
    if let Some(text) = arguments.as_str() {
        arguments = serde_json::from_str(text).unwrap_or(json!({}));
    }
    if !arguments.is_object() {
        arguments = json!({});
    }
    if let Some(object) = arguments.as_object_mut() {
        if !object.contains_key("id") {
            if let Some(id) = object
                .get("name")
                .or_else(|| object.get("command"))
                .cloned()
            {
                object.insert("id".into(), id);
            }
        }
        if !object.contains_key("target") {
            if let Some(target) = call.get("target").cloned() {
                object.insert("target".into(), target);
            }
        }
        for key in ["id", "command", "path", "args"] {
            if !object.contains_key(key) {
                if let Some(value) = call.get(key).cloned() {
                    object.insert(key.into(), value);
                }
            }
        }
        if !object.contains_key("id") {
            if let Some(id) = object.get("command").cloned() {
                object.insert("id".into(), id);
            }
        }
    }
    arguments
}

fn json_candidate(text: &str) -> &str {
    let trimmed = text.trim();
    let trimmed = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .unwrap_or(trimmed)
        .trim();
    let trimmed = trimmed.strip_suffix("```").unwrap_or(trimmed).trim();
    if let (Some(start), Some(end)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if start < end {
            return &trimmed[start..=end];
        }
    }
    trimmed
}

#[cfg(test)]
mod tests {
    use super::{parse_reply, uses_cloud_api};

    #[test]
    fn official_url_is_the_cloud_api() {
        assert!(uses_cloud_api(""));
        assert!(uses_cloud_api("https://api.cursor.com"));
        assert!(uses_cloud_api("https://api.cursor.com/v1"));
        assert!(!uses_cloud_api("http://127.0.0.1:8787/v1"));
    }

    #[test]
    fn tool_json_is_read() {
        let turn = parse_reply(
            "```json\n{\"tool_calls\":[{\"id\":\"c1\",\"name\":\"query\",\"arguments\":{\"target\":\"desk\"}}]}\n```",
        );
        assert_eq!(turn.tool_calls[0].name, "query");
        assert_eq!(turn.tool_calls[0].arguments["target"], "desk");
    }

    #[test]
    fn plain_text_stays_text() {
        let turn = parse_reply("The book has 12 holes.");
        assert!(turn.tool_calls.is_empty());
        assert_eq!(turn.text, "The book has 12 holes.");
    }

    #[test]
    fn function_wrapper_is_read() {
        let turn = parse_reply(
            r#"{"tool_calls":[{"id":"c1","type":"function","function":{"name":"command","arguments":"{\"name\":\"book.open\",\"args\":{\"name\":\"52 Limonaire\"}}"}}]}"#,
        );
        assert_eq!(turn.tool_calls[0].name, "command");
        assert_eq!(turn.tool_calls[0].arguments["id"], "book.open");
    }

    #[test]
    fn command_name_becomes_id() {
        let turn = parse_reply(
            r#"{"tool_calls":[{"name":"command","arguments":{"name":"book.open","args":{"name":"52 Limonaire"}}}]}"#,
        );
        assert_eq!(turn.tool_calls[0].arguments["id"], "book.open");
        assert_eq!(turn.tool_calls[0].arguments["args"]["name"], "52 Limonaire");
    }
}
