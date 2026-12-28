//! Assistant chat: docked at the bottom of the studio, or in its own window.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread;

use aprint_assistant::{run_turn, ClientConfig, Provider, TurnEvent, TurnRequest};
use aprint_host::AgentClient;
use eframe::egui;

use crate::editor_ui;
use crate::theme;

enum WorkerMsg {
    Event(TurnEvent),
    Done(Result<String, String>),
}

/// Chat state for the optional assistant.
pub struct AssistantDesk {
    open: bool,
    floating: bool,
    open_preferences: bool,
    draft: String,
    lines: Vec<(bool, String)>,
    busy: bool,
    status: String,
    error: Option<String>,
    rx: Option<Receiver<WorkerMsg>>,
    cancel: Arc<AtomicBool>,
}

impl AssistantDesk {
    pub fn new() -> Self {
        let enabled =
            crate::preferences::ai_enabled() && crate::preferences::ai_provider() != "off";
        Self {
            open: enabled,
            floating: false,
            open_preferences: false,
            draft: String::new(),
            lines: Vec::new(),
            busy: false,
            status: String::new(),
            error: None,
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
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
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open = true;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.floating = false;
    }

    pub fn take_open_preferences(&mut self) -> bool {
        let open = self.open_preferences;
        self.open_preferences = false;
        open
    }

    pub fn poll(&mut self) {
        let Some(rx) = self.rx.as_ref() else {
            return;
        };
        loop {
            match rx.try_recv() {
                Ok(WorkerMsg::Event(TurnEvent::Status(status))) => self.status = status,
                Ok(WorkerMsg::Event(TurnEvent::Tool { name, detail })) => {
                    self.status = format!("{name} {detail}");
                }
                Ok(WorkerMsg::Done(Ok(text))) => {
                    self.lines.push((false, text));
                    self.busy = false;
                    self.status.clear();
                    self.rx = None;
                    break;
                }
                Ok(WorkerMsg::Done(Err(err))) => {
                    self.error = Some(localize_assistant_error(&err));
                    self.busy = false;
                    self.status.clear();
                    self.rx = None;
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.busy = false;
                    self.rx = None;
                    break;
                }
            }
        }
    }

    pub fn show_docked(&mut self, ui: &mut egui::Ui, client: Option<AgentClient>) {
        self.poll();
        if !self.docked_visible() {
            return;
        }
        self.header(ui, true);
        self.body(ui, client, true);
        if self.busy {
            ui.ctx().request_repaint();
        }
    }

    pub fn show_window(&mut self, ctx: &egui::Context, client: Option<AgentClient>) {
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
        if self.busy {
            ctx.request_repaint();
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
                    self.open = true;
                }
            });
        });
        ui.add_space(f32::from(theme::SPACE_SM));
    }

    fn body(&mut self, ui: &mut egui::Ui, client: Option<AgentClient>, docked: bool) {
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
        let composer = 96.0;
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
                        for (user, line) in &self.lines {
                            message_bubble(ui, *user, line);
                        }
                    });
            });
        if let Some(error) = &self.error {
            ui.add_space(f32::from(theme::SPACE_SM));
            editor_ui::error_banner(ui, error);
        }
        if !self.status.is_empty() {
            ui.add_space(f32::from(theme::SPACE_XS));
            editor_ui::hint_line(ui, &status_label(&self.status));
        }
        ui.add_space(f32::from(theme::SPACE_SM));
        let enter = ui.input(|input| input.key_pressed(egui::Key::Enter) && !input.modifiers.shift);
        let edit = ui.add_enabled(
            enabled && !self.busy,
            egui::TextEdit::multiline(&mut self.draft)
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .hint_text(text.assistant_placeholder),
        );
        if enter && edit.has_focus() && self.draft.ends_with('\n') {
            self.draft.pop();
        }
        ui.add_space(f32::from(theme::SPACE_SM));
        ui.horizontal(|ui| {
            let can_send =
                enabled && !self.busy && !self.draft.trim().is_empty() && client.is_some();
            if editor_ui::primary_button(ui, can_send, text.assistant_send).clicked()
                || (enter && can_send && edit.has_focus())
            {
                if let Some(client) = client.clone() {
                    self.send(client);
                }
            }
            if ui
                .add_enabled(self.busy, egui::Button::new(text.assistant_stop))
                .clicked()
            {
                self.cancel.store(true, Ordering::Relaxed);
            }
        });
    }

    fn send(&mut self, client: AgentClient) {
        let user = self.draft.trim().to_string();
        if user.is_empty() {
            return;
        }
        self.draft.clear();
        self.error = None;
        self.lines.push((true, user.clone()));
        self.busy = true;
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let history: Vec<(String, String)> = self
            .lines
            .iter()
            .take(self.lines.len().saturating_sub(1))
            .map(|(is_user, text)| {
                (
                    if *is_user {
                        "user".into()
                    } else {
                        "assistant".into()
                    },
                    text.clone(),
                )
            })
            .collect();
        let language = crate::preferences::current().language.code().to_string();
        let provider =
            Provider::from_code(&crate::preferences::ai_provider()).unwrap_or(Provider::Off);
        if provider == Provider::Off {
            self.busy = false;
            self.error = Some(crate::i18n::t().assistant_disabled.into());
            return;
        }
        let mut model = crate::preferences::ai_model();
        if model.is_empty() {
            model = provider.default_model().to_string();
        }
        let mut base_url = crate::preferences::ai_base_url();
        if base_url.is_empty() {
            base_url = provider.default_base_url().to_string();
        }
        let config = ClientConfig {
            provider,
            model,
            base_url,
            api_key: crate::ai_secrets::api_key(provider.code()),
        };
        let request = TurnRequest {
            config,
            language,
            history,
            user,
            send_book_summary: crate::preferences::ai_send_book_summary(),
            send_hole_list: crate::preferences::ai_send_hole_list(),
        };
        thread::spawn(move || {
            let tx_event = tx.clone();
            let result = run_turn(&client, &request, &cancel, |event| {
                let _ = tx_event.send(WorkerMsg::Event(event));
            })
            .map_err(|err| err.to_string());
            let _ = tx.send(WorkerMsg::Done(result));
        });
    }
}

fn message_bubble(ui: &mut egui::Ui, user: bool, line: &str) {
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
                    ui.label(egui::RichText::new(line).color(theme::TEXT));
                });
        });
    });
    ui.add_space(f32::from(theme::SPACE_SM));
}

fn status_label(status: &str) -> String {
    let text = crate::i18n::t();
    match status {
        "reading" => text.assistant_reading.into(),
        "thinking" => text.assistant_thinking.into(),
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

fn localize_assistant_error(err: &str) -> String {
    if err == "too many tool steps" {
        crate::i18n::t().assistant_too_many_steps.into()
    } else {
        err.to_string()
    }
}
