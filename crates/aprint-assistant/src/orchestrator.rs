//! One chat turn: RAG, studio reads, then the MCP tools until the model answers.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::client::{
    complete_progress, mcp_tools, ChatMessage, ClientConfig, ClientError, ClientProgress,
};
use crate::digest;
use crate::facts::{self, Fact};
use crate::rag;

const DEFAULT_MAX_STEPS: usize = 24;

/// After this time the model gets no more tools and must answer.
const TURN_BUDGET: Duration = Duration::from_secs(240);

/// Help and catalog reads in one turn. More than this is a search that goes nowhere.
const HELP_READS: usize = 4;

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
    /// What commands did in earlier turns, oldest first. See [`Fact::log`].
    pub facts: Vec<String>,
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
    Tool {
        name: String,
        detail: String,
    },
    /// A command had an effect. It stands even when the turn fails later.
    Fact(Fact),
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
    let holes = if request.send_hole_list || request.send_book_summary {
        call_query(tools_client, "holes")
    } else {
        json!({ "skipped": true })
    };
    let catalog = call_query(tools_client, "catalog");
    let library = call_query(tools_client, "library");
    let capabilities = compact_capabilities(&call_query(tools_client, "capabilities"));

    let mut system = String::new();
    system.push_str(include_str!("../prompts/system.md"));
    system.push_str(&request.language);
    system.push_str(".\n");
    system.push_str(&instrument_folder_hint(
        &std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    ));
    system.push('\n');
    system.push_str(&rag::context_block(
        &request.user,
        &request.history,
        &organ_name(&book),
    ));
    system.push_str("\nCurrent desk:\n");
    system.push_str(&digest::desk(desk).to_string());
    system.push_str("\nCurrent book:\n");
    system.push_str(&compact_book(&book).to_string());
    system.push_str("\nCurrent scale:\n");
    system.push_str(&compact_scale(&scale).to_string());
    system.push_str("\nChecks:\n");
    system.push_str(&digest::checks(&checks).to_string());
    if request.send_hole_list {
        system.push_str("\nHoles:\n");
        system.push_str(&digest::holes(&holes).to_string());
    } else if request.send_book_summary {
        system.push_str("\nHoles, counted per group:\n");
        system.push_str(&digest::overview(&holes).to_string());
    }
    system.push_str("\nCatalog ids:\n");
    system.push_str(&catalog_ids(&catalog).to_string());
    system.push_str("\nLibrary:\n");
    system.push_str(&compact_library(&library).to_string());
    system.push_str("\nCapabilities:\n");
    system.push_str(&capabilities.to_string());
    if !request.history.is_empty() {
        system.push_str("\nWhat your commands did in earlier turns, oldest first. You did nothing else, but the person may have worked on the book since:\n");
        if request.facts.is_empty() {
            system.push_str("nothing\n");
        }
        for fact in &request.facts {
            system.push_str(fact);
            system.push('\n');
        }
    }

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
    let mut guard = Guard::new(user_confirmed(&request.user));
    let started = Instant::now();
    let mut reminded = false;
    for _ in 0..max_steps {
        if started.elapsed() > TURN_BUDGET {
            break;
        }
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
            if !reminded && guard.left_undone(&request.user, &text) {
                reminded = true;
                messages.push(ChatMessage::Assistant {
                    text,
                    tool_calls: Vec::new(),
                });
                messages.push(ChatMessage::User(NOTHING_RAN.into()));
                continue;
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
            let known = guard.facts.len();
            let result = guard.call(tools_client, &call.name, &call.arguments);
            for fact in &guard.facts[known..] {
                on_event(TurnEvent::Fact(fact.clone()));
            }
            messages.push(ChatMessage::Tool {
                id: call.id,
                name: call.name,
                content: result,
            });
        }
    }
    on_event(TurnEvent::Status("thinking".into()));
    messages.push(ChatMessage::User(guard.closing()));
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

/// Sent once when a reply may tell of an action and no command had an effect.
const NOTHING_RAN: &str = "No command changed, opened, or wrote anything this turn. \
    If your reply says that something was imported, changed, or saved, or that you will do it, \
    call the command now, then report its result. \
    If you only read or explained, or if you must ask the person first, send the same reply again.";

/// Whether a reply given without any action may be a promise, such as "I apply
/// option 1", or a false report. The person would believe it is done.
///
/// It looks at the shape and not at the words, so it holds in each language. A
/// question on either side, or a long answer, is an explanation.
fn may_announce(user: &str, reply: &str) -> bool {
    const PROMISE_LENGTH: usize = 400;
    !user.contains('?') && !reply.contains('?') && reply.chars().count() <= PROMISE_LENGTH
}

/// Instrument and scale name of the open book. Empty without a book, or when the
/// person does not send the book summary.
fn organ_name(book: &Value) -> String {
    ["instrument", "scale"]
        .iter()
        .filter_map(|key| book.get(key).and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join(" ")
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

/// What one turn has already read and done.
#[derive(Default)]
struct Guard {
    /// The person said yes in the message of this turn.
    confirmed: bool,
    seen_queries: Vec<String>,
    help_reads: usize,
    /// The one book edit of the turn is used.
    edited: bool,
    /// A command or a view had an effect.
    acted: bool,
    facts: Vec<Fact>,
}

impl Guard {
    fn new(confirmed: bool) -> Self {
        Self {
            confirmed,
            ..Self::default()
        }
    }

    /// Whether the reply may tell of something that no command did. After a yes,
    /// the person waits for a book or a file, and opening a window is not enough.
    fn left_undone(&self, user: &str, reply: &str) -> bool {
        if self.confirmed {
            self.facts.is_empty()
        } else {
            !self.acted && may_announce(user, reply)
        }
    }

    fn call(&mut self, tools: &dyn StudioTools, name: &str, arguments: &Value) -> String {
        match name {
            "query" => self.query(tools, arguments),
            "command" => self.command(tools, arguments),
            _ => {
                let result = run_tool(tools, name, arguments);
                self.acted |= facts::acted(&parsed(&result));
                result
            }
        }
    }

    fn query(&mut self, tools: &dyn StudioTools, arguments: &Value) -> String {
        let key = mcp_arguments("query", arguments).to_string();
        if self.seen_queries.contains(&key) {
            return json!({
                "repeated": true,
                "note": "This query already ran this turn. Use the previous result and reply."
            })
            .to_string();
        }
        if matches!(arguments["target"].as_str(), Some("help" | "catalog")) {
            self.help_reads += 1;
            if self.help_reads > HELP_READS {
                return json!({
                    "note": "No more help this turn. Act with the commands you know, or reply and say what is missing."
                })
                .to_string();
            }
        }
        self.seen_queries.push(key);
        let raw = run_tool(tools, "query", arguments);
        compact_query_result(arguments, &raw)
    }

    fn command(&mut self, tools: &dyn StudioTools, arguments: &Value) -> String {
        let id = command_id(arguments);
        let mut args = mcp_arguments("command", arguments);
        if wants_confirm(&args) && !self.confirmed {
            if let Some(object) = args.get_mut("args").and_then(Value::as_object_mut) {
                object.insert("confirm".into(), json!(false));
            }
        }
        let edits = is_book_edit(&id) && !is_dry_run(&args);
        if edits && self.edited {
            return json!({
                "error": "one book edit per turn. Reply now and wait for the person."
            })
            .to_string();
        }
        let raw = tools.call_tool("command", &args);
        let result = parsed(&raw);
        if facts::acted(&result) {
            self.acted = true;
            self.edited |= edits;
            self.facts.extend(facts::read(&id, &result));
            // The studio is not what it was: the same question has a new answer.
            self.seen_queries.clear();
        }
        match result {
            Value::Null => raw,
            result => digest::desk(result).to_string(),
        }
    }

    /// Last message of a turn that ran out of steps or time.
    fn closing(&self) -> String {
        let done = match self.facts.as_slice() {
            [] => "No command changed, opened, or wrote anything this turn: say so.".to_string(),
            facts => {
                let logs: Vec<&str> = facts.iter().map(|fact| fact.log.as_str()).collect();
                format!("What commands did this turn: {}.", logs.join("; "))
            }
        };
        format!(
            "Stop calling tools. Answer the person now, in their language, using the tool results already returned. {done}"
        )
    }
}

fn parsed(result: &str) -> Value {
    serde_json::from_str(result).unwrap_or(Value::Null)
}

fn command_id(arguments: &Value) -> String {
    arguments
        .get("id")
        .or_else(|| arguments.get("name"))
        .or_else(|| arguments.get("command"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn wants_confirm(arguments: &Value) -> bool {
    arguments
        .get("args")
        .and_then(|args| args.get("confirm"))
        .and_then(Value::as_bool)
        == Some(true)
}

/// A script that counts without writing.
fn is_dry_run(arguments: &Value) -> bool {
    arguments
        .get("args")
        .and_then(|args| args.get("dry_run"))
        .and_then(Value::as_bool)
        == Some(true)
}

fn is_book_edit(id: &str) -> bool {
    matches!(
        id,
        "edit.undo"
            | "edit.redo"
            | "edit.paste"
            | "edit.delete"
            | "edit.merge"
            | "edit.transpose"
            | "edit.octave_up"
            | "edit.octave_down"
            | "edit.pick"
            | "edit.ligature"
            | "hole.add"
            | "hole.add_many"
            | "script.run"
            | "model.run"
    )
}

fn user_confirmed(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "oui", "yes", "ok", "okay", "d'accord", "daccord", "confirme", "confirm", "vas-y",
        "go ahead", "ja", "jawohl", "doe maar", "akkoord",
    ]
    .iter()
    .any(|word| {
        lower
            .split(|ch: char| !ch.is_alphanumeric() && ch != '\'')
            .any(|token| token == *word)
    })
}

fn compact_query_result(arguments: &Value, raw: &str) -> String {
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return raw.to_string();
    };
    let target = arguments
        .get("target")
        .and_then(Value::as_str)
        .unwrap_or("desk");
    match target {
        "capabilities" | "instrument" => compact_capabilities(&value).to_string(),
        "desk" => digest::desk(value).to_string(),
        "holes" => digest::holes(&value).to_string(),
        "checks" => digest::checks(&value).to_string(),
        "library" => compact_library(&value).to_string(),
        "book" => compact_book(&value).to_string(),
        // A named command comes whole. Its id alone would teach nothing.
        "catalog" if arguments.get("name").is_none() && arguments.get("topic").is_none() => {
            catalog_ids(&value).to_string()
        }
        _ => raw.to_string(),
    }
}

fn compact_capabilities(value: &Value) -> Value {
    if value.get("skipped").is_some() || value.get("error").is_some() || value.get("text").is_some()
    {
        return value.clone();
    }
    json!({
        "name": value.get("name"),
        "scale": value.get("scale"),
        "notes": value.get("notes"),
        "tracks": value.get("tracks"),
        "groups": value.get("groups"),
        "playable": value.get("playable"),
        "uncovered_notes": value.get("uncovered_notes"),
        "sample_count": value.get("samples").and_then(Value::as_array).map(Vec::len),
        "min_hole_mm": value.get("min_hole_mm"),
        "min_gap_mm": value.get("min_gap_mm"),
    })
}

fn compact_book(value: &Value) -> Value {
    if value.get("skipped").is_some() || value.get("error").is_some() || value.get("text").is_some()
    {
        return value.clone();
    }
    json!({
        "title": value.get("title"),
        "instrument": value.get("instrument"),
        "scale": value.get("scale"),
        "tracks": value.get("tracks"),
        "holes": value.get("holes"),
        "length_us": value.get("length_us"),
        "dirty": value.get("dirty"),
        "groups": value.get("groups"),
        "speed_mm_s": value.get("speed_mm_s"),
        "min_hole_mm": value.get("min_hole_mm"),
        "min_gap_mm": value.get("min_gap_mm"),
    })
}

fn compact_scale(value: &Value) -> Value {
    if value.get("skipped").is_some() || value.get("error").is_some() || value.get("text").is_some()
    {
        return value.clone();
    }
    json!({
        "name": value.get("name"),
        "groups": value.get("groups"),
        "track_count": value.get("tracks").and_then(Value::as_array).map(Vec::len),
        "tracks": value.get("tracks"),
    })
}

fn compact_library(value: &Value) -> Value {
    json!({
        "repository": value.get("repository"),
        "default_repository": value.get("default_repository"),
        "selected": value.get("selected"),
        "instruments": value.get("instruments").and_then(Value::as_array).map(|items| {
            items.iter().filter_map(|item| item.get("name").cloned()).collect::<Vec<_>>()
        }),
        "recent_books": value.get("recent_books"),
        "books": value.get("books").and_then(Value::as_array).map(|items| {
            items.iter().take(20).cloned().collect::<Vec<_>>()
        }),
    })
}

fn catalog_ids(value: &Value) -> Value {
    Value::Array(
        value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| item.get("id").cloned())
            .collect(),
    )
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
                for key in [
                    "book",
                    "group",
                    "selected",
                    "start_us",
                    "end_us",
                    "name",
                    "topic",
                    "path",
                    "instrument",
                ] {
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
    use super::{command_args, may_announce, Guard, StudioTools, HELP_READS};
    use serde_json::{json, Value};

    /// A studio whose scripts change the book unless they say otherwise.
    struct Scripts;

    impl StudioTools for Scripts {
        fn call_tool(&self, _name: &str, arguments: &Value) -> String {
            let same = arguments["args"]["source"] == "same";
            let dry_run = arguments["args"]["dry_run"] == true;
            json!({ "changed": !same, "dry_run": dry_run }).to_string()
        }
    }

    #[test]
    fn only_a_script_that_writes_uses_the_edit_of_the_turn() {
        let mut guard = Guard::default();
        let mut run = |args: Value| {
            let call = json!({ "id": "script.run", "args": args });
            guard.call(&Scripts, "command", &call)
        };
        for args in [
            json!({ "source": "thin", "dry_run": true }),
            json!({ "source": "same" }),
            json!({ "source": "thin" }),
            json!({ "source": "thin", "dry_run": true }),
        ] {
            let result = run(args.clone());
            assert!(!result.contains("error"), "{args}: {result}");
        }
        assert!(run(json!({ "source": "thin" })).contains("one book edit per turn"));
    }

    #[test]
    fn a_short_promise_is_not_taken_for_a_result() {
        let choice = "Je prends ta première option, écris-la dans le carton.";
        assert!(may_announce(
            choice,
            "J'applique l'option 1 : une note par attaque."
        ));
        assert!(!may_announce(choice, "Quelle option voulez-vous ?"));
        assert!(!may_announce(
            "Qu'est-ce qu'un registre ?",
            "Un jeu de tuyaux."
        ));
        assert!(!may_announce(choice, &"Une explication. ".repeat(40)));
    }

    #[test]
    fn a_model_command_lets_the_graph_be_read_again() {
        let mut guard = Guard::default();
        let mut call = |name: &str, args: Value| guard.call(&Scripts, name, &args);
        let query = json!({ "target": "model" });
        call("query", query.clone());
        assert!(call("query", query.clone()).contains("repeated"));
        call("command", json!({ "id": "model.script", "args": {} }));
        assert!(!call("query", query).contains("repeated"));
    }

    #[test]
    fn reads_and_dry_runs_are_not_an_action() {
        let mut guard = Guard::default();
        let mut run = |args: Value| {
            let call = json!({ "id": "script.run", "args": args });
            guard.call(&Scripts, "command", &call);
            guard.acted
        };
        assert!(!run(json!({ "source": "thin", "dry_run": true })));
        assert!(!run(json!({ "source": "same" })));
        assert!(run(json!({ "source": "thin" })));
        let mut guard = Guard::default();
        guard.call(
            &Scripts,
            "query",
            &json!({ "target": "help", "topic": "midi" }),
        );
        assert!(!guard.acted);
        assert!(guard.closing().contains("No command changed"));
    }

    #[test]
    fn a_yes_without_an_import_is_sent_back() {
        let mut guard = Guard::new(true);
        guard.call(
            &Scripts,
            "query",
            &json!({ "target": "help", "topic": "midi" }),
        );
        let reply = "Le carton est importé. Voulez-vous un arrangement ?";
        assert!(guard.left_undone("Oui, importe-le.", reply));
        guard.facts.push(crate::facts::Fact {
            done: crate::facts::Done::Opened {
                title: "Valse".into(),
                holes: Some(12),
            },
            log: String::new(),
        });
        assert!(!guard.left_undone("Oui, importe-le.", reply));
    }

    #[test]
    fn help_stops_after_a_few_reads() {
        let mut guard = Guard::default();
        let mut help = |topic: usize| {
            let query = json!({ "target": "help", "topic": topic.to_string() });
            guard.call(&Scripts, "query", &query)
        };
        assert!((0..HELP_READS).all(|topic| !help(topic).contains("No more help")));
        assert!(help(HELP_READS).contains("No more help"));
    }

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
    fn organ_name_reads_the_open_book() {
        let book = json!({ "instrument": "27 / 29 Flutes", "scale": "27-29" });
        assert_eq!(super::organ_name(&book), "27 / 29 Flutes 27-29");
        assert_eq!(super::organ_name(&json!({ "skipped": true })), "");
    }

    #[test]
    fn user_yes_is_a_confirmation() {
        assert!(super::user_confirmed(
            "Oui, importe avec cette transposition."
        ));
        assert!(!super::user_confirmed("Importe ce MIDI pour 52 Limonaire."));
    }

    #[test]
    fn capabilities_drop_the_sample_rows() {
        let compact = super::compact_capabilities(&json!({
            "name": "52 Limonaire Fournier",
            "playable": true,
            "uncovered_notes": [],
            "samples": [{ "name": "a" }, { "name": "b" }]
        }));
        assert_eq!(compact["sample_count"], 2);
        assert!(compact.get("samples").is_none());
        assert_eq!(compact["uncovered_notes"], json!([]));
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
