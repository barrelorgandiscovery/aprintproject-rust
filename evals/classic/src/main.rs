//! Plays one scenario against a running studio and records everything.
//!
//! `evals-classic <scenarios.json> <id> <port> <out dir>`
//!
//! The assistant is the one the studio ships: `aprint_assistant::run_turn`. The
//! tools reach the studio over its MCP port, so the books are real ones.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aprint_assistant::{run_turn, ClientConfig, Provider, StudioTools, TurnEvent, TurnRequest};
use serde_json::{json, Value};

type Failure = Box<dyn std::error::Error>;

/// Studio tools over streamable HTTP, with a log of each call.
struct Studio {
    http: reqwest::blocking::Client,
    url: String,
    session: String,
    log: Arc<Mutex<Vec<Value>>>,
}

impl Studio {
    fn connect(port: u16) -> Result<Self, Failure> {
        let http = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(120))
            .build()?;
        let url = format!("http://127.0.0.1:{port}/mcp");
        let hello = json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "evals-classic", "version": "0.1.0" }
            }
        });
        let answer = http
            .post(&url)
            .header("Accept", "application/json, text/event-stream")
            .json(&hello)
            .send()?;
        let session = answer
            .headers()
            .get("mcp-session-id")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string();
        let _ = answer.text()?;
        let studio = Self {
            http,
            url,
            session,
            log: Arc::new(Mutex::new(Vec::new())),
        };
        studio.post(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))?;
        Ok(studio)
    }

    fn post(&self, body: &Value) -> Result<String, Failure> {
        Ok(self
            .http
            .post(&self.url)
            .header("Accept", "application/json, text/event-stream")
            .header("Mcp-Session-Id", &self.session)
            .header("MCP-Protocol-Version", "2025-03-26")
            .json(body)
            .send()?
            .text()?)
    }

    /// Same result text as the in-process channel: the body, or `{"error": …}`.
    fn call(&self, name: &str, arguments: &Value) -> String {
        let body = json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        });
        let raw = match self.post(&body) {
            Ok(raw) => raw,
            Err(err) => return json!({ "error": err.to_string() }).to_string(),
        };
        let message = raw
            .lines()
            .map(|line| line.strip_prefix("data:").unwrap_or(line).trim())
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|value| value.get("result").is_some() || value.get("error").is_some());
        let Some(message) = message else {
            return json!({ "error": format!("no MCP answer: {raw}") }).to_string();
        };
        if let Some(error) = message.pointer("/error/message").and_then(Value::as_str) {
            return json!({ "error": error }).to_string();
        }
        message
            .pointer("/result/content/0/text")
            .and_then(Value::as_str)
            .unwrap_or("{}")
            .to_string()
    }

    fn json(&self, name: &str, arguments: Value) -> Value {
        let text = self.call(name, &arguments);
        serde_json::from_str(&text).unwrap_or(Value::String(text))
    }
}

impl StudioTools for Studio {
    fn call_tool(&self, name: &str, arguments: &Value) -> String {
        let result = self.call(name, arguments);
        if let Ok(mut log) = self.log.lock() {
            let parsed = serde_json::from_str(&result).unwrap_or(Value::String(result.clone()));
            log.push(json!({ "tool": name, "arguments": arguments, "result": parsed }));
        }
        result
    }
}

/// Provider settings the studio saved. The key stays in memory.
fn saved_config() -> Result<ClientConfig, Failure> {
    let folder = Path::new(&std::env::var("HOME")?).join(".config/aprint-studio");
    let read = |name: &str| -> Result<Value, Failure> {
        Ok(serde_json::from_str(&std::fs::read_to_string(
            folder.join(name),
        )?)?)
    };
    let preferences = read("preferences.json")?;
    let text = |key: &str| preferences[key].as_str().unwrap_or("").to_string();
    let provider = text("ai_provider");
    let secrets = read("ai-secrets.json")?;
    Ok(ClientConfig {
        provider: Provider::from_code(&provider).ok_or("unknown provider")?,
        model: text("ai_model"),
        base_url: text("ai_base_url"),
        api_key: std::env::var("APRINT_AI_API_KEY")
            .unwrap_or_else(|_| secrets[&provider].as_str().unwrap_or("").to_string()),
    })
}

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().collect();
    let [_, file, id, port, out] = args.as_slice() else {
        return Err("usage: evals-classic <scenarios.json> <id> <port> <out dir>".into());
    };
    let scenarios: Value = serde_json::from_str(&std::fs::read_to_string(file)?)?;
    let scenario = scenarios["scenarios"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|item| item["id"].as_str() == Some(id))
        .ok_or("unknown scenario")?
        .clone();
    let out = Path::new(out);
    std::fs::create_dir_all(out)?;
    let config = saved_config()?;
    let model = config.model.clone();
    let studio = Studio::connect(port.parse()?)?;
    // A scenario starts on an empty desk.
    while studio
        .json("query", json!({ "target": "book" }))
        .get("error")
        .is_none()
    {
        studio.json(
            "command",
            json!({ "id": "book.close", "args": { "confirm": true } }),
        );
    }

    let mut history: Vec<(String, String)> = Vec::new();
    let mut facts: Vec<String> = Vec::new();
    let mut turns = Vec::new();
    for (index, user) in scenario["turns"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let user = user.as_str().unwrap_or("").to_string();
        if let Ok(mut log) = studio.log.lock() {
            log.clear();
        }
        let request = TurnRequest {
            config: config.clone(),
            language: "fr".into(),
            history: history.clone(),
            facts: facts.clone(),
            user: user.clone(),
            send_book_summary: true,
            send_hole_list: false,
            max_steps: 24,
        };
        let (mut asked, mut done) = (Vec::new(), Vec::new());
        let start = Instant::now();
        let result = run_turn(
            &studio,
            &request,
            &AtomicBool::new(false),
            |event| match event {
                TurnEvent::Tool { name, detail } => asked.push(format!("{name} {detail}")),
                TurnEvent::Fact(fact) => done.push(fact.log),
                _ => {}
            },
        );
        let seconds = start.elapsed().as_secs_f64();
        // run_turn opens with eight reads of its own; the rest is the model's.
        let calls: Vec<Value> = studio
            .log
            .lock()
            .map(|log| log.iter().skip(8).cloned().collect())
            .unwrap_or_default();
        let (reply, error) = match result {
            Ok(text) => (text, None),
            Err(err) => (String::new(), Some(err.to_string())),
        };
        eprintln!(
            "{id} turn {} {seconds:.0}s asked {asked:?} {}",
            index + 1,
            error.as_deref().unwrap_or("")
        );
        turns.push(json!({
            "user": user,
            "reply": reply,
            "error": error,
            "seconds": seconds,
            "asked": asked,
            "done": done,
            "calls": calls,
            "book": studio.json("query", json!({ "target": "book" })),
            "holes": studio.json("query", json!({ "target": "holes" }))["holes"],
            "checks": studio.json("query", json!({ "target": "checks" })),
        }));
        facts.extend(done);
        history.push(("user".into(), user));
        history.push(("assistant".into(), reply));
        let record = json!({ "scenario": scenario, "model": model, "turns": turns });
        std::fs::write(
            out.join(format!("{id}.json")),
            serde_json::to_string_pretty(&record)?,
        )?;
        if error.is_some() {
            break;
        }
    }
    let book = out.join(format!("{id}.book"));
    studio.json(
        "command",
        json!({ "id": "book.save", "args": { "path": book, "confirm": true } }),
    );
    Ok(())
}
