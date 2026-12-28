//! Cursor Cloud Agents API. Official chat path: URL plus a user API key.

use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::client::{
    ChatMessage, ClientConfig, ClientError, ClientProgress, ModelTurn, ToolCall, ToolSpec,
};

const DEFAULT_ROOT: &str = "https://api.cursor.com";
const POLL: Duration = Duration::from_secs(1);
const WAIT: Duration = Duration::from_secs(600);
const GET_TIMEOUT: Duration = Duration::from_secs(60);
const POST_TIMEOUT: Duration = Duration::from_secs(120);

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

/// True when `base_url` is the official Cursor Cloud Agents API.
pub fn uses_cloud_api(base_url: &str) -> bool {
    let url = base_url.trim().trim_end_matches('/');
    if url.is_empty() {
        return false;
    }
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
    cancel: Option<&AtomicBool>,
    on_progress: &mut dyn FnMut(ClientProgress),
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
    check_cancel(cancel)?;
    on_progress(ClientProgress::Status("creating".into()));
    let prompt = full_prompt(messages, tools);
    let (agent_id, run_id) = if let Some(agent_id) = session.agent_id.clone() {
        let run_id = follow_up(config, &root, &agent_id, &prompt, cancel, on_progress)?;
        (agent_id, run_id)
    } else {
        create_agent(config, &root, &prompt)?
    };
    session.agent_id = Some(agent_id.clone());
    drop(session);
    let text = wait_run(config, &root, &agent_id, &run_id, cancel, on_progress)?;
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
         The SYSTEM block already contains desk, book, catalog, library, and compact capabilities.\n\
         Do not query those again unless you need a fresh state after a command.\n\
         After the needed tools have run, reply with plain text. Do not repeat the same query.\n\
         One book edit per turn. If a command returns needs_confirm, ask the person and wait for yes.\n\
         MIDI: midi.scan, midi.fit, propose the best transposition, import only after the person accepts.\n\
         Export: export.wav, export.ogg, export.pdf, export.movie, or export.midi. Show the path.\n\
         Arrangement: propose under the scale constraints, ask, then hole.add_many once.\n\
         To remove, shorten, or move holes: script.run with args.source (Lua) and args.dry_run true, then again without dry_run.\n\
         query target help with topic lua gives the script rules and tested scripts. model.build and model.run use the model editor.\n\
         query target checks lists book problems. There is no target book.problems.\n\
         To show the staff score, command view.score with args.show true.\n\
         query target capabilities returns uncovered_notes. An empty list means every scale note has a sample.\n\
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
    cancel: Option<&AtomicBool>,
    on_progress: &mut dyn FnMut(ClientProgress),
) -> Result<String, ClientError> {
    match post(
        config,
        &format!("{root}/v1/agents/{agent_id}/runs"),
        &json!({ "prompt": { "text": prompt } }),
    ) {
        Ok(value) => run_id_from(&value, "Cursor follow-up: missing run id"),
        Err(err) if is_busy(&err) => {
            on_progress(ClientProgress::Status("waiting_run".into()));
            wait_until_idle(config, root, agent_id, cancel, on_progress)?;
            check_cancel(cancel)?;
            let value = post(
                config,
                &format!("{root}/v1/agents/{agent_id}/runs"),
                &json!({ "prompt": { "text": prompt } }),
            )?;
            run_id_from(&value, "Cursor follow-up: missing run id")
        }
        Err(err) => Err(err),
    }
}

fn run_id_from(value: &Value, missing: &str) -> Result<String, ClientError> {
    value
        .pointer("/run/id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| ClientError::Message(missing.into()))
}

fn wait_until_idle(
    config: &ClientConfig,
    root: &str,
    agent_id: &str,
    cancel: Option<&AtomicBool>,
    on_progress: &mut dyn FnMut(ClientProgress),
) -> Result<(), ClientError> {
    let agent = get(config, &format!("{root}/v1/agents/{agent_id}"))?;
    let Some(run_id) = agent.get("latestRunId").and_then(Value::as_str) else {
        return Ok(());
    };
    match wait_run(config, root, agent_id, run_id, cancel, on_progress) {
        Err(err) if err.to_string() == "stopped" => Err(err),
        _ => Ok(()),
    }
}

fn wait_run(
    config: &ClientConfig,
    root: &str,
    agent_id: &str,
    run_id: &str,
    cancel: Option<&AtomicBool>,
    on_progress: &mut dyn FnMut(ClientProgress),
) -> Result<String, ClientError> {
    match stream_run(config, root, agent_id, run_id, cancel, on_progress) {
        Ok(text) => Ok(text),
        Err(err) if err.to_string() == "stopped" => Err(err),
        Err(_) => poll_run(config, root, agent_id, run_id, cancel, on_progress),
    }
}

fn stream_run(
    config: &ClientConfig,
    root: &str,
    agent_id: &str,
    run_id: &str,
    cancel: Option<&AtomicBool>,
    on_progress: &mut dyn FnMut(ClientProgress),
) -> Result<String, ClientError> {
    let response = http()?
        .get(format!("{root}/v1/agents/{agent_id}/runs/{run_id}/stream"))
        .bearer_auth(config.api_key.trim())
        .header("Accept", "text/event-stream")
        .timeout(WAIT)
        .send()
        .map_err(|err| ClientError::Message(err.to_string()))?;
    if !response.status().is_success() {
        return Err(ClientError::Message(format!(
            "HTTP {}: stream",
            response.status()
        )));
    }
    let mut event = String::new();
    let mut data = String::new();
    let mut assistant = String::new();
    let reader = BufReader::new(response);
    for line in reader.lines() {
        if cancelled(cancel) {
            cancel_run(config, root, agent_id, run_id);
            return Err(ClientError::Message("stopped".into()));
        }
        let line = line.map_err(|err| ClientError::Message(err.to_string()))?;
        if line.is_empty() {
            if let Some(done) = handle_sse(&event, &data, &mut assistant, on_progress)? {
                return Ok(done);
            }
            event.clear();
            data.clear();
            continue;
        }
        if let Some(rest) = line.strip_prefix("event:") {
            event = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("data:") {
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(rest.trim_start());
        }
    }
    if !event.is_empty() || !data.is_empty() {
        if let Some(done) = handle_sse(&event, &data, &mut assistant, on_progress)? {
            return Ok(done);
        }
    }
    Err(ClientError::Message("Cursor stream ended".into()))
}

fn handle_sse(
    event: &str,
    data: &str,
    assistant: &mut String,
    on_progress: &mut dyn FnMut(ClientProgress),
) -> Result<Option<String>, ClientError> {
    let value = serde_json::from_str::<Value>(data).unwrap_or(json!({}));
    match event {
        "status" => {
            let status = value.get("status").and_then(Value::as_str).unwrap_or("");
            on_progress(ClientProgress::Status(status_code(status).into()));
            Ok(None)
        }
        "thinking" => {
            on_progress(ClientProgress::Status("thinking".into()));
            Ok(None)
        }
        "assistant" => {
            if let Some(text) = value.get("text").and_then(Value::as_str) {
                assistant.push_str(text);
                if let Some(visible) = visible_partial(assistant) {
                    on_progress(ClientProgress::Status("writing".into()));
                    on_progress(ClientProgress::Partial(visible));
                }
            }
            Ok(None)
        }
        "result" => {
            let status = value.get("status").and_then(Value::as_str).unwrap_or("");
            let text = value
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or(assistant)
                .to_string();
            match status {
                "FINISHED" | "" => Ok(Some(text)),
                "CANCELLED" => Err(ClientError::Message("stopped".into())),
                other => Err(ClientError::Message(format!("Cursor run {other}"))),
            }
        }
        "error" => {
            let detail = value
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("stream error");
            Err(ClientError::Message(detail.into()))
        }
        "done" => {
            if assistant.trim().is_empty() {
                Ok(None)
            } else {
                Ok(Some(assistant.clone()))
            }
        }
        _ => Ok(None),
    }
}

fn poll_run(
    config: &ClientConfig,
    root: &str,
    agent_id: &str,
    run_id: &str,
    cancel: Option<&AtomicBool>,
    on_progress: &mut dyn FnMut(ClientProgress),
) -> Result<String, ClientError> {
    let started = Instant::now();
    loop {
        if cancelled(cancel) {
            cancel_run(config, root, agent_id, run_id);
            return Err(ClientError::Message("stopped".into()));
        }
        let value = get(
            config,
            &format!("{root}/v1/agents/{agent_id}/runs/{run_id}"),
        )?;
        let status = value.get("status").and_then(Value::as_str).unwrap_or("");
        on_progress(ClientProgress::Status(status_code(status).into()));
        match status {
            "FINISHED" => {
                return Ok(value
                    .get("result")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string());
            }
            "CANCELLED" => return Err(ClientError::Message("stopped".into())),
            "ERROR" | "EXPIRED" => {
                let detail = value
                    .get("result")
                    .and_then(Value::as_str)
                    .unwrap_or(status);
                return Err(ClientError::Message(format!("Cursor run {detail}")));
            }
            _ => {}
        }
        if started.elapsed() > WAIT {
            cancel_run(config, root, agent_id, run_id);
            return Err(ClientError::Message("Cursor run timed out".into()));
        }
        std::thread::sleep(POLL);
    }
}

fn status_code(status: &str) -> &'static str {
    match status {
        "CREATING" => "creating",
        "WAITING_FOR_BACKGROUND_WORK" => "waiting_run",
        _ => "thinking",
    }
}

fn visible_partial(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.starts_with('{') || trimmed.starts_with("```") {
        return None;
    }
    Some(trimmed.to_string())
}

fn cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|flag| flag.load(Ordering::Relaxed))
}

fn check_cancel(cancel: Option<&AtomicBool>) -> Result<(), ClientError> {
    if cancelled(cancel) {
        Err(ClientError::Message("stopped".into()))
    } else {
        Ok(())
    }
}

fn is_busy(err: &ClientError) -> bool {
    let text = err.to_string();
    text.contains("409") && text.contains("agent_busy")
}

fn cancel_run(config: &ClientConfig, root: &str, agent_id: &str, run_id: &str) {
    let _ = post(
        config,
        &format!("{root}/v1/agents/{agent_id}/runs/{run_id}/cancel"),
        &json!({}),
    );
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
    send(
        http()?
            .get(url)
            .bearer_auth(config.api_key.trim())
            .timeout(GET_TIMEOUT),
    )
}

fn post(config: &ClientConfig, url: &str, body: &Value) -> Result<Value, ClientError> {
    send(
        http()?
            .post(url)
            .bearer_auth(config.api_key.trim())
            .timeout(POST_TIMEOUT)
            .json(body),
    )
}

fn http() -> Result<reqwest::blocking::Client, ClientError> {
    reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(WAIT)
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
        assert!(!uses_cloud_api(""));
        assert!(uses_cloud_api("https://api.cursor.com"));
        assert!(uses_cloud_api("https://api.cursor.com/v1"));
        assert!(!uses_cloud_api("https://api.grok.com/v1"));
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

    #[test]
    fn busy_conflict_is_recognized() {
        let err = crate::client::ClientError::Message(
            "HTTP 409 Conflict: {\"error\":{\"code\":\"agent_busy\"}}".into(),
        );
        assert!(super::is_busy(&err));
    }

    #[test]
    fn tool_json_is_not_shown_as_partial_text() {
        assert_eq!(super::visible_partial("{\"tool_calls\":[]}"), None);
        assert_eq!(
            super::visible_partial("The book is ready."),
            Some("The book is ready.".into())
        );
    }

    #[test]
    fn stream_assistant_delta_is_kept() {
        let mut assistant = String::new();
        let mut seen = Vec::new();
        super::handle_sse(
            "assistant",
            "{\"text\":\"The book \"}",
            &mut assistant,
            &mut |progress| seen.push(progress),
        )
        .expect("delta");
        super::handle_sse(
            "assistant",
            "{\"text\":\"is ready.\"}",
            &mut assistant,
            &mut |progress| seen.push(progress),
        )
        .expect("delta");
        assert_eq!(assistant, "The book is ready.");
        assert!(seen.iter().any(|progress| matches!(
            progress,
            crate::client::ClientProgress::Partial(text) if text == "The book is ready."
        )));
    }
}
