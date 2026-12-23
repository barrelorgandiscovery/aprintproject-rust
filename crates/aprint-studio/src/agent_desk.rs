//! Studio desk and command catalog for MCP.
//!
//! Child of `studio`, so it can read the window state the person sees.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use aprint_host::{catalog_json, command_known, AgentCall, AgentInbox, AgentReply};
use aprint_kernel::{check, Book, Hole, HoleId, TimeUs, TrackIndex};
use eframe::egui::{self, ColorImage};
use serde_json::{json, Value};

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
            "catalog" => AgentReply::ok(catalog_json()),
            "library" => AgentReply::ok(self.library_json()),
            "help" => AgentReply::ok(help_json(
                args.get("topic").and_then(Value::as_str).unwrap_or("help"),
            )),
            "book" => match self.host.active_book() {
                Some(book) => AgentReply::ok(book_json(book, self.host.is_dirty())),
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
            other => AgentReply::err(format!("unknown query target {other}")),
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
                json!({
                    "id": id.0,
                    "track": hole.track.0,
                    "start_us": hole.start.0,
                    "length_us": hole.length.0,
                    "selected": self.selection.contains(&id),
                })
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
            "instrument.open" => {
                self.open_instrument_editor();
                AgentReply::ok(self.desk_json())
            }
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
                self.preferences_open = true;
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
        let Some(path) = args.get("path").and_then(Value::as_str) else {
            return AgentReply::err("book.open needs path");
        };
        self.open_book_path(path.into());
        if self.host.active_book().is_none() {
            return AgentReply::err(self.status.clone());
        }
        AgentReply::ok(self.session_json())
    }

    fn cmd_new(&mut self, args: &Value) -> AgentReply {
        let title = args
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("Untitled");
        let instrument = args.get("instrument").and_then(Value::as_str);
        let scale = if let Some(name) = instrument {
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
            return AgentReply::err("book.new needs an instrument or an open folder");
        };
        if let Some(name) = instrument {
            self.selected_instrument = Some(name.to_string());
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
        let Some(path) = args.get("path").and_then(Value::as_str) else {
            return AgentReply::err("library.open needs path");
        };
        self.open_library(std::path::Path::new(path));
        if self.library.is_none() {
            return AgentReply::err(self.status.clone());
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
            "preferences" => self.preferences_open = true,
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
            "instruments": self.instruments.iter().map(|item| item.instrument.name.clone()).collect::<Vec<_>>(),
            "scales": self.scales.iter().map(|scale| scale.name().to_string()).collect::<Vec<_>>(),
        })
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

fn book_json(book: &Book, dirty: bool) -> Value {
    let profile = book.scale().profile();
    json!({
        "title": book.title(),
        "scale": book.scale().name(),
        "holes": book.hole_count(),
        "length_us": book.length_us().0,
        "dirty": dirty,
        "tracks": book.scale().tracks().len(),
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

fn help_json(topic: &str) -> Value {
    let text = match topic {
        "book" => "Open a book, edit holes, check constraints, then save.",
        "instruments" => "Open an instrument folder, then pick a bundle for hearing.",
        "scripts" => "Open the scripts window and run a Lua file on the open book.",
        "checks" => "query target checks lists short holes, short gaps, and overlaps.",
        _ => "Read aprint://desk, then query, then command. Use view to show a window.",
    };
    json!({ "topic": topic, "text": text })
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
