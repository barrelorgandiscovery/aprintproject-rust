//! In-memory session used by tests. No window, no audio device.

use std::sync::Mutex;

use aprint_host::{
    catalog_json, chord_voicing, command_known, music_json, AgentCall, AgentReply, Host,
};
use aprint_kernel::{
    check, merge_overlaps, Book, Hole, HoleId, ScaleBuilder, TimeUs, TrackDef, TrackIndex,
};
use serde_json::{json, Value};

use crate::AgentBackend;

pub struct MemoryAgent {
    inner: Mutex<MemoryState>,
}

struct MemoryState {
    host: Host,
    selection: Vec<u64>,
    tool: String,
    playhead_us: i64,
    windows: Vec<String>,
    focus: String,
    highlight: Option<String>,
    status: String,
}

impl Default for MemoryAgent {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryAgent {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(MemoryState {
                host: Host::new(),
                selection: Vec::new(),
                tool: "create".into(),
                playhead_us: 0,
                windows: vec!["studio".into()],
                focus: "studio".into(),
                highlight: None,
                status: "Ready".into(),
            }),
        }
    }

    pub fn with_overlapping_book() -> Self {
        let agent = Self::new();
        {
            let mut state = agent.inner.lock().expect("lock");
            let scale = ScaleBuilder::new("mcp-test")
                .width(aprint_kernel::Mm(100.0))
                .first_track_axis(aprint_kernel::Mm(5.0))
                .track_width(aprint_kernel::Mm(2.0))
                .intertrack(aprint_kernel::Mm(3.0))
                .speed_mm_s(40.0)
                .tracks(vec![TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: None,
                }])
                .build()
                .expect("scale");
            let mut book = Book::new(scale, "overlap");
            book.add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(400_000)))
                .unwrap();
            book.add_hole(Hole::new(TrackIndex(0), TimeUs(200_000), TimeUs(400_000)))
                .unwrap();
            state.host.open_book(book, None);
        }
        agent
    }
}

impl AgentBackend for MemoryAgent {
    fn call(&self, call: AgentCall) -> AgentReply {
        let mut state = self.inner.lock().expect("lock");
        match call {
            AgentCall::Query { target, args } => query(&state, &target, &args),
            AgentCall::Command { id, args } => command(&mut state, &id, &args),
            AgentCall::View { args } => view(&mut state, &args),
            AgentCall::Resource { uri } => resource(&state, &uri),
        }
    }
}

fn query(state: &MemoryState, target: &str, args: &Value) -> AgentReply {
    match target {
        "session" => AgentReply::ok(session_json(state)),
        "desk" => AgentReply::ok(desk_json(state)),
        "catalog" => AgentReply::ok(catalog_json()),
        "library" => AgentReply::ok(json!({
            "instruments": [],
            "scales": [],
            "default_repository": "data/repository"
        })),
        "instrument" | "capabilities" => AgentReply::err("no instrument is open or selected"),
        "music" => match state.host.active_book() {
            Some(book) => AgentReply::ok(music_json(book, args)),
            None => AgentReply::err("no active book"),
        },
        "tuning" => AgentReply::err("tuning needs a studio desk"),
        "midi" | "midi_fit" => AgentReply::err("midi needs a studio desk"),
        "help" => {
            let topic = args
                .get("topic")
                .or_else(|| args.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("help");
            let text = match topic {
                "book.new" => "command id book.new with args.instrument.",
                "library" | "library.open" => {
                    "query library lists instruments. The default repository is data/repository."
                }
                _ => "Read the desk, then run a catalog command.",
            };
            AgentReply::ok(json!({ "topic": topic, "text": text }))
        }
        "book" => match state.host.active_book() {
            Some(book) => AgentReply::ok(book_json(book)),
            None => AgentReply::err("no active book"),
        },
        "scale" => match state.host.active_book() {
            Some(book) => AgentReply::ok(json!({
                "name": book.scale().name(),
                "tracks": book.scale().tracks().len(),
            })),
            None => AgentReply::err("no active book"),
        },
        "holes" => match state.host.active_book() {
            Some(book) => AgentReply::ok(json!({
                "holes": book.holes().into_iter().filter(|(id, _)| {
                    args.get("selected").and_then(Value::as_bool) != Some(true)
                        || state.selection.contains(&id.0)
                }).map(|(id, hole)| json!({
                    "id": id.0,
                    "track": hole.track.0,
                    "start_us": hole.start.0,
                    "length_us": hole.length.0,
                })).collect::<Vec<_>>()
            })),
            None => AgentReply::err("no active book"),
        },
        "checks" => match state.host.active_book() {
            Some(book) => AgentReply::ok(json!({
                "issues": check(book).into_iter().map(|issue| json!({
                    "kind": format!("{:?}", issue.kind),
                    "holes": issue.holes.iter().map(|id| id.0).collect::<Vec<_>>(),
                })).collect::<Vec<_>>()
            })),
            None => AgentReply::err("no active book"),
        },
        other => AgentReply::err(format!("unknown query target {other}")),
    }
}

fn command(state: &mut MemoryState, id: &str, args: &Value) -> AgentReply {
    if !command_known(id) {
        return AgentReply::err(format!("unknown command {id}"));
    }
    match id {
        "edit.merge" => {
            let staged = {
                let Some(book) = state.host.active_book_mut() else {
                    return AgentReply::err("no active book");
                };
                match merge_overlaps(book) {
                    Ok(edit) => match edit.revert(book) {
                        Ok(()) => Ok(edit),
                        Err(err) => Err(err.to_string()),
                    },
                    Err(err) => Err(err.to_string()),
                }
            };
            match staged {
                Ok(edit) => {
                    if let Err(err) = state.host.apply(edit) {
                        return AgentReply::err(err.to_string());
                    }
                    state.status = "Merged overlapping holes.".into();
                    AgentReply::ok(desk_json(state))
                }
                Err(err) => AgentReply::err(err),
            }
        }
        "chord.voice" => match state.host.active_book() {
            Some(book) => match chord_voicing(book, args) {
                Ok(voiced) => AgentReply::ok(voiced.body),
                Err(err) => AgentReply::err(err),
            },
            None => AgentReply::err("no active book"),
        },
        "play.preview" => AgentReply::err("play.preview needs a studio desk"),
        "edit.undo" => match state.host.undo() {
            Ok(()) => AgentReply::ok(desk_json(state)),
            Err(err) => AgentReply::err(err.to_string()),
        },
        "book.open" => {
            let title = args
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("opened");
            let scale = ScaleBuilder::new("mcp-test")
                .width(aprint_kernel::Mm(100.0))
                .first_track_axis(aprint_kernel::Mm(5.0))
                .track_width(aprint_kernel::Mm(2.0))
                .intertrack(aprint_kernel::Mm(3.0))
                .speed_mm_s(40.0)
                .tracks(vec![TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: None,
                }])
                .build()
                .expect("scale");
            state.host.open_book(Book::new(scale, title), None);
            AgentReply::ok(session_json(state))
        }
        "window.scripts" => {
            if !state.windows.iter().any(|id| id == "scripts") {
                state.windows.push("scripts".into());
            }
            state.focus = "scripts".into();
            AgentReply::ok(desk_json(state))
        }
        "guide.highlight" => {
            state.highlight = args.get("name").and_then(Value::as_str).map(str::to_string);
            AgentReply::ok(desk_json(state))
        }
        "guide.clear" => {
            state.highlight = None;
            AgentReply::ok(desk_json(state))
        }
        other => AgentReply::ok(json!({
            "accepted": other,
            "desk": desk_json(state),
        })),
    }
}

fn view(state: &mut MemoryState, args: &Value) -> AgentReply {
    if let Some(name) = args.get("highlight").and_then(Value::as_str) {
        state.highlight = Some(name.to_string());
    }
    let mut body = desk_json(state);
    if args.get("include_image").and_then(Value::as_bool) == Some(true) {
        let png = tiny_png();
        body["image"] = json!("png");
        return AgentReply::ok_png(body, png);
    }
    AgentReply::ok(body)
}

fn resource(state: &MemoryState, uri: &str) -> AgentReply {
    match uri {
        "aprint://session" => AgentReply::ok(session_json(state)),
        "aprint://desk" => AgentReply::ok(desk_json(state)),
        "aprint://library" => AgentReply::ok(json!({ "instruments": [], "scales": [] })),
        "aprint://commands" => AgentReply::ok(catalog_json()),
        "aprint://docs/help" => AgentReply::ok(json!({ "text": "Read the desk, then command." })),
        other if other.starts_with("aprint://books/") => match state.host.active_book() {
            Some(book) => AgentReply::ok(book_json(book)),
            None => AgentReply::err("no active book"),
        },
        _ => AgentReply::err(format!("unknown resource {uri}")),
    }
}

fn session_json(state: &MemoryState) -> Value {
    json!({
        "books": state.host.open_books().into_iter().map(|(index, title, active)| json!({
            "index": index,
            "title": title,
            "active": active,
            "dirty": state.host.document_dirty(index),
        })).collect::<Vec<_>>(),
        "active": state.host.active_index(),
    })
}

fn desk_json(state: &MemoryState) -> Value {
    json!({
        "windows": state.windows,
        "focus": state.focus,
        "tool": state.tool,
        "selection": state.selection,
        "playhead_us": state.playhead_us,
        "highlight": state.highlight,
        "status": state.status,
        "hole_count": state.host.active_book().map(|book| book.hole_count()).unwrap_or(0),
    })
}

fn book_json(book: &Book) -> Value {
    json!({
        "title": book.title(),
        "scale": book.scale().name(),
        "holes": book.hole_count(),
        "length_us": book.length_us().0,
        "author": book.meta().author,
        "arranger": book.meta().arranger,
        "genre": book.meta().genre,
        "instrument": book.meta().instrument_name,
        "description": book.meta().description,
    })
}

fn tiny_png() -> Vec<u8> {
    // 1x1 PNG.
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}

#[allow(dead_code)]
fn _keep_hole_id(id: HoleId) -> u64 {
    id.0
}
