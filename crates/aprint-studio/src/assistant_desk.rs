//! Assistant chat: docked at the bottom of the studio, or in its own window.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use aprint_app::LocalMcp;
use aprint_assistant::{
    run_turn, transcribe, ClientConfig, Done, Fact, Provider, StudioTools, TurnEvent, TurnRequest,
};
use eframe::egui;
use serde_json::Value;

use crate::editor_ui;
use crate::theme;

enum WorkerMsg {
    Event(TurnEvent),
    Done(Result<String, String>),
}

struct McpTools(LocalMcp);

impl StudioTools for McpTools {
    fn call_tool(&self, name: &str, arguments: &Value) -> String {
        match self.0.call_tool(name, arguments) {
            Ok(text) => text,
            Err(err) => serde_json::json!({ "error": err }).to_string(),
        }
    }
}

/// One message of the chat.
struct Message {
    user: bool,
    text: String,
    /// What the commands of a reply did, whatever its text says.
    facts: Vec<Fact>,
}

/// Chat state for the optional assistant.
pub struct AssistantDesk {
    open: bool,
    floating: bool,
    open_preferences: bool,
    draft: String,
    lines: Vec<Message>,
    /// Effects of the turn that is running.
    facts: Vec<Fact>,
    busy: bool,
    status: String,
    partial: String,
    busy_since: Option<Instant>,
    error: Option<String>,
    rx: Option<Receiver<WorkerMsg>>,
    cancel: Arc<AtomicBool>,
    recorder: Option<crate::voice::Recorder>,
    speech_rx: Option<Receiver<Result<String, String>>>,
    transcribing: bool,
    /// The selection of the book in one line.
    selection: Option<String>,
}

impl AssistantDesk {
    pub fn new() -> Self {
        let enabled =
            crate::preferences::ai_enabled() && crate::preferences::ai_provider() != "off";
        Self {
            open: enabled && crate::preferences::assistant_shown(),
            floating: false,
            open_preferences: false,
            draft: String::new(),
            lines: Vec::new(),
            facts: Vec::new(),
            busy: false,
            status: String::new(),
            partial: String::new(),
            busy_since: None,
            error: None,
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
            recorder: None,
            speech_rx: None,
            transcribing: false,
            selection: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn docked_visible(&self) -> bool {
        self.open && !self.floating
    }

    pub fn is_floating(&self) -> bool {
        self.open && self.floating
    }

    pub fn open(&mut self) {
        self.open = true;
        persist_shown(true);
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open();
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.floating = false;
        self.recorder = None;
        persist_shown(false);
    }

    pub fn take_open_preferences(&mut self) -> bool {
        let open = self.open_preferences;
        self.open_preferences = false;
        open
    }

    pub fn poll(&mut self) {
        self.poll_turn();
        self.poll_speech();
        if self
            .recorder
            .as_ref()
            .is_some_and(crate::voice::Recorder::reached_limit)
        {
            self.finish_dictation();
        }
    }

    fn poll_turn(&mut self) {
        let Some(rx) = self.rx.as_ref() else {
            return;
        };
        loop {
            match rx.try_recv() {
                Ok(WorkerMsg::Event(TurnEvent::Status(status))) => {
                    if status != "writing" {
                        self.partial.clear();
                    }
                    self.status = status;
                }
                Ok(WorkerMsg::Event(TurnEvent::Partial(text))) => {
                    self.status = "writing".into();
                    self.partial = text;
                }
                Ok(WorkerMsg::Event(TurnEvent::Tool { name, detail })) => {
                    self.status = tool_status(&name, &detail);
                }
                Ok(WorkerMsg::Event(TurnEvent::Fact(fact))) => self.facts.push(fact),
                Ok(WorkerMsg::Done(Ok(text))) => {
                    self.push_reply(text);
                    self.finish_turn();
                    break;
                }
                Ok(WorkerMsg::Done(Err(err))) => {
                    // A turn that failed late may have changed the book first.
                    if !self.facts.is_empty() {
                        self.push_reply(String::new());
                    }
                    if err != "stopped" {
                        self.error = Some(localize_assistant_error(&err));
                    }
                    self.finish_turn();
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.finish_turn();
                    break;
                }
            }
        }
    }

    fn push_reply(&mut self, text: String) {
        let facts = std::mem::take(&mut self.facts);
        self.lines.push(Message {
            user: false,
            text,
            facts,
        });
    }

    fn poll_speech(&mut self) {
        let Some(rx) = self.speech_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(text)) => {
                append_draft(&mut self.draft, &text);
                self.transcribing = false;
                self.status.clear();
                self.busy_since = None;
                self.speech_rx = None;
            }
            Ok(Err(err)) => {
                self.error = Some(localize_assistant_error(&err));
                self.transcribing = false;
                self.status.clear();
                self.busy_since = None;
                self.speech_rx = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.transcribing = false;
                self.busy_since = None;
                self.speech_rx = None;
            }
        }
    }

    /// What the next question can call "this". `None` when nothing is selected.
    pub fn set_selection(&mut self, line: Option<String>) {
        self.selection = line;
    }

    pub fn show_docked(&mut self, ui: &mut egui::Ui, client: Option<LocalMcp>) {
        self.poll();
        if !self.docked_visible() {
            return;
        }
        self.header(ui, true);
        self.body(ui, client, true);
        if self.busy || self.transcribing || self.recorder.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
    }

    pub fn show_window(&mut self, ctx: &egui::Context, client: Option<LocalMcp>) {
        self.poll();
        if !self.open || !self.floating {
            return;
        }
        let text = crate::i18n::t();
        let mut open = true;
        crate::tool_window::show(
            ctx,
            "aprint-assistant",
            text.assistant_title,
            [520.0, 560.0],
            &mut open,
            true,
            |ui| {
                self.header(ui, false);
                self.body(ui, client.clone(), false);
            },
        );
        if !open {
            self.floating = false;
        }
        if self.busy || self.transcribing || self.recorder.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn header(&mut self, ui: &mut egui::Ui, docked: bool) {
        let text = crate::i18n::t();
        ui.horizontal(|ui| {
            ui.label(crate::icons::labeled(
                ui,
                crate::icons::ASSISTANT,
                text.assistant_title,
            ));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(text.assistant_close).clicked() {
                    self.close();
                }
                if docked {
                    if ui.button(text.assistant_open_window).clicked() {
                        self.floating = true;
                    }
                } else if ui.button(text.assistant_dock).clicked() {
                    self.floating = false;
                    self.open();
                }
            });
        });
        ui.add_space(f32::from(theme::SPACE_SM));
    }

    fn body(&mut self, ui: &mut egui::Ui, client: Option<LocalMcp>, docked: bool) {
        let text = crate::i18n::t();
        let provider = crate::preferences::ai_provider();
        let enabled = crate::preferences::ai_enabled() && provider != "off";
        if !enabled {
            editor_ui::hint_line(ui, text.assistant_disabled);
            ui.add_space(f32::from(theme::SPACE_SM));
            if ui.button(text.assistant_open_preferences).clicked() {
                self.open_preferences = true;
            }
            ui.add_space(f32::from(theme::SPACE_SM));
        }
        let selection = self.selection.as_deref().filter(|_| enabled);
        let composer = if selection.is_some() { 120.0 } else { 96.0 };
        let available = ui.available_height();
        let scroll_h = if docked {
            // A bottom panel sizes to its content. Using the leftover window
            // height would grow the panel over the book.
            (available - composer).clamp(96.0, 168.0)
        } else {
            (available - composer).max(160.0)
        };
        egui::Frame::new()
            .fill(theme::WORKSPACE)
            .stroke(egui::Stroke::new(1.0_f32, theme::STROKE))
            .inner_margin(theme::SPACE_SM)
            .corner_radius(4)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .max_height(scroll_h)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        if self.lines.is_empty() {
                            editor_ui::hint_line(ui, text.assistant_empty);
                        }
                        for message in &self.lines {
                            message_bubble(ui, message);
                        }
                        if self.busy {
                            pending_bubble(ui, &self.phase_text(), &self.partial);
                        }
                    });
            });
        if let Some(error) = &self.error {
            ui.add_space(f32::from(theme::SPACE_SM));
            editor_ui::error_banner(ui, error);
        }
        let status = self.activity_text();
        if !status.is_empty() {
            ui.add_space(f32::from(theme::SPACE_SM));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
                ui.spinner();
                editor_ui::status_line(ui, &status, false);
            });
        }
        ui.add_space(f32::from(theme::SPACE_SM));
        let enter = ui.input(|input| input.key_pressed(egui::Key::Enter) && !input.modifiers.shift);
        let composing = enabled && !self.busy && !self.transcribing && self.recorder.is_none();
        let placeholder = if self.busy {
            text.assistant_busy_placeholder
        } else {
            text.assistant_placeholder
        };
        if let Some(line) = self.selection.as_deref().filter(|_| enabled) {
            editor_ui::hint_line(ui, line);
        }
        let edit = ui.add_enabled(
            composing,
            egui::TextEdit::multiline(&mut self.draft)
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .hint_text(placeholder),
        );
        if enter && edit.has_focus() && self.draft.ends_with('\n') {
            self.draft.pop();
        }
        ui.add_space(f32::from(theme::SPACE_SM));
        ui.horizontal(|ui| {
            let can_send = composing && !self.draft.trim().is_empty() && client.is_some();
            let send = editor_ui::primary_button(ui, can_send, text.assistant_send);
            let send = if self.busy {
                send.on_disabled_hover_text(text.assistant_send_busy)
            } else {
                send
            };
            if send.clicked() || (enter && can_send && edit.has_focus()) {
                if let Some(client) = client.clone() {
                    self.send(client);
                }
            }
            let recording = self.recorder.is_some();
            let dictate_label = if recording {
                text.assistant_dictate_stop
            } else {
                text.assistant_dictate
            };
            let dictate_icon = if recording {
                crate::icons::STOP
            } else {
                crate::icons::MICROPHONE
            };
            let speech_ok = speech_ready();
            let can_dictate = enabled && speech_ok && !self.busy && !self.transcribing;
            let dictate = editor_ui::enabled_command(ui, can_dictate, dictate_icon, dictate_label);
            let dictate = if enabled && !speech_ok {
                dictate.on_disabled_hover_text(text.assistant_dictate_unavailable)
            } else {
                dictate.on_hover_text(text.assistant_dictate_hover)
            };
            if dictate.clicked() {
                if recording {
                    self.finish_dictation();
                } else {
                    self.start_dictation();
                }
            }
            let stop = ui.add_enabled(self.busy, egui::Button::new(text.assistant_stop));
            let stop = if self.busy {
                stop.on_hover_text(text.assistant_stop_hover)
            } else {
                stop.on_disabled_hover_text(text.assistant_stop_hover)
            };
            if stop.clicked() {
                self.cancel.store(true, Ordering::Relaxed);
                self.status = "stopping".into();
            }
        });
    }

    fn start_dictation(&mut self) {
        self.error = None;
        let config = match assistant_config() {
            Ok(config) => config,
            Err(err) => {
                self.error = Some(err);
                return;
            }
        };
        if !speech_available(&config) {
            self.error = Some(crate::i18n::t().assistant_speech_unsupported.into());
            return;
        }
        match crate::voice::Recorder::start() {
            Ok(recorder) => {
                self.recorder = Some(recorder);
                self.status.clear();
                self.busy_since = Some(Instant::now());
            }
            Err(err) => self.error = Some(localize_assistant_error(&err)),
        }
    }

    fn finish_dictation(&mut self) {
        let Some(recorder) = self.recorder.take() else {
            return;
        };
        let wav = match recorder.finish() {
            Ok(wav) => wav,
            Err(err) => {
                self.error = Some(localize_assistant_error(&err));
                return;
            }
        };
        let config = match assistant_config() {
            Ok(config) => config,
            Err(err) => {
                self.error = Some(err);
                return;
            }
        };
        let language = crate::preferences::current().language.code().to_string();
        let (tx, rx) = mpsc::channel();
        self.speech_rx = Some(rx);
        self.transcribing = true;
        self.busy_since = Some(Instant::now());
        self.error = None;
        thread::spawn(move || {
            let result = transcribe(&config, &wav, &language).map_err(|err| err.to_string());
            let _ = tx.send(result);
        });
    }

    fn send(&mut self, client: LocalMcp) {
        let user = self.draft.trim().to_string();
        if user.is_empty() || self.busy {
            return;
        }
        self.draft.clear();
        self.error = None;
        self.facts.clear();
        self.lines.push(Message {
            user: true,
            text: user.clone(),
            facts: Vec::new(),
        });
        self.busy = true;
        self.status = "sending".into();
        self.partial.clear();
        self.busy_since = Some(Instant::now());
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let history: Vec<(String, String)> = self
            .lines
            .iter()
            .take(self.lines.len().saturating_sub(1))
            .filter(|message| !message.text.is_empty())
            .map(|message| {
                let role = if message.user { "user" } else { "assistant" };
                (role.into(), message.text.clone())
            })
            .collect();
        let facts = self
            .lines
            .iter()
            .flat_map(|message| &message.facts)
            .map(|fact| fact.log.clone())
            .collect();
        let language = crate::preferences::current().language.code().to_string();
        let config = match assistant_config() {
            Ok(config) => config,
            Err(err) => {
                self.finish_turn();
                self.error = Some(err);
                return;
            }
        };
        let request = TurnRequest {
            config,
            language,
            history,
            facts,
            user,
            send_book_summary: crate::preferences::ai_send_book_summary(),
            send_hole_list: crate::preferences::ai_send_hole_list(),
            max_steps: crate::preferences::ai_max_steps(),
        };
        thread::spawn(move || {
            let tx_event = tx.clone();
            let tools = McpTools(client);
            let result = run_turn(&tools, &request, &cancel, |event| {
                let _ = tx_event.send(WorkerMsg::Event(event));
            })
            .map_err(|err| err.to_string());
            let _ = tx.send(WorkerMsg::Done(result));
        });
    }

    fn finish_turn(&mut self) {
        self.busy = false;
        self.status.clear();
        self.partial.clear();
        self.busy_since = None;
        self.rx = None;
    }

    fn phase_text(&self) -> String {
        let text = crate::i18n::t();
        if self.recorder.is_some() {
            text.assistant_listening.to_string()
        } else if self.transcribing {
            text.assistant_transcribing.to_string()
        } else if self.busy {
            let status = if self.status.is_empty() {
                "sending"
            } else {
                self.status.as_str()
            };
            phase_label(status, elapsed_secs(self.busy_since))
        } else {
            String::new()
        }
    }

    fn activity_text(&self) -> String {
        let phase = self.phase_text();
        if phase.is_empty() {
            return phase;
        }
        with_elapsed(&phase, elapsed_secs(self.busy_since))
    }
}

/// What a reply did, one line per effect. A reply without any says so, because
/// its text may tell otherwise.
fn done_lines(facts: &[Fact]) -> Vec<String> {
    let text = crate::i18n::t();
    if facts.is_empty() {
        return vec![text.assistant_done_nothing.into()];
    }
    let fill = crate::i18n::fill;
    facts
        .iter()
        .map(|fact| match &fact.done {
            Done::Edited { before, after } => fill(
                text.assistant_done_edited,
                &[
                    ("before", &before.to_string()),
                    ("after", &after.to_string()),
                ],
            ),
            Done::Opened { title, holes: None } => {
                fill(text.assistant_done_opened, &[("name", title)])
            }
            Done::Opened {
                title,
                holes: Some(holes),
            } => fill(
                text.assistant_done_made,
                &[("name", title), ("n", &holes.to_string())],
            ),
            Done::Written { path } => fill(text.assistant_done_written, &[("path", path)]),
        })
        .collect()
}

fn message_bubble(ui: &mut egui::Ui, message: &Message) {
    let user = message.user;
    let text = crate::i18n::t();
    let label = if user {
        text.assistant_you
    } else {
        text.assistant_reply
    };
    let width = ui.available_width();
    let bubble = (width * 0.72).clamp(220.0, 560.0).min(width);
    ui.horizontal(|ui| {
        if user {
            ui.add_space((width - bubble).max(0.0));
        }
        ui.vertical(|ui| {
            ui.set_width(bubble);
            egui::Frame::new()
                .fill(if user { theme::WINDOW } else { theme::PANEL })
                .stroke(egui::Stroke::new(1.0_f32, theme::STROKE))
                .inner_margin(theme::SPACE_SM)
                .corner_radius(4)
                .show(ui, |ui| {
                    ui.set_width((bubble - 16.0).max(80.0));
                    editor_ui::hint_line(ui, label);
                    ui.add_space(f32::from(theme::SPACE_XS));
                    if !message.text.is_empty() {
                        ui.label(egui::RichText::new(&message.text).color(theme::TEXT));
                    }
                    if !user {
                        ui.add_space(f32::from(theme::SPACE_XS));
                        for line in done_lines(&message.facts) {
                            editor_ui::hint_line(ui, &line);
                        }
                    }
                });
        });
    });
    ui.add_space(f32::from(theme::SPACE_SM));
}

fn pending_bubble(ui: &mut egui::Ui, phase: &str, partial: &str) {
    let text = crate::i18n::t();
    let width = ui.available_width();
    let bubble = (width * 0.72).clamp(220.0, 560.0).min(width);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(bubble);
            egui::Frame::new()
                .fill(theme::PANEL)
                .stroke(egui::Stroke::new(1.0_f32, theme::STROKE))
                .inner_margin(theme::SPACE_SM)
                .corner_radius(4)
                .show(ui, |ui| {
                    ui.set_width((bubble - 16.0).max(80.0));
                    editor_ui::hint_line(ui, text.assistant_reply);
                    ui.add_space(f32::from(theme::SPACE_XS));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
                        ui.spinner();
                        ui.label(egui::RichText::new(phase).color(theme::TEXT));
                    });
                    if !partial.is_empty() {
                        ui.add_space(f32::from(theme::SPACE_XS));
                        ui.label(egui::RichText::new(partial).color(theme::TEXT));
                    }
                });
        });
    });
    ui.add_space(f32::from(theme::SPACE_SM));
}

fn tool_status(name: &str, detail: &str) -> String {
    match name {
        "query" => format!("query:{detail}"),
        "command" => "command".into(),
        "view" => "view".into(),
        _ => "working".into(),
    }
}

fn phase_label(status: &str, elapsed_secs: u64) -> String {
    let text = crate::i18n::t();
    match status {
        "sending" => text.assistant_sending.into(),
        "reading" => text.assistant_reading.into(),
        "creating" => text.assistant_creating.into(),
        "writing" => text.assistant_writing.into(),
        "waiting_run" => text.assistant_waiting_run.into(),
        "thinking" if elapsed_secs >= 12 => text.assistant_waiting.into(),
        "thinking" => text.assistant_thinking.into(),
        "command" => text.assistant_commanding.into(),
        "view" => text.assistant_viewing.into(),
        "working" => text.assistant_working.into(),
        "stopping" => text.assistant_stopping.into(),
        other if other.starts_with("query:") => query_label(&other[6..]),
        other
            if other.starts_with("query ")
                || other.starts_with("command ")
                || other.starts_with("view ") =>
        {
            text.assistant_working.into()
        }
        other => other.to_string(),
    }
}

fn query_label(target: &str) -> String {
    let text = crate::i18n::t();
    match target {
        "desk" | "session" | "catalog" | "help" => text.assistant_reading_desk.into(),
        "book" | "holes" | "checks" => text.assistant_reading_book.into(),
        "library" => text.assistant_reading_library.into(),
        "instrument" | "capabilities" => text.assistant_reading_instrument.into(),
        _ => text.assistant_reading.into(),
    }
}

fn elapsed_secs(started: Option<Instant>) -> u64 {
    started
        .map(|started| started.elapsed().as_secs())
        .unwrap_or(0)
}

fn with_elapsed(phase: &str, elapsed_secs: u64) -> String {
    if elapsed_secs < 3 {
        return phase.to_string();
    }
    crate::i18n::fill(
        crate::i18n::t().assistant_elapsed,
        &[("phase", phase), ("seconds", &elapsed_secs.to_string())],
    )
}

fn localize_assistant_error(err: &str) -> String {
    let text = crate::i18n::t();
    if err == "too many tool steps" {
        text.assistant_too_many_steps.into()
    } else if err == "stopped" {
        text.assistant_stopped.into()
    } else if err == "empty model reply" {
        text.assistant_empty_reply.into()
    } else if err.contains("agent_busy") {
        text.assistant_agent_busy.into()
    } else if err == "Cursor run timed out" || err.to_ascii_lowercase().contains("timed out") {
        text.assistant_timed_out.into()
    } else if err == "speech unsupported" {
        text.assistant_speech_unsupported.into()
    } else if err == "speech empty" || err.starts_with("speech empty:") {
        text.assistant_speech_empty.into()
    } else if err == "microphone missing" {
        text.assistant_mic_missing.into()
    } else if err.starts_with("microphone denied") {
        text.assistant_mic_denied.into()
    } else {
        err.to_string()
    }
}

fn append_draft(draft: &mut String, spoken: &str) {
    let spoken = spoken.trim();
    if spoken.is_empty() {
        return;
    }
    if draft.trim().is_empty() {
        *draft = spoken.to_string();
        return;
    }
    if !draft.ends_with(' ') && !draft.ends_with('\n') {
        draft.push(' ');
    }
    draft.push_str(spoken);
}

fn assistant_config() -> Result<ClientConfig, String> {
    let provider = Provider::from_code(&crate::preferences::ai_provider()).unwrap_or(Provider::Off);
    if provider == Provider::Off {
        return Err(crate::i18n::t().assistant_disabled.into());
    }
    let mut model = crate::preferences::ai_model();
    if model.is_empty() {
        model = provider.default_model().to_string();
    }
    let base_url = provider.resolved_base_url(&crate::preferences::ai_base_url());
    Ok(ClientConfig {
        provider,
        model,
        base_url,
        api_key: crate::ai_secrets::api_key(provider.code()),
    })
}

fn persist_shown(shown: bool) {
    crate::preferences::update(|edit| edit.set_assistant_shown(shown));
}

fn speech_available(config: &ClientConfig) -> bool {
    speech_ready_for(config.provider, &config.base_url)
}

fn speech_ready() -> bool {
    if !crate::preferences::ai_enabled() {
        return false;
    }
    let provider = Provider::from_code(&crate::preferences::ai_provider()).unwrap_or(Provider::Off);
    speech_ready_for(
        provider,
        &provider.resolved_base_url(&crate::preferences::ai_base_url()),
    )
}

fn speech_ready_for(provider: Provider, base_url: &str) -> bool {
    match provider {
        Provider::Off | Provider::Anthropic => false,
        Provider::Cursor => {
            let url = Provider::Cursor.resolved_base_url(base_url);
            url != Provider::Cursor.default_base_url()
                && !url.eq_ignore_ascii_case("https://api.cursor.com")
                && !url.eq_ignore_ascii_case("https://api.cursor.com/v1")
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::{done_lines, phase_label, query_label, tool_status, with_elapsed};
    use aprint_assistant::{Done, Fact};

    #[test]
    fn a_reply_shows_what_it_did_or_that_it_did_nothing() {
        let nothing = crate::i18n::t().assistant_done_nothing;
        assert_eq!(done_lines(&[]), vec![nothing]);
        let edit = Fact {
            done: Done::Edited {
                before: 1614,
                after: 885,
            },
            log: String::new(),
        };
        let lines = done_lines(&[edit]);
        assert!(lines[0].contains("1614") && lines[0].contains("885"));
    }

    #[test]
    fn send_and_think_are_named() {
        let text = crate::i18n::t();
        assert_eq!(phase_label("sending", 0), text.assistant_sending);
        assert_eq!(phase_label("thinking", 0), text.assistant_thinking);
        assert_eq!(phase_label("thinking", 12), text.assistant_waiting);
        assert_eq!(phase_label("creating", 0), text.assistant_creating);
        assert_eq!(phase_label("writing", 3), text.assistant_writing);
        assert_eq!(phase_label("waiting_run", 1), text.assistant_waiting_run);
        assert_eq!(phase_label("stopping", 4), text.assistant_stopping);
    }

    #[test]
    fn tool_phases_stay_readable() {
        let text = crate::i18n::t();
        assert_eq!(tool_status("query", "book"), "query:book");
        assert_eq!(tool_status("command", "edit.merge"), "command");
        assert_eq!(phase_label("query:book", 0), text.assistant_reading_book);
        assert_eq!(query_label("library"), text.assistant_reading_library);
        assert_eq!(phase_label("command", 0), text.assistant_commanding);
        assert_eq!(phase_label("view", 0), text.assistant_viewing);
    }

    #[test]
    fn elapsed_appears_after_a_short_wait() {
        let phase = crate::i18n::t().assistant_thinking;
        assert_eq!(with_elapsed(phase, 2), phase);
        let later = with_elapsed(phase, 8);
        assert!(later.contains(phase));
        assert!(later.contains('8'));
    }
}
