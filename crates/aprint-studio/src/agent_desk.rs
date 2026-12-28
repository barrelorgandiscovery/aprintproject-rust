//! Studio desk and command catalog for MCP.
//!
//! Child of `studio`, so it can read the window state the person sees.

use std::time::Duration;

use aprint_host::{catalog_json, command_known, AgentCall, AgentInbox, AgentReply};
use aprint_kernel::{check, Book, Hole, HoleId, TimeUs, TrackIndex};
use eframe::egui::{self, ColorImage};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

use super::{PendingView, StudioApp, Tool};

pub(super) struct AgentSlot {
    inbox: AgentInbox,
    pending_png: Arc<Mutex<Option<Arc<ColorImage>>>>,
    pending_view: Option<(std::sync::mpsc::Sender<AgentReply>, Value)>,
}

impl AgentSlot {
    pub(super) fn new(inbox: AgentInbox) -> Self {
        Self {
            inbox,
            pending_png: Arc::new(Mutex::new(None)),
            pending_view: None,
        }
    }
}

impl StudioApp {
    pub(super) fn arm_agent_wake(&mut self, ctx: &egui::Context) {
        if self.agent_wake_armed {
            return;
        }
        let Some(client) = self.agent_client.as_ref() else {
            return;
        };
        let ctx = ctx.clone();
        client.set_wake(std::sync::Arc::new(move || ctx.request_repaint()));
        self.agent_wake_armed = true;
    }

    pub(super) fn poll_agent(&mut self, ctx: &egui::Context) {
        let Some(slot) = self.agent.as_mut() else {
            return;
        };
        if let Some(image) = slot
            .pending_png
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
        {
            if let Some((reply, body)) = slot.pending_view.take() {
                match encode_png(&image) {
                    Ok(png) => {
                        let _ = reply.send(AgentReply::ok_png(body, png));
                    }
                    Err(err) => {
                        let _ = reply.send(AgentReply::err(err));
                    }
                }
            }
        }
        let mut calls = Vec::new();
        while let Some(item) = self.agent.as_ref().and_then(|slot| slot.inbox.try_recv()) {
            calls.push(item);
        }
        for (call, reply) in calls {
            if let AgentCall::View { args } = &call {
                if args.get("include_image").and_then(Value::as_bool) == Some(true) {
                    let body = self.handle_view(args, false).body;
                    let viewport = self.viewport_for(
                        args.get("window")
                            .and_then(Value::as_str)
                            .unwrap_or("studio"),
                    );
                    if let Some(slot) = self.agent.as_mut() {
                        slot.pending_view = Some((reply, body));
                        let sink = slot.pending_png.clone();
                        let shot = egui::ViewportCommand::Screenshot(
                            egui::ScreenshotCallback::new(move |image| {
                                if let Ok(mut slot) = sink.lock() {
                                    *slot = Some(image);
                                }
                            }),
                        );
                        if let Some(id) = viewport {
                            ctx.send_viewport_cmd_to(id, shot);
                        } else {
                            ctx.send_viewport_cmd(shot);
                        }
                        ctx.request_repaint();
                    }
                    continue;
                }
            }
            let answer = self.handle_agent(call);
            let _ = reply.send(answer);
        }
        if self.agent.is_some() {
            // Cross-thread request_repaint is not always enough to leave idle.
            // 50 ms keeps MCP and assistant tool calls moving without a 60 Hz loop.
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn handle_agent(&mut self, call: AgentCall) -> AgentReply {
        match call {
            AgentCall::Query { target, args } => self.handle_query(&target, &args),
            AgentCall::Command { id, args } => self.handle_command(&id, &args),
            AgentCall::View { args } => self.handle_view(&args, false),
            AgentCall::Resource { uri } => self.handle_resource(&uri),
        }
    }

    fn handle_query(&mut self, target: &str, args: &Value) -> AgentReply {
        match target {
            "session" => AgentReply::ok(self.session_json()),
            "desk" => AgentReply::ok(self.desk_json()),
            "catalog" => AgentReply::ok(catalog_query(args)),
            "library" => {
                self.ensure_instrument_library();
                AgentReply::ok(self.library_json())
            }
            "instrument" => self.query_instrument(args),
            "capabilities" => self.query_capabilities(args),
            "help" => AgentReply::ok(help_json(help_topic(args))),
            "book" => match self.host.active_book() {
                Some(book) => AgentReply::ok(book_json(book, self.host.is_dirty())),
                None => AgentReply::err("no active book"),
            },
            "scale" => match self.host.active_book() {
                Some(book) => AgentReply::ok(scale_json(book)),
                None => AgentReply::err("no active book"),
            },
            "holes" => self.query_holes(args),
            "checks" => match self.host.active_book() {
                Some(book) => AgentReply::ok(json!({
                    "issues": check(book).into_iter().map(|issue| json!({
                        "kind": format!("{:?}", issue.kind),
                        "holes": issue.holes.iter().map(|id| id.0).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>()
                })),
                None => AgentReply::err("no active book"),
            },
            other => AgentReply::err(format!(
                "unknown query target {other}. Use session, desk, book, scale, holes, checks, library, instrument, capabilities, catalog, or help."
            )),
        }
    }

    fn query_holes(&self, args: &Value) -> AgentReply {
        let Some(book) = self.host.active_book() else {
            return AgentReply::err("no active book");
        };
        let start = args.get("start_us").and_then(Value::as_i64);
        let end = args.get("end_us").and_then(Value::as_i64);
        let holes: Vec<Value> = book
            .holes()
            .into_iter()
            .filter(|(_, hole)| match (start, end) {
                (Some(start), Some(end)) => {
                    hole.start.0 < end && hole.start.0 + hole.length.0 > start
                }
                (Some(start), None) => hole.start.0 + hole.length.0 > start,
                (None, Some(end)) => hole.start.0 < end,
                (None, None) => true,
            })
            .map(|(id, hole)| {
                let mut row = json!({
                    "id": id.0,
                    "track": hole.track.0,
                    "start_us": hole.start.0,
                    "length_us": hole.length.0,
                    "selected": self.selection.contains(&id),
                });
                if let Some(object) = row.as_object_mut() {
                    if let Some(track) = book.scale().tracks().get(hole.track.0 as usize) {
                        match track {
                            aprint_kernel::TrackDef::Note {
                                midi,
                                pipe_stop_group,
                            } => {
                                object.insert("midi".into(), json!(midi));
                                object.insert("group".into(), json!(pipe_stop_group));
                            }
                            aprint_kernel::TrackDef::Percussion { midi, .. } => {
                                object.insert("midi".into(), json!(midi));
                            }
                            _ => {}
                        }
                    }
                }
                row
            })
            .collect();
        AgentReply::ok(json!({ "holes": holes }))
    }

    fn handle_command(&mut self, id: &str, args: &Value) -> AgentReply {
        if !command_known(id) {
            return AgentReply::err(format!("unknown command {id}"));
        }
        match id {
            "book.open" => self.cmd_open(args),
            "book.new" => self.cmd_new(args),
            "book.save" => self.cmd_save(args, false),
            "book.save_2010" => self.cmd_save(args, true),
            "book.close" => self.cmd_close(args),
            "book.activate" => self.cmd_activate(args),
            "edit.undo" => {
                self.undo();
                AgentReply::ok(self.desk_json())
            }
            "edit.redo" => {
                self.redo();
                AgentReply::ok(self.desk_json())
            }
            "edit.select_all" => {
                self.select_all();
                AgentReply::ok(self.desk_json())
            }
            "edit.clear_selection" => {
                self.selection.clear();
                AgentReply::ok(self.desk_json())
            }
            "edit.select" => self.cmd_select(args),
            "edit.copy" => {
                self.copy_selection();
                AgentReply::ok(self.desk_json())
            }
            "edit.paste" => {
                self.paste();
                AgentReply::ok(self.desk_json())
            }
            "edit.delete" => {
                self.delete_selection();
                AgentReply::ok(self.desk_json())
            }
            "edit.merge" => {
                if self.host.active_book().is_none() {
                    return AgentReply::err("no active book");
                }
                self.merge();
                AgentReply::ok(self.desk_json())
            }
            "edit.transpose" => {
                let semitones = args.get("semitones").and_then(Value::as_i64).unwrap_or(0) as i32;
                if self.host.active_book().is_none() {
                    return AgentReply::err("no active book");
                }
                self.transpose(semitones);
                AgentReply::ok(self.desk_json())
            }
            "edit.octave_up" => {
                if self.host.active_book().is_none() {
                    return AgentReply::err("no active book");
                }
                self.octave(12);
                AgentReply::ok(self.desk_json())
            }
            "edit.octave_down" => {
                if self.host.active_book().is_none() {
                    return AgentReply::err("no active book");
                }
                self.octave(-12);
                AgentReply::ok(self.desk_json())
            }
            "edit.pick" => {
                if self.host.active_book().is_none() {
                    return AgentReply::err("no active book");
                }
                self.pick_selection();
                AgentReply::ok(self.desk_json())
            }
            "edit.ligature" => {
                if self.host.active_book().is_none() {
                    return AgentReply::err("no active book");
                }
                self.ligature_selection();
                AgentReply::ok(self.desk_json())
            }
            "hole.add" => self.cmd_add_hole(args),
            "view.fit" => {
                self.pending_view = PendingView::FitHeight;
                AgentReply::ok(self.desk_json())
            }
            "view.scroll" => self.cmd_scroll(args),
            "view.tool" => self.cmd_tool(args),
            "view.layer" => self.cmd_layer(args),
            "view.playhead" => {
                if let Some(time) = args.get("time_us").and_then(Value::as_i64) {
                    self.playhead_us = time.max(0);
                }
                AgentReply::ok(self.desk_json())
            }
            "view.score" => {
                if let Some(show) = args.get("show").and_then(Value::as_bool) {
                    self.show_score = show;
                } else {
                    self.show_score = !self.show_score;
                }
                crate::preferences::update(|edit| edit.set_score_shown(self.show_score));
                AgentReply::ok(self.desk_json())
            }
            "play.start" => {
                if self.host.active_book().is_none() {
                    return AgentReply::err("no active book");
                }
                self.play();
                AgentReply::ok(self.desk_json())
            }
            "play.stop" => {
                self.halt_audio();
                self.status = crate::i18n::t().stopped.into();
                AgentReply::ok(self.desk_json())
            }
            "play.rewind" => {
                self.rewind();
                AgentReply::ok(self.desk_json())
            }
            "library.open" => self.cmd_library(args),
            "instrument.open" => self.cmd_instrument_open(args),
            "instrument.new" => self.cmd_instrument_new(args),
            "instrument.select" => self.cmd_instrument_select(args),
            "instrument.set" => self.cmd_instrument_set(args),
            "instrument.save" => self.cmd_instrument_save(args),
            "scale.open" => self.cmd_instrument_open(args),
            "scale.set" => self.cmd_scale_set(args),
            "scale.add_notes" => self.cmd_scale_add_notes(args),
            "scale.add_group" => self.cmd_scale_add_group(args),
            "sample.add" => self.cmd_sample_add(args),
            "sample.map" => self.cmd_sample_map(args),
            "window.scripts" => {
                #[cfg(not(target_arch = "wasm32"))]
                if !self.script_desk.is_open() {
                    self.script_desk.toggle();
                }
                AgentReply::ok(self.desk_json())
            }
            "window.model" => {
                #[cfg(not(target_arch = "wasm32"))]
                self.model_tools.open_editor();
                AgentReply::ok(self.desk_json())
            }
            "window.recognition" => {
                #[cfg(not(target_arch = "wasm32"))]
                self.open_recognition();
                AgentReply::ok(self.desk_json())
            }
            "window.capture" => {
                #[cfg(not(target_arch = "wasm32"))]
                self.open_capture();
                AgentReply::ok(self.desk_json())
            }
            "window.preferences" => {
                self.open_preferences();
                AgentReply::ok(self.desk_json())
            }
            "window.assistant" => {
                #[cfg(not(target_arch = "wasm32"))]
                self.assistant_desk.open();
                AgentReply::ok(self.desk_json())
            }
            "window.focus" => self.cmd_focus(args),
            "script.run" => self.cmd_script(args),
            "guide.highlight" => {
                self.guide = args.get("name").and_then(Value::as_str).map(str::to_string);
                if let Some(ids) = args.get("hole_ids").and_then(Value::as_array) {
                    self.selection = ids.iter().filter_map(Value::as_u64).map(HoleId).collect();
                    if let Some(first) = self.selection.iter().next().copied() {
                        self.scroll_to = Some(first);
                    }
                }
                AgentReply::ok(self.desk_json())
            }
            "guide.clear" => {
                self.guide = None;
                AgentReply::ok(self.desk_json())
            }
            other => AgentReply::err(format!("command {other} is not wired")),
        }
    }

    fn handle_view(&mut self, args: &Value, _image: bool) -> AgentReply {
        if let Some(name) = args.get("highlight").and_then(Value::as_str) {
            self.guide = Some(name.to_string());
        }
        if let Some(ids) = args.get("hole_ids").and_then(Value::as_array) {
            self.selection = ids.iter().filter_map(Value::as_u64).map(HoleId).collect();
            if let Some(first) = self.selection.iter().copied().next() {
                self.scroll_to = Some(first);
            }
        }
        if let Some(time) = args.get("scroll_to_us").and_then(Value::as_i64) {
            self.playhead_us = time.max(0);
        }
        if let Some(window) = args.get("window").and_then(Value::as_str) {
            let _ = self.cmd_focus(&json!({ "window": window }));
        }
        AgentReply::ok(self.desk_json())
    }

    fn handle_resource(&self, uri: &str) -> AgentReply {
        match uri {
            "aprint://session" => AgentReply::ok(self.session_json()),
            "aprint://desk" => AgentReply::ok(self.desk_json()),
            "aprint://library" => AgentReply::ok(self.library_json()),
            "aprint://commands" => AgentReply::ok(catalog_json()),
            "aprint://docs/help" => AgentReply::ok(help_json("help")),
            other if other.starts_with("aprint://books/") => match self.host.active_book() {
                Some(book) => AgentReply::ok(book_json(book, self.host.is_dirty())),
                None => AgentReply::err("no active book"),
            },
            other if other.starts_with("aprint://docs/") => {
                AgentReply::ok(help_json(other.trim_start_matches("aprint://docs/")))
            }
            _ => AgentReply::err(format!("unknown resource {uri}")),
        }
    }

    fn cmd_open(&mut self, args: &Value) -> AgentReply {
        match resolve_book_path(args) {
            Ok(path) => {
                self.open_book_path(path);
                if self.host.active_book().is_none() {
                    return AgentReply::err(self.status.clone());
                }
                AgentReply::ok(self.session_json())
            }
            Err(err) => AgentReply::err(err),
        }
    }

    fn cmd_new(&mut self, args: &Value) -> AgentReply {
        self.ensure_instrument_library();
        let title = args
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("Untitled");
        let instrument = args.get("instrument").and_then(Value::as_str);
        let resolved = if let Some(name) = instrument {
            match match_instrument_name(&self.instrument_names(), name) {
                Ok(found) => Some(found),
                Err(err) => return AgentReply::err(err),
            }
        } else {
            None
        };
        let scale = if let Some(name) = resolved.as_deref() {
            self.instruments
                .iter()
                .find(|item| item.instrument.name == name)
                .map(|item| item.instrument.scale.clone())
        } else {
            self.working_scale.clone().or_else(|| {
                self.instruments
                    .first()
                    .map(|item| item.instrument.scale.clone())
            })
        };
        let Some(scale) = scale else {
            return AgentReply::err(format!(
                "book.new needs an instrument or an open folder. Default repository: {}",
                default_repository().display()
            ));
        };
        if let Some(name) = resolved {
            self.selected_instrument = Some(name);
        }
        self.open_document(Book::new(scale, title), None);
        self.selection.clear();
        self.status = format!("Opened {title}.");
        AgentReply::ok(self.session_json())
    }

    fn cmd_save(&mut self, args: &Value, as_2010: bool) -> AgentReply {
        if self.host.active_book().is_none() {
            return AgentReply::err("no active book");
        }
        let path = args
            .get("path")
            .and_then(Value::as_str)
            .map(std::path::PathBuf::from)
            .or_else(|| self.host.active_path().map(std::path::Path::to_path_buf));
        let Some(path) = path else {
            return AgentReply::err("book.save needs path");
        };
        if path.exists()
            && args.get("confirm").and_then(Value::as_bool) != Some(true)
            && self.host.active_path() != Some(path.as_path())
        {
            return AgentReply::ok(json!({
                "needs_confirm": true,
                "path": path.display().to_string(),
            }));
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.write_book_file(path, as_2010);
        AgentReply::ok(self.session_json())
    }

    fn cmd_close(&mut self, args: &Value) -> AgentReply {
        let Some(index) = self.host.active_index() else {
            return AgentReply::err("no active book");
        };
        if self.host.document_dirty(index)
            && args.get("confirm").and_then(Value::as_bool) != Some(true)
        {
            return AgentReply::ok(json!({ "needs_confirm": true, "index": index }));
        }
        self.host.close_book(index);
        if index < self.document_views.len() {
            self.document_views.remove(index);
        }
        self.selection.clear();
        AgentReply::ok(self.session_json())
    }

    fn cmd_activate(&mut self, args: &Value) -> AgentReply {
        let Some(index) = args.get("index").and_then(Value::as_u64) else {
            return AgentReply::err("book.activate needs index");
        };
        if index as usize >= self.host.document_count() {
            return AgentReply::err("no book at that index");
        }
        self.activate_document(index as usize);
        AgentReply::ok(self.session_json())
    }

    fn cmd_select(&mut self, args: &Value) -> AgentReply {
        let Some(ids) = args.get("hole_ids").and_then(Value::as_array) else {
            return AgentReply::err("edit.select needs hole_ids");
        };
        self.selection = ids.iter().filter_map(Value::as_u64).map(HoleId).collect();
        AgentReply::ok(self.desk_json())
    }

    fn cmd_add_hole(&mut self, args: &Value) -> AgentReply {
        let track = args.get("track").and_then(Value::as_u64).unwrap_or(0) as u16;
        let start = args.get("start_us").and_then(Value::as_i64).unwrap_or(0);
        let length = args
            .get("length_us")
            .and_then(Value::as_i64)
            .unwrap_or(200_000);
        let Some(book) = self.host.active_book() else {
            return AgentReply::err("no active book");
        };
        let ids = crate::view::fresh_hole_ids(book.holes().into_iter().map(|(id, _)| id), 1);
        let hole = Hole::new(TrackIndex(track), TimeUs(start), TimeUs(length));
        if self.apply_edit(
            aprint_kernel::Edit::AddHoles {
                holes: vec![(ids[0], hole)],
            },
            "Added a hole.",
        ) {
            AgentReply::ok(self.desk_json())
        } else {
            AgentReply::err(self.status.clone())
        }
    }

    fn cmd_scroll(&mut self, args: &Value) -> AgentReply {
        if let Some(id) = args.get("hole_id").and_then(Value::as_u64) {
            self.scroll_to = Some(HoleId(id));
        }
        if let Some(time) = args.get("time_us").and_then(Value::as_i64) {
            self.playhead_us = time.max(0);
        }
        AgentReply::ok(self.desk_json())
    }

    fn cmd_tool(&mut self, args: &Value) -> AgentReply {
        let Some(name) = args.get("tool").and_then(Value::as_str) else {
            return AgentReply::err("view.tool needs tool");
        };
        self.tool = match name {
            "pan" => Tool::Pan,
            "create" => Tool::Create,
            "punch" => Tool::Punch,
            "select" => Tool::Select,
            "select_time" => Tool::SelectTime,
            "select_tracks" => Tool::SelectTracks,
            "space" => Tool::Space,
            "scale" => Tool::ScaleTimes,
            "zoom" => Tool::ZoomBox,
            "play_at_time" => Tool::PlayAtTime,
            other => return AgentReply::err(format!("unknown tool {other}")),
        };
        AgentReply::ok(self.desk_json())
    }

    fn cmd_layer(&mut self, args: &Value) -> AgentReply {
        match args.get("layer").and_then(Value::as_str) {
            Some("pitch") => {
                self.color_by_pitch = args.get("show").and_then(Value::as_bool).unwrap_or(true);
            }
            Some("stop") => {
                self.color_by_stop = args.get("show").and_then(Value::as_bool).unwrap_or(true);
            }
            Some("reference") => {
                self.show_reference_edge =
                    args.get("show").and_then(Value::as_bool).unwrap_or(true);
            }
            _ => return AgentReply::err("view.layer needs layer pitch, stop, or reference"),
        }
        AgentReply::ok(self.desk_json())
    }

    fn cmd_library(&mut self, args: &Value) -> AgentReply {
        let requested = args
            .get("path")
            .and_then(Value::as_str)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(default_repository);
        let path = match resolve_instrument_folder(&requested) {
            Ok(path) => path,
            Err(err) => return AgentReply::err(err),
        };
        self.open_library(&path);
        if self.library.is_none() {
            return AgentReply::err(self.status.clone());
        }
        if self.instruments.is_empty() {
            return AgentReply::err(format!(
                "no instrument bundle in {}. Default repository: {}",
                path.display(),
                default_repository().display()
            ));
        }
        AgentReply::ok(self.library_json())
    }

    fn cmd_focus(&mut self, args: &Value) -> AgentReply {
        let Some(window) = args.get("window").and_then(Value::as_str) else {
            return AgentReply::err("window.focus needs window");
        };
        match window {
            "studio" => {}
            "instrument" => self.open_instrument_editor(),
            "scripts" =>
            {
                #[cfg(not(target_arch = "wasm32"))]
                if !self.script_desk.is_open() {
                    self.script_desk.toggle();
                }
            }
            "model" => {
                #[cfg(not(target_arch = "wasm32"))]
                self.model_tools.open_editor();
            }
            "recognition" => {
                #[cfg(not(target_arch = "wasm32"))]
                self.open_recognition();
            }
            "capture" => {
                #[cfg(not(target_arch = "wasm32"))]
                self.open_capture();
            }
            "preferences" => self.open_preferences(),
            "assistant" => {
                #[cfg(not(target_arch = "wasm32"))]
                self.assistant_desk.open();
            }
            "new-book" => self.begin_new_book(),
            other => return AgentReply::err(format!("unknown window {other}")),
        }
        self.focus_window = window.to_string();
        AgentReply::ok(self.desk_json())
    }

    fn cmd_script(&mut self, args: &Value) -> AgentReply {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = args;
            return AgentReply::err("scripts stay on the desktop studio");
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(book) = self.host.active_book().cloned() else {
                return AgentReply::err("no active book");
            };
            let source = if let Some(source) = args.get("source").and_then(Value::as_str) {
                source.to_string()
            } else if let Some(name) = args.get("name").and_then(Value::as_str) {
                let Some(library) = self.library.as_ref() else {
                    return AgentReply::err("open an instrument folder first");
                };
                match library.read_book_script(name) {
                    Ok(source) => source,
                    Err(err) => return AgentReply::err(err.to_string()),
                }
            } else {
                return AgentReply::err("script.run needs name or source");
            };
            let root = self
                .library
                .as_ref()
                .map(|library| library.root().to_path_buf());
            let host = aprint_pipeline::share(aprint_pipeline::FolderHost::new(root));
            let selection: Vec<Hole> = self
                .selected_holes()
                .into_iter()
                .map(|(_, hole)| hole)
                .collect();
            match aprint_pipeline::run_book_script(
                &source,
                &book,
                &selection,
                self.selected_instrument.as_deref(),
                &[],
                &host,
            ) {
                Ok(run) => {
                    match run.effect {
                        aprint_pipeline::BookEffect::None => {}
                        aprint_pipeline::BookEffect::ReplaceHoles(holes) => {
                            self.apply_script_holes(&holes);
                        }
                        aprint_pipeline::BookEffect::ReplaceSelection(holes) => {
                            let ids: Vec<HoleId> = self.selection.iter().copied().collect();
                            self.apply_script_selection(&ids, &holes);
                        }
                    }
                    AgentReply::ok(json!({
                        "printed": run.printed,
                        "desk": self.desk_json(),
                    }))
                }
                Err(err) => AgentReply::err(err),
            }
        }
    }

    fn session_json(&self) -> Value {
        json!({
            "books": self.host.open_books().into_iter().map(|(index, title, active)| json!({
                "index": index,
                "title": title,
                "active": active,
                "dirty": self.host.document_dirty(index),
                "path": if active { self.host.active_path().map(|p| p.display().to_string()) } else { None },
            })).collect::<Vec<_>>(),
            "active": self.host.active_index(),
            "playing": self.playing,
            "playhead_us": self.shown_us(),
        })
    }

    fn desk_json(&self) -> Value {
        json!({
            "windows": self.open_window_ids(),
            "focus": self.focus_window,
            "tool": tool_name(self.tool),
            "selection": self.selection.iter().map(|id| id.0).collect::<Vec<_>>(),
            "playhead_us": self.shown_us(),
            "playing": self.playing,
            "status": self.status,
            "highlight": self.guide,
            "layers": {
                "pitch": self.color_by_pitch,
                "stop": self.color_by_stop,
                "reference": self.show_reference_edge,
            },
            "hole_count": self.host.active_book().map(|book| book.hole_count()).unwrap_or(0),
            "dialogs": self.open_dialogs(),
        })
    }

    fn library_json(&self) -> Value {
        json!({
            "repository": self.library.as_ref().map(|library| library.root().display().to_string()),
            "default_repository": default_repository().display().to_string(),
            "instruments": self.instruments.iter().map(|item| {
                let profile = item.instrument.scale.profile();
                json!({
                    "name": item.instrument.name,
                    "path": item.bundle_path.as_ref().map(|path| path.display().to_string()),
                    "scale": item.instrument.scale.name(),
                    "tracks": profile.track_count,
                    "notes": profile.note_count,
                    "lowest_note": profile.lowest_note,
                    "highest_note": profile.highest_note,
                    "groups": profile.group_names,
                })
            }).collect::<Vec<_>>(),
            "scales": self.scales.iter().map(|scale| scale.name().to_string()).collect::<Vec<_>>(),
            "selected": self.selected_instrument,
            "recent_books": recent_book_entries(),
            "books": found_book_entries(),
        })
    }

    fn query_instrument(&mut self, args: &Value) -> AgentReply {
        if let Some(editor) = self.instrument_window.as_ref() {
            if args.get("name").and_then(Value::as_str).is_none()
                || args.get("name").and_then(Value::as_str) == Some(editor.name())
            {
                return AgentReply::ok(instrument_document_json(editor));
            }
        }
        self.ensure_instrument_library();
        let requested = args
            .get("name")
            .and_then(Value::as_str)
            .or(self.selected_instrument.as_deref());
        let Some(requested) = requested else {
            return AgentReply::err("no instrument is open or selected");
        };
        let name = match match_instrument_name(&self.instrument_names(), requested) {
            Ok(name) => name,
            Err(err) => return AgentReply::err(err),
        };
        let Some(item) = self
            .instruments
            .iter()
            .find(|item| item.instrument.name == name)
        else {
            return AgentReply::err(format!("unknown instrument {name}"));
        };
        match self.read_samples(item) {
            Ok(samples) => AgentReply::ok(installed_instrument_json(item, &samples)),
            Err(err) => AgentReply::err(err.to_string()),
        }
    }

    fn query_capabilities(&mut self, args: &Value) -> AgentReply {
        if self.instrument_window.is_some() && args.get("name").and_then(Value::as_str).is_none() {
            return self.query_instrument(args);
        }
        if let Some(book) = self.host.active_book() {
            if args.get("name").is_none() && self.instrument_window.is_none() {
                let samples = self.selected_instrument_samples();
                return AgentReply::ok(capabilities_json(
                    book.scale(),
                    &samples,
                    self.selected_instrument.as_deref(),
                ));
            }
        }
        self.query_instrument(args)
    }

    fn selected_instrument_samples(&self) -> Vec<aprint_repository::InstrumentSample> {
        let Some(name) = self.selected_instrument.as_deref() else {
            return Vec::new();
        };
        let Some(item) = self
            .instruments
            .iter()
            .find(|item| item.instrument.name == name)
        else {
            return Vec::new();
        };
        self.read_samples(item).unwrap_or_default()
    }

    fn ensure_instrument_editor(&mut self) -> Result<(), String> {
        if self.instrument_window.is_none() {
            self.open_instrument_editor();
        }
        if self.instrument_window.is_some() {
            Ok(())
        } else {
            Err(self.status.clone())
        }
    }

    fn cmd_instrument_open(&mut self, args: &Value) -> AgentReply {
        if let Some(path) = args.get("path").and_then(Value::as_str) {
            match crate::instrument_editor::InstrumentEditor::open(std::path::Path::new(path)) {
                Ok(editor) => {
                    self.instrument_window = Some(editor);
                    self.status = format!("Editing {path}");
                    return AgentReply::ok(self.query_instrument_body());
                }
                Err(err) => return AgentReply::err(err.to_string()),
            }
        }
        if let Some(name) = args.get("name").and_then(Value::as_str) {
            if let Err(err) = self.select_instrument_named(name) {
                return AgentReply::err(err);
            }
        }
        self.open_instrument_editor();
        if self.instrument_window.is_none() {
            return AgentReply::err(self.status.clone());
        }
        AgentReply::ok(self.query_instrument_body())
    }

    fn cmd_instrument_new(&mut self, args: &Value) -> AgentReply {
        let mut editor = crate::instrument_editor::InstrumentEditor::blank();
        if let Some(name) = args.get("name").and_then(Value::as_str) {
            editor.set_name(name);
        }
        if let Some(description) = args.get("description").and_then(Value::as_str) {
            editor.set_description(description);
        }
        self.instrument_window = Some(editor);
        self.status = crate::i18n::t().opened_new_instrument.into();
        AgentReply::ok(self.query_instrument_body())
    }

    fn cmd_instrument_select(&mut self, args: &Value) -> AgentReply {
        let Some(name) = args.get("name").and_then(Value::as_str) else {
            return AgentReply::err("instrument.select needs name");
        };
        if let Err(err) = self.select_instrument_named(name) {
            return AgentReply::err(err);
        }
        AgentReply::ok(self.library_json())
    }

    fn cmd_instrument_set(&mut self, args: &Value) -> AgentReply {
        if let Err(err) = self.ensure_instrument_editor() {
            return AgentReply::err(err);
        }
        let Some(editor) = self.instrument_window.as_mut() else {
            return AgentReply::err("instrument editor is closed");
        };
        if let Some(name) = args.get("name").and_then(Value::as_str) {
            editor.set_name(name);
        }
        if let Some(description) = args.get("description").and_then(Value::as_str) {
            editor.set_description(description);
        }
        AgentReply::ok(instrument_document_json(editor))
    }

    fn cmd_instrument_save(&mut self, args: &Value) -> AgentReply {
        if let Err(err) = self.ensure_instrument_editor() {
            return AgentReply::err(err);
        }
        let path = if let Some(path) = args.get("path").and_then(Value::as_str) {
            std::path::PathBuf::from(path)
        } else if let Some(path) = self
            .instrument_window
            .as_ref()
            .and_then(|editor| editor.path().map(std::path::Path::to_path_buf))
        {
            path
        } else if let Some(library) = self.library.as_ref() {
            let name = self
                .instrument_window
                .as_ref()
                .map(|editor| editor.name().to_string())
                .unwrap_or_else(|| "instrument".into());
            library_bundle_path(library, &name)
        } else {
            return AgentReply::err("instrument.save needs path, or an open instrument folder");
        };
        let Some(editor) = self.instrument_window.as_mut() else {
            return AgentReply::err("instrument editor is closed");
        };
        if let Err(err) = editor.save_to(&path) {
            return AgentReply::err(err);
        }
        let _ = editor.take_saved();
        self.reload_library();
        AgentReply::ok(json!({
            "saved": path.display().to_string(),
            "instrument": self.query_instrument_body(),
        }))
    }

    fn cmd_scale_set(&mut self, args: &Value) -> AgentReply {
        if let Err(err) = self.ensure_instrument_editor() {
            return AgentReply::err(err);
        }
        let Some(editor) = self.instrument_window.as_mut() else {
            return AgentReply::err("instrument editor is closed");
        };
        match apply_scale_paper(editor.document().scale.clone(), args) {
            Ok(scale) => {
                editor.set_scale(scale);
                AgentReply::ok(instrument_document_json(editor))
            }
            Err(err) => AgentReply::err(err),
        }
    }

    fn cmd_scale_add_notes(&mut self, args: &Value) -> AgentReply {
        if let Err(err) = self.ensure_instrument_editor() {
            return AgentReply::err(err);
        }
        let from = args.get("from_midi").and_then(Value::as_u64).unwrap_or(60) as u8;
        let count = args.get("count").and_then(Value::as_u64).unwrap_or(1) as usize;
        let group = args
            .get("group")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string);
        let replace = args
            .get("replace")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let Some(editor) = self.instrument_window.as_mut() else {
            return AgentReply::err("instrument editor is closed");
        };
        let mut tracks = if replace {
            Vec::new()
        } else {
            editor.document().scale.tracks().to_vec()
        };
        for offset in 0..count {
            let midi = from.saturating_add(offset as u8);
            if midi > 127 {
                break;
            }
            tracks.push(aprint_kernel::TrackDef::Note {
                midi,
                pipe_stop_group: group.clone(),
            });
        }
        match editor.document().scale.to_builder().tracks(tracks).build() {
            Ok(scale) => {
                editor.set_scale(scale);
                AgentReply::ok(instrument_document_json(editor))
            }
            Err(err) => AgentReply::err(err.to_string()),
        }
    }

    fn cmd_scale_add_group(&mut self, args: &Value) -> AgentReply {
        let Some(name) = args.get("name").and_then(Value::as_str) else {
            return AgentReply::err("scale.add_group needs name");
        };
        if let Err(err) = self.ensure_instrument_editor() {
            return AgentReply::err(err);
        }
        let Some(editor) = self.instrument_window.as_mut() else {
            return AgentReply::err("instrument editor is closed");
        };
        let mut groups = editor.document().scale.pipe_stops().to_vec();
        if groups.iter().any(|group| group.name == name) {
            return AgentReply::ok(instrument_document_json(editor));
        }
        let stops = args
            .get("stops")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        let stop_name = item.get("name").and_then(Value::as_str)?;
                        Some(aprint_kernel::PipeStop {
                            name: stop_name.to_string(),
                            register_controlled: item
                                .get("register_controlled")
                                .and_then(Value::as_bool)
                                .unwrap_or(false),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        groups.push(aprint_kernel::PipeStopGroup {
            name: name.to_string(),
            stops,
        });
        match editor
            .document()
            .scale
            .to_builder()
            .pipe_stops(groups)
            .build()
        {
            Ok(scale) => {
                editor.set_scale(scale);
                AgentReply::ok(instrument_document_json(editor))
            }
            Err(err) => AgentReply::err(err.to_string()),
        }
    }

    fn cmd_sample_add(&mut self, args: &Value) -> AgentReply {
        let Some(path) = args.get("path").and_then(Value::as_str) else {
            return AgentReply::err("sample.add needs path");
        };
        if let Err(err) = self.ensure_instrument_editor() {
            return AgentReply::err(err);
        }
        let drum = args.get("drum").and_then(Value::as_bool).unwrap_or(false);
        let midi = args
            .get("midi")
            .and_then(Value::as_u64)
            .map(|value| value as u8);
        let root = args
            .get("root")
            .and_then(Value::as_u64)
            .map(|value| value as u8);
        let key_lo = args
            .get("key_lo")
            .and_then(Value::as_u64)
            .map(|value| value as u8);
        let key_hi = args
            .get("key_hi")
            .and_then(Value::as_u64)
            .map(|value| value as u8);
        let group = args.get("group").and_then(Value::as_str);
        let Some(editor) = self.instrument_window.as_mut() else {
            return AgentReply::err("instrument editor is closed");
        };
        match editor.add_wav_from_path(
            std::path::Path::new(path),
            crate::instrument_editor::SampleAdd {
                drum,
                midi,
                group: group.map(str::to_string),
                root,
                key_lo,
                key_hi,
            },
        ) {
            Ok(_) => AgentReply::ok(instrument_document_json(editor)),
            Err(err) => AgentReply::err(err),
        }
    }

    fn cmd_sample_map(&mut self, args: &Value) -> AgentReply {
        let Some(index) = args.get("index").and_then(Value::as_u64) else {
            return AgentReply::err("sample.map needs index");
        };
        let lo = args.get("key_lo").and_then(Value::as_u64).unwrap_or(0) as u8;
        let hi = args
            .get("key_hi")
            .and_then(Value::as_u64)
            .unwrap_or(lo as u64) as u8;
        if let Err(err) = self.ensure_instrument_editor() {
            return AgentReply::err(err);
        }
        let Some(editor) = self.instrument_window.as_mut() else {
            return AgentReply::err("instrument editor is closed");
        };
        match editor.map_sample(index as usize, lo, hi) {
            Ok(()) => AgentReply::ok(instrument_document_json(editor)),
            Err(err) => AgentReply::err(err),
        }
    }

    fn query_instrument_body(&self) -> Value {
        self.instrument_window
            .as_ref()
            .map(instrument_document_json)
            .unwrap_or_else(|| json!({}))
    }

    fn select_instrument_named(&mut self, name: &str) -> Result<(), String> {
        self.ensure_instrument_library();
        let found = match_instrument_name(&self.instrument_names(), name)?;
        let Some(item) = self
            .instruments
            .iter()
            .find(|item| item.instrument.name == found)
            .cloned()
        else {
            return Err(format!("unknown instrument {name}"));
        };
        self.selected_instrument = Some(item.instrument.name.clone());
        self.working_scale = Some(item.instrument.scale.clone());
        self.host.set_instrument(Some(item.instrument));
        Ok(())
    }

    fn instrument_names(&self) -> Vec<String> {
        self.instruments
            .iter()
            .map(|item| item.instrument.name.clone())
            .collect()
    }

    fn ensure_instrument_library(&mut self) {
        if !self.instruments.is_empty() {
            return;
        }
        let path = default_repository();
        if folder_has_instruments(&path) {
            self.open_library(&path);
        }
    }

    fn open_window_ids(&self) -> Vec<String> {
        let mut windows = vec!["studio".to_string()];
        if self.new_book.is_some() {
            windows.push("new-book".into());
        }
        if self.instrument_window.is_some() {
            windows.push("instrument".into());
        }
        if self.preferences_open {
            windows.push("preferences".into());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.script_desk.is_open() {
                windows.push("scripts".into());
            }
            if self.assistant_desk.is_open() {
                windows.push("assistant".into());
            }
            if self.model_tools.is_open() {
                windows.push("model".into());
            }
            if self.recognition.is_some() {
                windows.push("recognition".into());
            }
            if self.capture.is_some() {
                windows.push("capture".into());
            }
            if self.movie_open {
                windows.push("export-movie".into());
            }
            if self.pdf_open {
                windows.push("export-pdf".into());
            }
        }
        windows
    }

    fn viewport_for(&self, window: &str) -> Option<egui::ViewportId> {
        match window {
            "scripts" if self.script_desk.is_open() => {
                Some(egui::ViewportId::from_hash_of("aprint-book-scripts"))
            }
            "assistant" if self.assistant_desk.is_floating() => {
                Some(egui::ViewportId::from_hash_of("aprint-assistant"))
            }
            "instrument" if self.instrument_window.is_some() => {
                Some(egui::ViewportId::from_hash_of("aprint-instrument-editor"))
            }
            "recognition" if self.recognition.is_some() => {
                Some(egui::ViewportId::from_hash_of("aprint-recognition"))
            }
            "capture" if self.capture.is_some() => {
                Some(egui::ViewportId::from_hash_of("aprint-book-image"))
            }
            "model" => self
                .model_tools
                .first_window_id()
                .map(|id| egui::ViewportId::from_hash_of(("aprint-model-editor", id))),
            _ => None,
        }
    }

    fn open_dialogs(&self) -> Vec<String> {
        let mut dialogs = Vec::new();
        if self.new_book.is_some() {
            dialogs.push("new-book".into());
        }
        if self.preferences_open {
            dialogs.push("preferences".into());
        }
        if self.transpose_open {
            dialogs.push("transpose".into());
        }
        dialogs
    }
}

fn tool_name(tool: Tool) -> &'static str {
    match tool {
        Tool::Pan => "pan",
        Tool::Create => "create",
        Tool::Punch => "punch",
        Tool::Select => "select",
        Tool::SelectTime => "select_time",
        Tool::SelectTracks => "select_tracks",
        Tool::Space => "space",
        Tool::ScaleTimes => "scale",
        Tool::ZoomBox => "zoom",
        Tool::PlayAtTime => "play_at_time",
    }
}

fn scale_json(book: &Book) -> Value {
    json!({
        "name": book.scale().name(),
        "tracks": scale_tracks(book),
        "groups": book.scale().profile().group_names,
    })
}

fn scale_tracks(book: &Book) -> Vec<Value> {
    book.scale()
        .tracks()
        .iter()
        .enumerate()
        .map(|(index, track)| match track {
            aprint_kernel::TrackDef::Note {
                midi,
                pipe_stop_group,
            } => json!({
                "index": index,
                "kind": "note",
                "midi": midi,
                "group": pipe_stop_group,
            }),
            aprint_kernel::TrackDef::Percussion { midi, .. } => json!({
                "index": index,
                "kind": "percussion",
                "midi": midi,
            }),
            aprint_kernel::TrackDef::RegisterStart { group, stop, .. } => json!({
                "index": index,
                "kind": "register_start",
                "group": group,
                "stop": stop,
            }),
            aprint_kernel::TrackDef::RegisterReset { group, .. } => json!({
                "index": index,
                "kind": "register_reset",
                "group": group,
            }),
            aprint_kernel::TrackDef::Silent => json!({
                "index": index,
                "kind": "silent",
            }),
        })
        .collect()
}

fn book_json(book: &Book, dirty: bool) -> Value {
    let profile = book.scale().profile();
    json!({
        "title": book.title(),
        "scale": book.scale().name(),
        "holes": book.hole_count(),
        "length_us": book.length_us().0,
        "dirty": dirty,
        "tracks": book.scale().tracks().len(),
        "track_map": scale_tracks(book),
        "author": book.meta().author,
        "arranger": book.meta().arranger,
        "genre": book.meta().genre,
        "instrument": book.meta().instrument_name,
        "description": book.meta().description,
        "speed_mm_s": book.scale().speed_mm_s(),
        "groups": profile.group_names,
        "min_hole_mm": profile.min_hole.map(|mm| mm.0),
        "min_gap_mm": profile.min_gap.map(|mm| mm.0),
        "registers": profile.register_commands.iter().map(|command| match command {
            aprint_kernel::RegisterCommand::Start { group, stop } => json!({
                "kind": "start",
                "group": group,
                "stop": stop,
            }),
            aprint_kernel::RegisterCommand::Reset { group } => json!({
                "kind": "reset",
                "group": group,
            }),
        }).collect::<Vec<_>>(),
        "percussion": profile.percussion.iter().map(|voice| json!({
            "midi": voice.midi,
            "tracks": voice.track_count,
        })).collect::<Vec<_>>(),
    })
}

fn help_topic(args: &Value) -> &str {
    args.get("topic")
        .and_then(Value::as_str)
        .or_else(|| args.get("name").and_then(Value::as_str))
        .unwrap_or("help")
}

fn catalog_query(args: &Value) -> Value {
    let needle = args
        .get("name")
        .or_else(|| args.get("topic"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty());
    let Some(needle) = needle else {
        return catalog_json();
    };
    let needle = needle.to_ascii_lowercase();
    Value::Array(
        catalog_json()
            .as_array()
            .into_iter()
            .flatten()
            .filter(|item| {
                let id = item.get("id").and_then(Value::as_str).unwrap_or("");
                let label = item.get("label").and_then(Value::as_str).unwrap_or("");
                id.to_ascii_lowercase().contains(&needle)
                    || label.to_ascii_lowercase().contains(&needle)
            })
            .cloned()
            .collect(),
    )
}

fn help_json(topic: &str) -> Value {
    let text = match topic {
        "book" | "book.open" => {
            "command id book.open with args.path set to a .book file. query target library lists recent_books and books. args.name can pick a book whose file name or instrument matches, for example 52 Limonaire."
        }
        "book.new" => {
            "command id book.new with args.instrument set to a library instrument name, for example 52 Limonaire Fournier. A short name such as 52 Limonaire matches when it is unique. Optional args.title. If library.instruments is empty, the studio opens data/repository relative to the current directory."
        }
        "library" | "library.open" => {
            "query target library lists instruments, recent_books, books, repository, and default_repository. If instruments is empty, the studio opens data/repository relative to the current directory. command library.open uses args.path, or that default folder when path is omitted."
        }
        "instrument.select" | "instrument.open" => {
            "command instrument.select with args.name set to a library instrument. A short unique name is enough. Then query instrument or capabilities."
        }
        "instruments" | "instrument.new" => {
            "Open an instrument folder, then query instrument or capabilities. Build a scale with scale.set, scale.add_notes, and scale.add_group. Add WAV files with sample.add, map their key range, then instrument.save. instrument.new starts a blank instrument; it does not load the repository."
        }
        "scripts" => "Open the scripts window and run a Lua file on the open book.",
        "checks" => "query target checks lists short holes, short gaps, and overlaps. There is no target book.problems.",
        "view.score" | "score" => {
            "command id view.score with args.show true shows the staff score under the book. There is no window named partition."
        }
        "capabilities" => {
            "query target capabilities returns uncovered_notes. An empty list means every scale note has a sample."
        }
        "edit.merge" => {
            "command id edit.merge joins overlapping holes. Undo restores the book."
        }
        "hole.add" => {
            "command id hole.add with args.track, args.start_us, and args.length_us. Undo restores the book."
        }
        "scale" | "holes" | "chords" | "fondamentale" => {
            "query target scale lists every track with index, kind, midi, and group. query target holes lists holes with track, midi, start_us, and length_us. There is no target tracks, notes, groups, or fundamental."
        }
        "guide.highlight" => {
            "command id guide.highlight with args.name set to a control, for example Create tool. Leave the book unchanged."
        }
        _ => "Read aprint://desk, then query, then command. Use view to show a window. book.new creates a book. book.open needs args.path or args.name. query library lists instruments and books. If instruments is empty, the default repository is data/repository relative to the current directory.",
    };
    json!({ "topic": topic, "text": text })
}

fn default_repository() -> std::path::PathBuf {
    std::env::current_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
        .join("data/repository")
}

fn folder_has_instruments(path: &std::path::Path) -> bool {
    aprint_repository::Library::read(path)
        .ok()
        .and_then(|library| library.instruments().ok())
        .is_some_and(|items| !items.is_empty())
}

fn resolve_instrument_folder(path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    if folder_has_instruments(path) {
        return Ok(path.to_path_buf());
    }
    let nested = path.join("data/repository");
    if folder_has_instruments(&nested) {
        return Ok(nested);
    }
    Err(format!(
        "no instrument bundle in {}. Default repository: {}",
        path.display(),
        default_repository().display()
    ))
}

fn match_instrument_name(names: &[String], query: &str) -> Result<String, String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("instrument name is empty".into());
    }
    if let Some(name) = names.iter().find(|name| name.as_str() == query) {
        return Ok(name.clone());
    }
    let lower = query.to_lowercase();
    let exact: Vec<_> = names
        .iter()
        .filter(|name| name.to_lowercase() == lower)
        .cloned()
        .collect();
    if exact.len() == 1 {
        return Ok(exact[0].clone());
    }
    let partial: Vec<_> = names
        .iter()
        .filter(|name| {
            let hay = name.to_lowercase();
            hay.contains(&lower) || lower.contains(&hay)
        })
        .cloned()
        .collect();
    match partial.as_slice() {
        [name] => Ok(name.clone()),
        [] => Err(format!(
            "unknown instrument {query}. Default repository: {}",
            default_repository().display()
        )),
        many => Err(format!(
            "several instruments match {query}: {}",
            many.join(", ")
        )),
    }
}

fn recent_book_entries() -> Vec<Value> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        crate::preferences::recent_books()
            .into_iter()
            .map(|path| book_entry(&path))
            .collect()
    }
    #[cfg(target_arch = "wasm32")]
    {
        Vec::new()
    }
}

fn found_book_entries() -> Vec<Value> {
    let mut paths = Vec::new();
    for root in book_search_roots() {
        collect_books(&root, &mut paths, 40);
    }
    paths.into_iter().map(|path| book_entry(&path)).collect()
}

fn book_search_roots() -> Vec<std::path::PathBuf> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut roots = Vec::new();
    for base in [cwd, manifest] {
        for rel in ["data", "evaluation_import_strategies/books"] {
            let path = base.join(rel);
            if path.is_dir() && !roots.iter().any(|seen| seen == &path) {
                roots.push(path);
            }
        }
    }
    roots
}

fn book_entry(path: &str) -> Value {
    let name = std::path::Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path);
    json!({
        "name": name,
        "path": path,
        "instrument": book_instrument(path),
    })
}

fn book_instrument(path: &str) -> String {
    let Ok(text) = std::fs::read_to_string(path) else {
        return String::new();
    };
    let Some(start) = text.find("<DesignedInstrumentName>") else {
        return String::new();
    };
    let rest = &text[start + "<DesignedInstrumentName>".len()..];
    rest.split('<').next().unwrap_or("").trim().to_string()
}

fn collect_books(root: &std::path::Path, out: &mut Vec<String>, limit: usize) {
    if out.len() >= limit {
        return;
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        if out.len() >= limit {
            return;
        }
        let path = entry.path();
        if path.is_dir() {
            collect_books(&path, out, limit);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("book"))
        {
            out.push(path.display().to_string());
        }
    }
}

fn resolve_book_path(args: &Value) -> Result<std::path::PathBuf, String> {
    if let Some(path) = args.get("path").and_then(Value::as_str) {
        let candidate = std::path::PathBuf::from(path);
        if candidate.is_file() {
            return Ok(candidate);
        }
        if candidate.is_dir() {
            let mut books = Vec::new();
            collect_books(&candidate, &mut books, 12);
            return Err(format!(
                "book.open needs a .book file, not a folder. Books: {}",
                books.join(", ")
            ));
        }
        if let Some(found) = find_book(path) {
            return Ok(found);
        }
        return Err(format!("book.open could not find {path}"));
    }
    let needle = args
        .get("name")
        .or_else(|| args.get("query"))
        .or_else(|| args.get("instrument"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if needle.is_empty() {
        return Err(
            "book.open needs args.path or args.name. query library lists recent_books and books."
                .into(),
        );
    }
    find_book(needle).ok_or_else(|| format!("book.open could not find a book named {needle}"))
}

fn find_book(needle: &str) -> Option<std::path::PathBuf> {
    let tokens: Vec<String> = needle
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|token| token.len() >= 2)
        .map(|token| token.to_ascii_lowercase())
        .collect();
    if tokens.is_empty() {
        return None;
    }
    let mut candidates = Vec::new();
    #[cfg(not(target_arch = "wasm32"))]
    candidates.extend(crate::preferences::recent_books());
    let mut found = Vec::new();
    for root in book_search_roots() {
        collect_books(&root, &mut found, 80);
    }
    candidates.extend(found);
    candidates.into_iter().find_map(|path| {
        let mut hay = path.to_ascii_lowercase();
        hay.push(' ');
        hay.push_str(&book_instrument(&path).to_ascii_lowercase());
        tokens
            .iter()
            .all(|token| hay.contains(token))
            .then(|| std::path::PathBuf::from(&path))
            .filter(|path| path.is_file())
    })
}

fn library_bundle_path(library: &aprint_repository::Library, name: &str) -> std::path::PathBuf {
    let mut stem = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, ' ' | '-' | '_') {
            stem.push(ch);
        } else {
            stem.push('_');
        }
    }
    let stem = stem.trim();
    let file = if stem.is_empty() {
        "instrument.instrumentbundle".into()
    } else {
        format!("{stem}.instrumentbundle")
    };
    library.root().join(file)
}

fn instrument_document_json(editor: &crate::instrument_editor::InstrumentEditor) -> Value {
    let document = editor.document();
    capabilities_json(
        &document.scale,
        &document.samples,
        Some(document.name.as_str()),
    )
    .as_object()
    .map(|map| {
        let mut value = Value::Object(map.clone());
        value["description"] = json!(document.description);
        value["path"] = json!(editor.path().map(|path| path.display().to_string()));
        value["dirty"] = json!(editor.is_dirty());
        value
    })
    .unwrap_or_else(|| json!({}))
}

fn installed_instrument_json(
    item: &aprint_repository::InstalledInstrument,
    samples: &[aprint_repository::InstrumentSample],
) -> Value {
    capabilities_json(
        &item.instrument.scale,
        samples,
        Some(item.instrument.name.as_str()),
    )
}

fn capabilities_json(
    scale: &aprint_kernel::Scale,
    samples: &[aprint_repository::InstrumentSample],
    name: Option<&str>,
) -> Value {
    let profile = scale.profile();
    let sample_rows: Vec<Value> = samples
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            json!({
                "index": index,
                "name": sample.name,
                "group": sample.group,
                "root": sample.root,
                "key_lo": sample.key_lo,
                "key_hi": sample.key_hi,
                "drum": sample.drum,
                "mapped": sample.mapped,
            })
        })
        .collect();
    let mut uncovered = Vec::new();
    for track in scale.tracks() {
        let aprint_kernel::TrackDef::Note {
            midi,
            pipe_stop_group,
        } = track
        else {
            continue;
        };
        if !note_has_sample(*midi, pipe_stop_group.as_deref(), samples) {
            uncovered.push(*midi);
        }
    }
    uncovered.sort_unstable();
    uncovered.dedup();
    json!({
        "name": name,
        "scale": scale.name(),
        "width_mm": scale.width().0,
        "speed_mm_s": scale.speed_mm_s(),
        "tracks": profile.track_count,
        "notes": profile.note_count,
        "lowest_note": profile.lowest_note,
        "highest_note": profile.highest_note,
        "groups": profile.groups.iter().map(|group| json!({
            "name": group.name,
            "notes": group.note_count,
            "lowest_note": group.lowest_note,
            "highest_note": group.highest_note,
            "stops": group.stops.iter().map(|stop| json!({
                "name": stop.name,
                "register_controlled": stop.register_controlled,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "percussion": profile.percussion.iter().map(|voice| json!({
            "midi": voice.midi,
            "tracks": voice.track_count,
        })).collect::<Vec<_>>(),
        "registers": profile.register_count,
        "min_hole_mm": profile.min_hole.map(|mm| mm.0),
        "min_gap_mm": profile.min_gap.map(|mm| mm.0),
        "samples": sample_rows,
        "uncovered_notes": uncovered,
        "playable": !samples.is_empty() && uncovered.is_empty(),
    })
}

fn note_has_sample(
    midi: u8,
    group: Option<&str>,
    samples: &[aprint_repository::InstrumentSample],
) -> bool {
    if samples.is_empty() {
        return false;
    }
    samples.iter().any(|sample| {
        if sample.drum || !sample.mapped {
            return false;
        }
        if midi < sample.key_lo || midi > sample.key_hi {
            return false;
        }
        match group {
            None | Some("") => sample.group == "DEFAULT" || sample.group.is_empty(),
            Some(group) => {
                sample.group == "DEFAULT"
                    || sample.group == group
                    || sample.group.starts_with(&format!("{group}-"))
            }
        }
    })
}

fn apply_scale_paper(
    scale: aprint_kernel::Scale,
    args: &Value,
) -> Result<aprint_kernel::Scale, String> {
    let mut builder = scale.to_builder();
    if let Some(name) = args.get("name").and_then(Value::as_str) {
        builder = builder.name(name);
    }
    if let Some(width) = args.get("width_mm").and_then(Value::as_f64) {
        builder = builder.width(aprint_kernel::Mm(width));
    }
    if let Some(speed) = args.get("speed_mm_s").and_then(Value::as_f64) {
        builder = builder.speed_mm_s(speed);
    }
    if let Some(axis) = args.get("first_track_axis_mm").and_then(Value::as_f64) {
        builder = builder.first_track_axis(aprint_kernel::Mm(axis));
    }
    if let Some(width) = args.get("track_width_mm").and_then(Value::as_f64) {
        builder = builder.track_width(aprint_kernel::Mm(width));
    }
    if let Some(gap) = args.get("intertrack_mm").and_then(Value::as_f64) {
        builder = builder.intertrack(aprint_kernel::Mm(gap));
    }
    let mut constraints = scale.constraints().to_vec();
    if let Some(min) = args.get("min_hole_mm").and_then(Value::as_f64) {
        constraints.retain(|item| !matches!(item, aprint_kernel::Constraint::MinimumHoleLength(_)));
        constraints.push(aprint_kernel::Constraint::MinimumHoleLength(
            aprint_kernel::Mm(min),
        ));
    }
    if let Some(min) = args.get("min_gap_mm").and_then(Value::as_f64) {
        constraints
            .retain(|item| !matches!(item, aprint_kernel::Constraint::MinimumInterHoleLength(_)));
        constraints.push(aprint_kernel::Constraint::MinimumInterHoleLength(
            aprint_kernel::Mm(min),
        ));
    }
    builder
        .constraints(constraints)
        .build()
        .map_err(|err| err.to_string())
}

fn encode_png(image: &ColorImage) -> Result<Vec<u8>, String> {
    let pixels = image.pixels();
    let mut rgba = Vec::with_capacity(pixels.len() * 4);
    for pixel in pixels {
        rgba.extend_from_slice(&pixel.to_array());
    }
    let mut bytes = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    image::ImageEncoder::write_image(
        encoder,
        &rgba,
        image.resolution()[0] as u32,
        image.resolution()[1] as u32,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|err| err.to_string())?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::{
        catalog_query, collect_books, find_book, help_json, match_instrument_name,
        resolve_book_path, resolve_instrument_folder,
    };
    use serde_json::json;

    #[test]
    fn search_roots_list_books() {
        let mut books = Vec::new();
        for root in super::book_search_roots() {
            collect_books(&root, &mut books, 40);
        }
        assert!(books.iter().all(|path| path.ends_with(".book")));
    }

    #[test]
    fn book_open_accepts_a_name() {
        let Ok(path) = resolve_book_path(&json!({ "name": "52 Limonaire" })) else {
            return;
        };
        let hay = format!(
            "{} {}",
            path.display(),
            super::book_instrument(&path.display().to_string())
        )
        .to_ascii_lowercase();
        assert!(hay.contains("52") && hay.contains("limonaire"), "{hay}");
        assert!(find_book("52 Limonaire").is_some());
    }

    #[test]
    fn help_book_new_names_the_command() {
        let help = help_json("book.new");
        let text = help["text"].as_str().unwrap();
        assert!(text.contains("book.new"), "{text}");
        assert!(text.contains("args.instrument"), "{text}");
    }

    #[test]
    fn help_scale_names_holes_and_midi() {
        let help = help_json("chords");
        let text = help["text"].as_str().unwrap();
        assert!(text.contains("query target scale"), "{text}");
        assert!(text.contains("midi"), "{text}");
    }

    #[test]
    fn catalog_query_filters_by_name() {
        let hits = catalog_query(&json!({ "name": "book.new" }));
        let ids: Vec<_> = hits
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| item["id"].as_str())
            .collect();
        assert_eq!(ids, vec!["book.new"]);
    }

    #[test]
    fn short_instrument_name_matches_when_unique() {
        let names = vec![
            "52 Limonaire Fournier".into(),
            "61 Frati Knoebels Concert".into(),
        ];
        assert_eq!(
            match_instrument_name(&names, "52 Limonaire").unwrap(),
            "52 Limonaire Fournier"
        );
    }

    #[test]
    fn default_repository_folder_has_instruments() {
        let root =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/repository");
        let path = resolve_instrument_folder(&root).expect("repository");
        assert!(path.ends_with("data/repository"), "{}", path.display());
    }
}
