//! Studio desk and command catalog for MCP.
//!
//! Child of `studio`, so it can read the window state the person sees.

use std::collections::HashSet;
use std::time::Duration;

use aprint_host::{catalog_json, command_known, AgentCall, AgentInbox, AgentReply};
use aprint_kernel::{Book, Hole, HoleId, TimeUs, TrackIndex};
use eframe::egui::{self, ColorImage};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

use super::agent_files::{checks_json, query_files, read_book_file, reads_files};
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
            self.answer(call, reply);
        }
        self.poll_jobs();
        if self.agent.is_some() {
            // Cross-thread request_repaint is not always enough to leave idle.
            // 50 ms keeps MCP and assistant tool calls moving without a 60 Hz loop.
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    /// Runs one call and answers it. A query on files is answered by a worker,
    /// and an export of the open book once its file is written.
    pub(super) fn answer(&mut self, call: AgentCall, reply: std::sync::mpsc::Sender<AgentReply>) {
        match call {
            AgentCall::Query { target, args } if reads_files(&target, &args) => {
                std::thread::spawn(move || {
                    let _ = reply.send(query_files(&target, &args));
                });
            }
            AgentCall::Command { id, args } if id.starts_with("export.") => {
                let given = |key: &str| args.get(key).is_some_and(|value| !value.is_null());
                let at_once =
                    given("files") || args.get("background").and_then(Value::as_bool) == Some(true);
                let answer = self.handle_agent(AgentCall::Command {
                    id,
                    args: args.clone(),
                });
                if at_once {
                    let _ = reply.send(answer);
                } else {
                    self.wait_for_job(answer, reply);
                }
            }
            call => {
                let _ = reply.send(self.handle_agent(call));
            }
        }
    }

    /// Answers calls without a window until the caller is gone.
    pub(super) fn serve_headless(&mut self) {
        use std::sync::mpsc::RecvTimeoutError;
        while let Some(slot) = self.agent.as_ref() {
            match slot.inbox.recv_timeout(Duration::from_millis(50)) {
                Ok((call, reply)) if needs_window(&call) => {
                    let _ = reply.send(AgentReply::err(
                        "there is no window here: start aprint-studio with --mcp for this",
                    ));
                }
                Ok((call, reply)) => self.answer(call, reply),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            self.poll_jobs();
        }
        self.stop_jobs();
    }

    fn handle_agent(&mut self, call: AgentCall) -> AgentReply {
        match call {
            AgentCall::Query { target, args } => self.handle_query(&target, &args),
            AgentCall::Command { id, args } if command_known(&id) => {
                self.reported_command(&id, &args)
            }
            AgentCall::Command { id, .. } => AgentReply::err(format!("unknown command {id}")),
            AgentCall::View { args } => self.handle_view(&args, false),
            AgentCall::Resource { uri } => self.handle_resource(&uri),
        }
    }

    fn handle_query(&mut self, target: &str, args: &Value) -> AgentReply {
        if reads_files(target, args) {
            return query_files(target, args);
        }
        match target {
            "jobs" => self.query_jobs(args),
            "session" => AgentReply::ok(self.session_json()),
            "desk" => AgentReply::ok(self.desk_json()),
            "catalog" => AgentReply::ok(catalog_query(args)),
            "library" => {
                self.ensure_instrument_library();
                AgentReply::ok(self.library_json())
            }
            "instrument" => self.query_instrument(args),
            "capabilities" => self.query_capabilities(args),
            "music" => self.query_music(args),
            "tuning" => self.query_tuning(args),
            "midi" => self.cmd_midi_scan(args),
            "midi_fit" => self.cmd_midi_fit(args),
            #[cfg(not(target_arch = "wasm32"))]
            "model" => self.query_model(),
            "help" => AgentReply::ok(help_json(help_topic(args))),
            "book" => match self.query_book(args) {
                Ok(value) => AgentReply::ok(value),
                Err(err) => AgentReply::err(err),
            },
            "scale" => match self.query_scale(args) {
                Ok(value) => AgentReply::ok(value),
                Err(err) => AgentReply::err(err),
            },
            "holes" => self.query_holes(args),
            "checks" => match self.book_for_query(args) {
                Ok((book, _)) => AgentReply::ok(checks_json(book)),
                Err(err) => AgentReply::err(err),
            },
            other => AgentReply::err(format!(
                "unknown query target {other}. Use session, desk, book, scale, holes, music, checks, library, instrument, capabilities, tuning, midi, midi_fit, model, jobs, catalog, or help."
            )),
        }
    }

    pub(super) fn query_holes(&self, args: &Value) -> AgentReply {
        let (book, _) = match self.book_for_query(args) {
            Ok(value) => value,
            Err(err) => return AgentReply::err(err),
        };
        // The selection belongs to the book on screen.
        let shown = self
            .host
            .active_book()
            .is_some_and(|active| std::ptr::eq(active, book));
        match holes_json(book, args, shown.then_some(&self.selection)) {
            Ok(body) => AgentReply::ok(body),
            Err(err) => AgentReply::err(err),
        }
    }

    /// One catalog command. `reported_command` calls it and adds the numbers.
    pub(super) fn run_command(&mut self, id: &str, args: &Value) -> AgentReply {
        match id {
            "book.open" => self.cmd_open(args),
            "book.new" => self.cmd_new(args),
            "book.save" => self.cmd_save(args, false, false),
            "book.save_as" => self.cmd_save(args, false, true),
            "book.save_2010" if args.get("files").is_some_and(|value| !value.is_null()) => {
                self.cmd_convert_2010(args)
            }
            "book.save_2010" => self.cmd_save(args, true, false),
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
                self.clear_selection();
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
            "hole.add_many" => self.cmd_add_holes(args),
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
            "play.preview" => self.cmd_play_preview(args),
            "chord.voice" => self.cmd_chord_voice(args),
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
            "window.lua_tools" => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let name = args.get("name").and_then(Value::as_str);
                    self.tool_desk.open_named(self.library.as_ref(), name);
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
            "script.run" | "model.build" | "model.script" | "model.run" => {
                self.run_script_command(id, args)
            }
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
            "midi.scan" => self.cmd_midi_scan(args),
            "midi.fit" => self.cmd_midi_fit(args),
            "midi.import" => self.cmd_midi_import(args),
            "export.wav" => self.cmd_export(args, "wav"),
            "export.ogg" => self.cmd_export(args, "ogg"),
            "export.midi" => self.cmd_export(args, "midi"),
            "export.pdf" => self.cmd_export(args, "pdf"),
            "export.movie" => self.cmd_export(args, "movie"),
            "job.cancel" => self.cmd_job_cancel(args),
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
                // An unreadable file is an error, even with another book open.
                let book = match read_book_file(&path) {
                    Ok(book) => book,
                    Err(err) => return AgentReply::err(err),
                };
                let name = path.display().to_string();
                self.adopt_opened_book(&name, book, Some(path));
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
        self.clear_selection();
        self.status = format!("Opened {title}.");
        AgentReply::ok(self.session_json())
    }

    fn cmd_save(&mut self, args: &Value, as_2010: bool, choose_path: bool) -> AgentReply {
        if self.host.active_book().is_none() {
            return AgentReply::err("no active book");
        }
        let given = args
            .get("path")
            .and_then(Value::as_str)
            .map(std::path::PathBuf::from);
        if choose_path && given.is_none() {
            return AgentReply::err("book.save_as needs path");
        }
        let path = given.or_else(|| self.host.active_path().map(std::path::Path::to_path_buf));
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
        match self.write_book_file(path, as_2010) {
            Ok(_) => AgentReply::ok(self.session_json()),
            Err(err) => AgentReply::err(err),
        }
    }

    fn cmd_close(&mut self, args: &Value) -> AgentReply {
        let index = match args.get("book").and_then(Value::as_u64) {
            Some(index) if (index as usize) < self.host.document_count() => index as usize,
            Some(index) => return AgentReply::err(format!("no book at index {index}")),
            None => match self.host.active_index() {
                Some(index) => index,
                None => return AgentReply::err("no active book"),
            },
        };
        if self.host.document_dirty(index)
            && args.get("confirm").and_then(Value::as_bool) != Some(true)
        {
            return AgentReply::ok(json!({ "needs_confirm": true, "index": index }));
        }
        self.close_book(index);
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

    fn cmd_add_holes(&mut self, args: &Value) -> AgentReply {
        let Some(rows) = args.get("holes").and_then(Value::as_array) else {
            return AgentReply::err("hole.add_many needs holes");
        };
        if rows.is_empty() {
            return AgentReply::err("hole.add_many needs at least one hole");
        }
        let Some(book) = self.host.active_book() else {
            return AgentReply::err("no active book");
        };
        let track_count = book.scale().tracks().len();
        let ids =
            crate::view::fresh_hole_ids(book.holes().into_iter().map(|(id, _)| id), rows.len());
        let mut holes = Vec::with_capacity(rows.len());
        for (index, row) in rows.iter().enumerate() {
            let track = row.get("track").and_then(Value::as_u64).unwrap_or(0) as usize;
            if track >= track_count {
                return AgentReply::err(format!("hole.add_many track {track} is not on the scale"));
            }
            let start = row.get("start_us").and_then(Value::as_i64).unwrap_or(0);
            let length = row
                .get("length_us")
                .and_then(Value::as_i64)
                .unwrap_or(200_000);
            if length <= 0 {
                return AgentReply::err("hole.add_many length_us must be positive");
            }
            holes.push((
                ids[index],
                Hole::new(TrackIndex(track as u16), TimeUs(start), TimeUs(length)),
            ));
        }
        let count = holes.len();
        if self.apply_edit(
            aprint_kernel::Edit::AddHoles { holes },
            &format!("Added {count} holes."),
        ) {
            AgentReply::ok(json!({
                "added": count,
                "desk": self.desk_json(),
            }))
        } else {
            AgentReply::err(self.status.clone())
        }
    }

    fn query_book(&self, args: &Value) -> Result<Value, String> {
        let (book, dirty) = self.book_for_query(args)?;
        Ok(book_json(book, dirty))
    }

    fn query_scale(&self, args: &Value) -> Result<Value, String> {
        let (book, _) = self.book_for_query(args)?;
        Ok(scale_json(book))
    }

    pub(super) fn book_for_query(&self, args: &Value) -> Result<(&Book, bool), String> {
        if let Some(index) = args.get("book").and_then(Value::as_u64) {
            let index = index as usize;
            let Some(book) = self.host.book(index) else {
                return Err(format!("no book at index {index}"));
            };
            return Ok((book, self.host.document_dirty(index)));
        }
        let Some(book) = self.host.active_book() else {
            return Err("no active book".into());
        };
        Ok((book, self.host.is_dirty()))
    }

    fn cmd_midi_scan(&mut self, args: &Value) -> AgentReply {
        match read_midi_arg(args) {
            Ok((path, data)) => match aprint_formats::scan_midi(&data) {
                Ok(scan) => AgentReply::ok(midi_scan_json(&path, &scan)),
                Err(err) => AgentReply::err(err.to_string()),
            },
            Err(err) => AgentReply::err(err),
        }
    }

    fn cmd_midi_fit(&mut self, args: &Value) -> AgentReply {
        match self.midi_fit_report(args) {
            Ok(value) => AgentReply::ok(value),
            Err(err) => AgentReply::err(err),
        }
    }

    fn cmd_midi_import(&mut self, args: &Value) -> AgentReply {
        let report = match self.midi_fit_report(args) {
            Ok(value) => value,
            Err(err) => return AgentReply::err(err),
        };
        if args.get("confirm").and_then(Value::as_bool) != Some(true) {
            let mut body = report;
            if let Some(object) = body.as_object_mut() {
                object.insert("needs_confirm".into(), json!(true));
                object.insert(
                    "confirm_with".into(),
                    json!("midi.import with the same path and instrument, args.confirm true, and the proposed semitones"),
                );
            }
            return AgentReply::ok(body);
        }
        let path = match read_midi_arg(args) {
            Ok((path, _)) => path,
            Err(err) => return AgentReply::err(err),
        };
        let data = match std::fs::read(&path) {
            Ok(data) => data,
            Err(err) => return AgentReply::err(err.to_string()),
        };
        let (instrument, scale) = match self.midi_scale(args) {
            Ok(value) => value,
            Err(err) => return AgentReply::err(err),
        };
        let options = midi_options(args, report.get("proposed"));
        match aprint_formats::import_midi_with(&data, &scale, options.clone()) {
            Ok(imported) => {
                let unmatched = imported.unmatched.len();
                let leftover = imported.unmatched;
                let mut book = imported.book;
                let title = crate::midi_import::book_title(&path.display().to_string());
                book.set_title(title.clone());
                if let Some(name) = instrument.clone() {
                    book.meta_mut().instrument_name = name;
                }
                let holes = book.hole_count();
                let prefix = format!("Imported {title}. {unmatched} notes unmatched.");
                if let Some(name) = instrument.clone() {
                    self.open_generated_book(book, name, prefix);
                } else {
                    self.halt_audio();
                    self.adopt_book_scale(&book);
                    self.open_document(book, None);
                    self.clear_selection();
                    self.playhead_us = 0;
                    self.audition_holes.clear();
                    self.announce_book_instrument(prefix);
                }
                self.remember_unmatched(leftover);
                AgentReply::ok(json!({
                    "imported": true,
                    "title": title,
                    "instrument": instrument,
                    "holes": holes,
                    "unmatched": unmatched,
                    "semitones": options.semitones,
                    "fold_octaves": options.fold_octaves,
                    "double_groups": options.double_groups,
                    "session": self.session_json(),
                }))
            }
            Err(err) => AgentReply::err(err.to_string()),
        }
    }

    fn midi_fit_report(&mut self, args: &Value) -> Result<Value, String> {
        let (path, data) = read_midi_arg(args)?;
        let scan = aprint_formats::scan_midi(&data).map_err(|err| err.to_string())?;
        let (instrument, scale) = self.midi_scale(args)?;
        let ranked = aprint_formats::rank_transpositions(&scan.notes, &scale, 24);
        let best = ranked.first().copied();
        let requested = args
            .get("semitones")
            .and_then(Value::as_i64)
            .map(|value| value as i32);
        let semitones = requested.unwrap_or_else(|| best.map(|fit| fit.semitones).unwrap_or(0));
        let fold = args
            .get("fold_octaves")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| {
                best.is_some_and(|fit| {
                    fit.semitones == semitones && fit.folded_matched > fit.matched
                })
            });
        let options = aprint_formats::MidiImportOptions {
            semitones,
            fold_octaves: fold,
            double_groups: string_list(args.get("double_groups")),
        };
        let fit = aprint_formats::fit_midi(&scan.notes, &scale, options.clone());
        let coverage = aprint_formats::scale_coverage(&scan.notes, &scale, semitones);
        let doubles = aprint_formats::double_targets(&scale);
        Ok(json!({
            "path": path.display().to_string(),
            "instrument": instrument,
            "scale": scale.name(),
            "scan": midi_scan_json(&path, &scan),
            "best": best.map(transpose_json),
            "ranked": ranked.iter().take(8).copied().map(transpose_json).collect::<Vec<_>>(),
            "proposed": {
                "semitones": semitones,
                "fold_octaves": fold,
                "double_groups": options.double_groups,
                "matched": fit.matched,
                "unmatched": fit.unmatched,
                "holes": fit.holes,
                "bass_on_bass": fit.bass_on_bass,
                "bass_notes": fit.bass_notes,
            },
            "unmatched_pitches": fit.pitches.iter().take(24).map(|pitch| json!({
                "midi": pitch.midi,
                "channel": pitch.channel,
                "count": pitch.count,
                "kind": format!("{:?}", pitch.kind),
            })).collect::<Vec<_>>(),
            "coverage": {
                "whole": coverage.whole,
                "demand": coverage.demand,
                "groups": coverage.groups.iter().map(|group| json!({
                    "name": group.name,
                    "bass": group.bass,
                    "class_tracks": group.class_tracks,
                })).collect::<Vec<_>>(),
            },
            "double_targets": doubles.iter().map(|target| json!({
                "group": target.group,
                "shared": target.shared,
            })).collect::<Vec<_>>(),
        }))
    }

    fn midi_scale(
        &mut self,
        args: &Value,
    ) -> Result<(Option<String>, aprint_kernel::Scale), String> {
        self.ensure_instrument_library();
        if let Some(name) = args.get("instrument").and_then(Value::as_str) {
            let found = match_instrument_name(&self.instrument_names(), name)?;
            let scale = self
                .instruments
                .iter()
                .find(|item| item.instrument.name == found)
                .map(|item| item.instrument.scale.clone())
                .ok_or_else(|| format!("unknown instrument {found}"))?;
            return Ok((Some(found), scale));
        }
        if let Some(name) = self.selected_instrument.clone() {
            if let Some(item) = self
                .instruments
                .iter()
                .find(|item| item.instrument.name == name)
            {
                return Ok((Some(name), item.instrument.scale.clone()));
            }
        }
        if let Some(book) = self.host.active_book() {
            let name = book.meta().instrument_name.clone();
            return Ok((
                if name.is_empty() { None } else { Some(name) },
                book.scale().clone(),
            ));
        }
        Err("midi.fit needs args.instrument, a selected instrument, or an open book".into())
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
        let tool = match name {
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
            other => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let listed = self
                        .library
                        .as_ref()
                        .and_then(|library| library.book_tools().ok())
                        .unwrap_or_default();
                    if listed.iter().any(|item| item == other) {
                        self.activate_lua_tool_from_library(other);
                        return AgentReply::ok(self.desk_json());
                    }
                }
                return AgentReply::err(format!("unknown tool {other}"));
            }
        };
        self.choose_builtin_tool(tool);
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
            "lua-tools" =>
            {
                #[cfg(not(target_arch = "wasm32"))]
                if !self.tool_desk.is_open() {
                    self.tool_desk.toggle();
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

    #[cfg(not(target_arch = "wasm32"))]
    fn run_script_command(&mut self, id: &str, args: &Value) -> AgentReply {
        match id {
            "model.build" => self.cmd_model_build(args),
            "model.script" => self.cmd_model_script(args),
            "model.run" => self.cmd_model_run(args),
            _ => self.cmd_script(args),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn run_script_command(&mut self, _id: &str, _args: &Value) -> AgentReply {
        AgentReply::err("scripts stay on the desktop studio")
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
            "preparing_audio": self.preparing_fraction().is_some(),
            "playhead_us": self.shown_us(),
        })
    }

    pub(super) fn desk_json(&self) -> Value {
        json!({
            "windows": self.open_window_ids(),
            "focus": self.focus_window,
            "tool": tool_name(self.tool),
            "lua_tool": self.lua_tool_name,
            "selection": self.selection.iter().map(|id| id.0).collect::<Vec<_>>(),
            "selected": self.selected_json(),
            "playhead_us": self.shown_us(),
            "playing": self.playing,
            "preparing_audio": self.preparing_fraction().is_some(),
            "previewing": self.preview_end_us.is_some(),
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
            "tools": self
                .library
                .as_ref()
                .and_then(|library| library.book_tools().ok())
                .unwrap_or_default(),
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

    pub(super) fn selected_instrument_samples(&self) -> Vec<aprint_repository::InstrumentSample> {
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

    pub(super) fn instrument_names(&self) -> Vec<String> {
        self.instruments
            .iter()
            .map(|item| item.instrument.name.clone())
            .collect()
    }

    pub(super) fn ensure_instrument_library(&mut self) {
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
            if self.tool_desk.is_open() {
                windows.push("lua-tools".into());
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
            "lua-tools" if self.tool_desk.is_open() => {
                Some(egui::ViewportId::from_hash_of("aprint-lua-tools"))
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
                .latest_window_id()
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
        Tool::Lua => "lua",
    }
}

pub(super) fn scale_json(book: &Book) -> Value {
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

/// Holes of a book, filtered by time, group, and selection.
pub(super) fn holes_json(
    book: &Book,
    args: &Value,
    selection: Option<&HashSet<HoleId>>,
) -> Result<Value, String> {
    let start = args.get("start_us").and_then(Value::as_i64);
    let end = args.get("end_us").and_then(Value::as_i64);
    let group = args.get("group").and_then(Value::as_str);
    let only_selected = args.get("selected").and_then(Value::as_bool) == Some(true);
    if only_selected && selection.is_none() {
        return Err("selected works on the book on screen only".into());
    }
    let selected = |id: &HoleId| selection.is_some_and(|ids| ids.contains(id));
    let holes: Vec<Value> = book
        .holes()
        .into_iter()
        .filter(|(id, _)| !only_selected || selected(id))
        .filter(|(_, hole)| {
            start.is_none_or(|start| hole.start.0 + hole.length.0 > start)
                && end.is_none_or(|end| hole.start.0 < end)
        })
        .filter(|(_, hole)| {
            group.is_none_or(|group| {
                matches!(
                    book.scale().tracks().get(hole.track.0 as usize),
                    Some(aprint_kernel::TrackDef::Note { pipe_stop_group: Some(name), .. })
                        if name.eq_ignore_ascii_case(group)
                )
            })
        })
        .map(|(id, hole)| {
            let mut row = json!({
                "id": id.0,
                "track": hole.track.0,
                "start_us": hole.start.0,
                "length_us": hole.length.0,
                "selected": selected(&id),
            });
            match book.scale().tracks().get(hole.track.0 as usize) {
                Some(aprint_kernel::TrackDef::Note {
                    midi,
                    pipe_stop_group,
                }) => {
                    row["midi"] = json!(midi);
                    row["group"] = json!(pipe_stop_group);
                }
                Some(aprint_kernel::TrackDef::Percussion { midi, .. }) => {
                    row["midi"] = json!(midi);
                }
                _ => {}
            }
            row
        })
        .collect();
    Ok(json!({ "holes": holes }))
}

pub(super) fn book_json(book: &Book, dirty: bool) -> Value {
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

/// Commands that only make sense in front of a person.
fn needs_window(call: &AgentCall) -> bool {
    match call {
        AgentCall::View { .. } => true,
        AgentCall::Command { id, .. } => ["window.", "guide.", "view.", "play."]
            .iter()
            .any(|group| id.starts_with(group)),
        _ => false,
    }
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
        "scripts" => "command window.scripts opens the scripts window. command script.run runs a Lua script on the open book. query target help with topic lua gives the script rules, the functions, and tested scripts.",
        "lua-tools" | "window.lua_tools" | "lua tools" => {
            "command window.lua_tools opens the Lua tools window. args.name loads a saved tool into the editor. query library lists tools. command view.tool with args.tool set to a saved tool name, such as Punch, loads that canvas tool. A Lua tool is tools/*.lua. A book script stays scripts/*.lua and still uses script.run."
        }
        #[cfg(not(target_arch = "wasm32"))]
        "script.run" | "script" | "lua" | "model" | "model.build" | "model.script" | "model.run" => {
            aprint_assistant::scripting_notes()
        }
        "checks" => "query target checks lists short holes, short gaps, and overlaps, with track, midi, and start_us. touch_only true means two holes meet end to end; false means they cover each other. There is no target book.problems.",
        "view.score" | "score" => {
            "command id view.score with args.show true shows the staff score under the book. There is no window named partition."
        }
        "capabilities" => {
            "query target capabilities returns uncovered_notes. An empty list means every scale note has a sample."
        }
        "edit.merge" => {
            "command id edit.merge joins overlapping holes. It also joins notes that touch, so a repeated note is no longer struck again. Undo restores the book."
        }
        "edit" | "edit.delete" | "edit.ligature" | "edit.pick" | "edit.octave_up" | "edit.octave_down" | "edit.select" | "edit.copy" => {
            "These commands work on the selection. args.hole_ids sets it in the same call. edit.delete removes the holes. edit.ligature joins notes of one track that follow each other closely into one hole. edit.pick cuts each hole to one short length and keeps its start. edit.octave_up and edit.octave_down add the same notes one octave away. The reply gives changed, before, and after. To remove, shorten, lengthen, or move many notes by a rule, use script.run; query help with topic lua."
        }
        "edit.transpose" => {
            "command id edit.transpose with args.semitones moves every hole of the book. A note without a track at the new pitch stays."
        }
        "hole.add" => {
            "command id hole.add with args.track, args.start_us, and args.length_us. Undo restores the book."
        }
        "selection" | "selected" => {
            "query target desk has selected: the number of holes, their start_us and end_us, tracks, groups, and bars. dragged is what the person dragged: start_us and end_us for a passage, tracks for tracks, all of them for a rectangle. A dragged passage with 0 holes is an empty place. selected null means nothing is selected. query target holes with selected true lists only these holes. script.run gives them to the script as selection. edit.transpose moves the whole book, never the selection alone."
        }
        "scale" | "holes" | "chords" | "fondamentale" => {
            "query target scale lists every track with index, kind, midi, and group. query target music gives the key and the chord of each bar. query target holes lists holes with track, midi, start_us, and length_us. There is no target tracks, notes, groups, or fundamental."
        }
        "music" | "key" | "tempo" | "bars" => {
            "query target music gives the tempo, the time signature, an estimated key with its second candidate, and the chord of each bar. A chord with a field or is close to that other reading. Add start_us and end_us to also get the notes by group in time order, the upper line, the percussion, and the registers. next_start_us says where to continue. source assumed on tempo or meter means the book does not store it."
        }
        "chord.voice" | "voicing" => {
            "command chord.voice with args.chords, for example [\"Dm7\", \"G7\", \"C\"] or [{symbol, start_us, length_us, melody_midi}]. Optional: group, bass_group, bass false, voices from 1 to 6 (3 by default), start_us. A chord without a time follows the one before and fills its bar. Returns playable tracks, the tones left out, and holes ready for play.preview or hole.add_many. already_sounding lists holes of the book on the same tracks, which are left alone. Writes nothing."
        }
        "play.preview" | "preview" => {
            "command play.preview plays an idea without writing it. args.chords as in chord.voice, or args.holes as [{track, start_us, length_us}]. with_book true adds the holes of the book over the same span. stops as [{group, stop}] chooses the pipe stops; without it the stops open in the book are used, and a silent group gets its first stop. 30 seconds at most. play.stop stops it. You cannot hear the result: ask the person."
        }
        "tuning" | "temperament" => {
            "query target tuning with an optional name measures the recordings of an instrument, in cents from equal temperament at A 440 Hz. rough_unisons are two ranks that beat on one note. rough_fifths are fifths far from pure. It measures the recordings, not the organ."
        }
        "guide.highlight" => {
            "command id guide.highlight with args.name set to a control, for example Create tool. Leave the book unchanged."
        }
        "midi" | "midi.scan" => {
            "command midi.scan with args.path or args.name. Returns notes, duration, range, channels, and key signature. Does not write a book."
        }
        "midi.fit" | "midi_fit" => {
            "command midi.fit with args.path and args.instrument. Ranks transpositions. proposed.semitones is the best shift. Propose that shift to the person. Do not import yet."
        }
        "midi.import" => {
            "command midi.import first without confirm: it returns needs_confirm and the proposed transposition. After the person says yes, call midi.import again with confirm true and the accepted semitones."
        }
        "export" | "export.wav" | "export.ogg" | "export.midi" | "export.pdf" | "export.movie" => {
            "command export.wav, export.ogg, export.midi, export.pdf, or export.movie. args.path is optional; the default sits beside the open book. An existing file returns needs_confirm unless confirm is true. The reply names the sound played. Help topics files and jobs tell how to export several books."
        }
        "files" | "batch" => {
            "query book, scale, holes, music, and checks take path, one .book file, and leave the tabs alone. query checks also takes files, a list of .book files or folders: one row for each book with its holes, length, and findings by kind, or its error. command export.wav, export.ogg, export.midi, export.pdf, and export.movie take args.files with an optional args.folder for the results; without folder each result sits beside its book. command book.save_2010 takes args.files and needs args.folder. A list answers at once with a job number: follow it with query jobs."
        }
        "jobs" | "job.cancel" => {
            "query jobs lists the exports: running, written, failed, and percent_of_current. With job, a number, it also gives one row for each file: path, title, holes, sound, or error. sound.source is recordings or plain tones, with why. command job.cancel with args.job stops a job; the files already written stay. An export of the open book answers when the file is written, or after 45 seconds with running true and the job number. args.background true answers at once."
        }
        "hole.add_many" => {
            "command hole.add_many with args.holes as [{track, start_us, length_us}]. One undo step. Use it after the person accepts an arrangement."
        }
        "harmony" | "arrangement" => {
            "Read query music, then the bars you need with start_us and end_us. chord.voice puts chords on existing tracks. play.preview lets the person hear an option. Ask which one to keep. After they choose, hole.add_many once with the holes of that option."
        }
        id if command_known(id) => {
            return json!({
                "topic": id,
                "text": "A catalog command with no other notes. Call it with command and this id.",
                "command": catalog_query(&json!({ "name": id })),
            });
        }
        _ => "Read aprint://desk, then query, then command. Use view to show a window. book.new creates a book. book.open needs args.path or args.name. query library lists instruments and books. If instruments is empty, the default repository is data/repository relative to the current directory.",
    };
    json!({ "topic": topic, "text": text })
}

fn midi_scan_json(path: &std::path::Path, scan: &aprint_formats::MidiScan) -> Value {
    json!({
        "path": path.display().to_string(),
        "notes": scan.notes.len(),
        "duration_us": scan.duration.0,
        "lowest": scan.lowest,
        "highest": scan.highest,
        "channels": scan.channels,
        "percussion_notes": scan.percussion_notes,
        "key_signature": scan.key_signature.map(|(alter, minor)| json!({
            "alter": alter,
            "minor": minor,
        })),
    })
}

fn transpose_json(fit: aprint_formats::TransposeFit) -> Value {
    json!({
        "semitones": fit.semitones,
        "matched": fit.matched,
        "unmatched": fit.unmatched,
        "folded_matched": fit.folded_matched,
        "bass_on_bass": fit.bass_on_bass,
        "bass_notes": fit.bass_notes,
    })
}

fn midi_options(args: &Value, proposed: Option<&Value>) -> aprint_formats::MidiImportOptions {
    let semitones = args
        .get("semitones")
        .and_then(Value::as_i64)
        .or_else(|| {
            proposed
                .and_then(|value| value.get("semitones"))
                .and_then(Value::as_i64)
        })
        .unwrap_or(0) as i32;
    let fold = args
        .get("fold_octaves")
        .and_then(Value::as_bool)
        .or_else(|| {
            proposed
                .and_then(|value| value.get("fold_octaves"))
                .and_then(Value::as_bool)
        })
        .unwrap_or(false);
    aprint_formats::MidiImportOptions {
        semitones,
        fold_octaves: fold,
        double_groups: string_list(args.get("double_groups")),
    }
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

fn read_midi_arg(args: &Value) -> Result<(std::path::PathBuf, Vec<u8>), String> {
    let path = resolve_midi_path(args)?;
    let data = std::fs::read(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    Ok((path, data))
}

fn resolve_midi_path(args: &Value) -> Result<std::path::PathBuf, String> {
    if let Some(path) = args.get("path").and_then(Value::as_str) {
        let candidate = std::path::PathBuf::from(path);
        if candidate.is_file() {
            return Ok(candidate);
        }
        if let Some(found) = find_midi(path) {
            return Ok(found);
        }
        return Err(format!("midi.scan could not find {path}"));
    }
    let needle = args
        .get("name")
        .or_else(|| args.get("query"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if needle.is_empty() {
        return Err("midi.scan needs args.path or args.name".into());
    }
    find_midi(needle).ok_or_else(|| format!("midi.scan could not find a MIDI file named {needle}"))
}

fn find_midi(needle: &str) -> Option<std::path::PathBuf> {
    let tokens: Vec<String> = needle
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|token| token.len() >= 2)
        .map(|token| token.to_ascii_lowercase())
        .collect();
    if tokens.is_empty() {
        return None;
    }
    let mut found = Vec::new();
    for root in book_search_roots() {
        collect_midis(&root, &mut found, 80);
    }
    found.into_iter().find(|path| {
        let hay = path.display().to_string().to_ascii_lowercase();
        tokens.iter().all(|token| hay.contains(token))
    })
}

fn collect_midis(root: &std::path::Path, out: &mut Vec<std::path::PathBuf>, limit: usize) {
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
            collect_midis(&path, out, limit);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mid") || ext.eq_ignore_ascii_case("kar"))
        {
            out.push(path);
        }
    }
}

/// The file extension of an export.
pub(super) fn export_extension(kind: &str) -> Result<&'static str, String> {
    Ok(match kind {
        "wav" => "wav",
        "ogg" => "ogg",
        "midi" => "mid",
        "pdf" => "pdf",
        "movie" => "mp4",
        other => return Err(format!("unknown export {other}")),
    })
}

pub(super) fn export_path(
    args: &Value,
    active: Option<&std::path::Path>,
    book: &Book,
    kind: &str,
) -> Result<std::path::PathBuf, String> {
    let extension = export_extension(kind)?;
    if let Some(path) = args.get("path").and_then(Value::as_str) {
        let mut path = std::path::PathBuf::from(path);
        if path.extension().is_none() {
            path.set_extension(extension);
        }
        return Ok(path);
    }
    let stem = active
        .and_then(|path| path.file_stem())
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| {
            let title = book.title().trim();
            if title.is_empty() {
                "untitled"
            } else {
                title
            }
        });
    let folder = active
        .and_then(|path| path.parent())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| {
            std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
        });
    Ok(folder.join(format!("{stem}.{extension}")))
}

pub(super) fn pdf_options(args: &Value) -> aprint_print::PrintOptions {
    let paper = match args.get("paper").and_then(Value::as_str).unwrap_or("a4") {
        "a3" | "A3" => aprint_print::Paper::A3,
        "letter" | "Letter" => aprint_print::Paper::Letter,
        _ => aprint_print::Paper::A4,
    };
    let orientation = if args.get("landscape").and_then(Value::as_bool) == Some(true) {
        aprint_print::Orientation::Landscape
    } else {
        aprint_print::Orientation::Portrait
    };
    aprint_print::PrintOptions {
        paper,
        orientation,
        copy: aprint_print::PrintCopy::default(),
    }
}

pub(super) fn movie_options(args: &Value) -> aprint_video::MovieOptions {
    let mut options = aprint_video::MovieOptions::default();
    if let Some(width) = args.get("width").and_then(Value::as_u64) {
        options.width = width as u32;
    }
    if let Some(height) = args.get("height").and_then(Value::as_u64) {
        options.height = height as u32;
    }
    options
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

pub(super) fn match_instrument_name(names: &[String], query: &str) -> Result<String, String> {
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
    fn help_lua_gives_the_script_rules() {
        for topic in ["lua", "script.run", "model.build"] {
            let help = help_json(topic);
            let text = help["text"].as_str().unwrap();
            assert!(text.contains("replace_holes"), "{topic}");
            assert!(text.contains("function ports()"), "{topic}");
        }
    }

    #[test]
    fn help_midi_fit_proposes_the_best_shift() {
        let help = help_json("midi.fit");
        let text = help["text"].as_str().unwrap();
        assert!(text.contains("proposed.semitones"), "{text}");
        assert!(text.contains("Do not import yet"), "{text}");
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
