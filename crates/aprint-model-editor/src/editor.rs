//! Graph canvas: boxes, dynamic ports, and the links between them.
//!
//! `egui-snarl` draws the boxes and the wires. The file on disk stays the
//! pipeline graph, so a run does not depend on the widget.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use aprint_pipeline::{
    basic_script, book_change, connect, read_graph, schedule_order, write_graph, DataType,
    Direction, Graph, HostHandle, Kind, Line, Port,
};
use eframe::egui;
use egui_snarl::ui::{
    get_selected_nodes, BackgroundPattern, PinInfo, SnarlStyle, SnarlViewer, SnarlWidget, WireStyle,
};
use egui_snarl::{InPin, InPinId, NodeId, OutPin, OutPinId, Snarl};

use crate::i18n::{self, Language};
use crate::theme;

const PAPER: egui::Color32 = egui::Color32::from_rgb(252, 251, 248);
const GRID: egui::Color32 = egui::Color32::from_rgb(226, 220, 210);
const PORT_IN: egui::Color32 = egui::Color32::from_rgb(20, 80, 160);
const PORT_OUT: egui::Color32 = egui::Color32::from_rgb(20, 110, 70);
const FADED: egui::Color32 = egui::Color32::from_rgb(180, 176, 168);

static NEXT_WINDOW: AtomicU64 = AtomicU64::new(1);

struct ClipNode {
    id: NodeId,
    kind: Kind,
    pos: egui::Pos2,
}

enum Zoom {
    In,
    Out,
    Actual,
}

struct Clip {
    nodes: Vec<ClipNode>,
    links: Vec<(NodeId, String, NodeId, String)>,
}

/// A Standard block carried from the palette onto the canvas.
#[derive(Clone)]
struct PaletteBlock {
    kind: Kind,
}

enum Draft {
    None,
    Midi,
    Terminal {
        name: String,
        data: DataType,
        entry: bool,
        text: String,
    },
    ScaleBox {
        concentrator: bool,
        scale: String,
    },
    MidiSplit {
        first: u8,
        last: u8,
        channels: String,
    },
    Open {
        instrument: String,
    },
    Script {
        source: String,
        error: String,
    },
}

struct ConsoleRow {
    text: String,
    error: bool,
}

impl ConsoleRow {
    fn note(text: String) -> Self {
        Self { text, error: false }
    }

    fn from_line(language: Language, line: &Line) -> Self {
        Self {
            text: i18n::console_line(language, line),
            error: matches!(
                line,
                Line::Issue(_) | Line::ModelHasErrors | Line::Failed { .. }
            ),
        }
    }
}

/// The model editor. It draws into the `egui` context it is given, so the
/// studio can host it and a standalone window can host it too.
pub struct ModelEditor {
    window_id: u64,
    host: HostHandle,
    snarl: Snarl<Kind>,
    undo: Vec<Snarl<Kind>>,
    redo: Vec<Snarl<Kind>>,
    selected: HashSet<NodeId>,
    clipboard: Option<Clip>,
    zoom: Option<Zoom>,
    gesture_saved: bool,
    console: Vec<ConsoleRow>,
    worker: Option<JoinHandle<()>>,
    report_rx: Option<Receiver<aprint_pipeline::Report>>,
    cancel: Arc<AtomicBool>,
    status: String,
    path: Option<PathBuf>,
    language: Language,
    config: Option<NodeId>,
    draft: Draft,
    previews: HashMap<NodeId, String>,
    /// Graph ids from the last run, so a terminal preview finds its box.
    run_ids: HashMap<u64, NodeId>,
    confirm: Option<PathBuf>,
    place: f32,
    captures: bool,
    /// Canvas rectangle and its graph-to-screen transform, from the last frame.
    view: Option<(egui::Rect, egui::emath::TSTransform)>,
}

impl ModelEditor {
    pub fn new(host: HostHandle) -> Self {
        Self {
            window_id: NEXT_WINDOW.fetch_add(1, Ordering::Relaxed),
            host,
            snarl: Snarl::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            selected: HashSet::new(),
            clipboard: None,
            zoom: None,
            gesture_saved: false,
            console: Vec::new(),
            worker: None,
            report_rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
            status: String::new(),
            path: None,
            language: Language::English,
            config: None,
            draft: Draft::None,
            previews: HashMap::new(),
            run_ids: HashMap::new(),
            confirm: None,
            place: 0.0,
            captures: false,
            view: None,
        }
    }

    pub fn window_id(&self) -> u64 {
        self.window_id
    }

    pub fn title(&self) -> String {
        i18n::text(self.language).title.into()
    }

    pub fn set_language(&mut self, code: &str) {
        self.language = Language::from_code(code);
    }

    /// True while the pointer is over this editor, so the book window can leave
    /// its shortcuts alone for that frame.
    pub fn captures_keys(&self) -> bool {
        self.captures
    }

    /// Replaces the graph with one built by the studio, without a file path.
    pub fn load_graph(&mut self, graph: Graph) {
        self.replace_graph(graph);
        self.status = i18n::text(self.language).title.into();
    }

    /// Places the boxes by dependency, as the Layout command does.
    pub fn arrange(&mut self) {
        self.layout();
    }

    /// The graph on the canvas. Box ids hold until a box is added or removed.
    pub fn graph(&self) -> Graph {
        snarl_to_graph(&self.snarl, &self.host).0
    }

    pub fn is_running(&self) -> bool {
        self.report_rx.is_some()
    }

    /// Console text, oldest line first.
    pub fn console_text(&self) -> Vec<String> {
        self.console.iter().map(|row| row.text.clone()).collect()
    }

    /// Writes `source` onto the script box `id` of [`Self::graph`], as one undo.
    ///
    /// A source that does not load is refused and the box keeps its script.
    pub fn set_script(&mut self, id: u64, source: &str) -> Result<(), String> {
        let (_, boxes) = snarl_to_graph(&self.snarl, &self.host);
        let node = *boxes
            .get(&id)
            .ok_or_else(|| format!("no box has the id {id}"))?;
        if !matches!(self.snarl.get_node(node), Some(Kind::Script { .. })) {
            return Err(format!("box {id} is not a script box"));
        }
        if self.config == Some(node) {
            return Err(format!("the settings of box {id} are open"));
        }
        aprint_pipeline::compile_script(source, &self.host)?;
        let host = self.host.clone();
        self.edit(|snarl| {
            if let Some(kind) = snarl.get_node_mut(node) {
                *kind = Kind::Script {
                    source: source.to_string(),
                };
            }
            prune_pins(snarl, node, &host);
        });
        Ok(())
    }

    /// Runs the graph as the Run button does and waits up to `limit`.
    ///
    /// Returns nothing when the graph is still running. The run goes on, and
    /// its lines reach the console when it ends.
    pub fn run_within(&mut self, limit: Duration) -> Option<Vec<Line>> {
        self.poll_run();
        self.start_run();
        let report = self.report_rx.as_ref()?.recv_timeout(limit).ok()?;
        let lines = report.lines.clone();
        self.finish_report(report);
        self.report_rx = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        Some(lines)
    }

    pub fn load_path(&mut self, path: &Path) -> Result<(), String> {
        let text = std::fs::read_to_string(path)
            .map_err(|err| format!("Could not read {}: {err}", path.display()))?;
        self.snarl = graph_to_snarl(&read_graph(&text)?, &self.host);
        self.path = Some(path.to_path_buf());
        self.undo.clear();
        self.redo.clear();
        self.selected.clear();
        self.previews.clear();
        self.status = i18n::fill(
            i18n::text(self.language).opened_file,
            &[("name", &path.display().to_string())],
        );
        Ok(())
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.poll_run();
        if self.report_rx.is_some() {
            ui.ctx().request_repaint();
        }
        let hovering_chrome = ui.ui_contains_pointer();
        ui.painter().rect_filled(ui.max_rect(), 0.0, theme::WINDOW);
        self.menu_bar(ui);
        self.toolbar(ui);
        if !self.status.is_empty() {
            ui.label(&self.status);
        }
        ui.add_space(f32::from(theme::SPACE_LG));
        let gap = f32::from(theme::SPACE_LG);
        // The console is a dock. The graph must not grow past it, or the
        // report is painted below the window and a run looks silent.
        let console_dock = 148.0;
        let available = ui.available_height();
        let body = if available.is_finite() {
            (available - gap - console_dock).max(0.0)
        } else {
            420.0
        };
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(220.0);
                ui.set_min_height(body);
                ui.set_max_height(body);
                self.palette(ui);
            });
            ui.add_space(gap);
            let graph_width = ui.available_width();
            ui.vertical(|ui| {
                ui.set_width(graph_width);
                ui.set_min_height(body);
                ui.set_max_height(body);
                self.canvas(ui);
            });
        });
        ui.add_space(gap);
        self.console(ui);
        self.config_window(ui.ctx());
        self.confirm_window(ui.ctx());
        self.captures = hovering_chrome || self.config.is_some() || self.confirm.is_some();
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let text = i18n::text(self.language);
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(text.menu_file, |ui| {
                ui.menu_button(text.new, |ui| self.new_menu(ui));
                if ui.button(text.open).clicked() {
                    self.open_dialog();
                    ui.close();
                }
                if ui.button(text.save).clicked() {
                    self.save_dialog(false);
                    ui.close();
                }
            });
        });
    }

    fn new_menu(&mut self, ui: &mut egui::Ui) {
        let text = i18n::text(self.language);
        if ui.button(text.new_blank).clicked() {
            self.replace_graph(Graph::default());
            ui.close();
        }
        if ui.button(text.new_midi).clicked() {
            self.replace_graph(aprint_pipeline::midi_load());
            ui.close();
        }
        if ui.button(text.new_book).clicked() {
            self.replace_graph(book_change());
            ui.close();
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let text = i18n::text(self.language);
        let running = self.report_rx.is_some();
        ui.horizontal(|ui| {
            ui.menu_button(
                crate::icons::labeled(ui, crate::icons::NEW, text.new, egui::Color32::PLACEHOLDER),
                |ui| self.new_menu(ui),
            );
            if theme::command(ui, true, crate::icons::OPEN, text.open).clicked() {
                self.open_dialog();
            }
            if theme::command(ui, true, crate::icons::SAVE, text.save).clicked() {
                self.save_dialog(false);
            }
            ui.separator();
            if theme::command(ui, !self.undo.is_empty(), crate::icons::UNDO, text.undo).clicked() {
                self.undo();
            }
            if theme::command(ui, !self.redo.is_empty(), crate::icons::REDO, text.redo).clicked() {
                self.redo();
            }
            if theme::command(ui, !self.selected.is_empty(), crate::icons::COPY, text.copy)
                .clicked()
            {
                self.copy();
            }
            if theme::command(ui, !self.selected.is_empty(), crate::icons::CUT, text.cut).clicked()
            {
                self.copy();
                self.remove_selected();
            }
            if theme::command(
                ui,
                self.clipboard.is_some(),
                crate::icons::PASTE,
                text.paste,
            )
            .clicked()
            {
                self.paste();
            }
            ui.separator();
            if theme::command(ui, true, crate::icons::ZOOM_IN, text.zoom_in).clicked() {
                self.zoom = Some(Zoom::In);
            }
            if theme::command(ui, true, crate::icons::ZOOM_OUT, text.zoom_out).clicked() {
                self.zoom = Some(Zoom::Out);
            }
            if theme::command(ui, true, crate::icons::ACTUAL, text.actual).clicked() {
                self.zoom = Some(Zoom::Actual);
            }
            if theme::command(
                ui,
                self.snarl.nodes_pos_ids().next().is_some(),
                crate::icons::LAYOUT,
                text.layout,
            )
            .clicked()
            {
                self.layout();
            }
            ui.add_space(f32::from(theme::SPACE_LG));
            if theme::danger(ui, !self.selected.is_empty(), text.remove).clicked() {
                self.remove_selected();
            }
            if running && theme::command(ui, true, crate::icons::STOP, text.stop).clicked() {
                self.cancel.store(true, Ordering::Relaxed);
            }
            if theme::primary_command(ui, !running, crate::icons::RUN, text.run).clicked() {
                self.start_run();
            }
        });
        let y = ui.cursor().min.y;
        ui.painter().hline(
            ui.max_rect().x_range(),
            y,
            egui::Stroke::new(1.0, theme::STROKE),
        );
    }

    fn palette(&mut self, ui: &mut egui::Ui) {
        let text = i18n::text(self.language);
        egui::ScrollArea::vertical().show(ui, |ui| {
            theme::section(ui, text.palette, text.palette_hint, |ui| {
                for (label, kind) in palette(text) {
                    let response = ui.add(
                        egui::Button::new(label)
                            .min_size(egui::vec2(ui.available_width(), 28.0))
                            .sense(egui::Sense::click_and_drag()),
                    );
                    if response.drag_started() {
                        response.dnd_set_drag_payload(PaletteBlock { kind: kind.clone() });
                    }
                    if response.clicked() {
                        let pos = self.next_place();
                        self.add_node(kind, pos);
                    }
                    if response.dragged() {
                        self.paint_palette_drag(ui.ctx(), label);
                    }
                }
            });
        });
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let text = i18n::text(self.language);
        let (graph, to_snarl) = snarl_to_graph(&self.snarl, &self.host);
        let scheduled = schedule_order(&graph, &self.host)
            .into_iter()
            .filter_map(|id| to_snarl.get(&id).copied())
            .collect();
        let before = self.snarl.clone();
        let before_pos = positions(&self.snarl);
        let mut viewer = Viewer {
            host: &self.host,
            language: self.language,
            scheduled,
            previews: &self.previews,
            configure: None,
            status: None,
            edited: false,
            zoom: self.zoom.take(),
            empty: text.empty,
            menu: palette(text),
            transform: egui::emath::TSTransform::IDENTITY,
        };
        let snarl_id = ui.make_persistent_id(("aprint-snarl", self.window_id));
        // The snarl layer reports an unbounded rect. The widget we allocated
        // is the canvas the pointer actually lands on.
        let canvas = ui.max_rect();
        ui.painter().rect_filled(canvas, 2.0, PAPER);
        let _response = SnarlWidget::new().id(snarl_id).style(snarl_style()).show(
            &mut self.snarl,
            &mut viewer,
            ui,
        );
        let transform = viewer.transform;
        let edited = viewer.edited;
        let configure = viewer.configure;
        let status = viewer.status.take();
        drop(viewer);
        self.view = Some((canvas, transform));
        self.take_palette_drop(ui.ctx(), canvas, transform);
        if let Some(message) = status {
            self.status = message;
        }
        if let Some(node) = configure {
            self.open_config(node);
        }
        self.selected = get_selected_nodes(snarl_id, ui.ctx()).into_iter().collect();
        let moved = positions(&self.snarl) != before_pos;
        if (edited || moved) && !self.gesture_saved {
            self.push_snapshot(before);
            self.gesture_saved = true;
        }
        if !ui.input(|input| input.pointer.any_down()) {
            self.gesture_saved = false;
        }
    }

    fn console(&mut self, ui: &mut egui::Ui) {
        let text = i18n::text(self.language);
        let running = self.report_rx.is_some();
        ui.horizontal(|ui| {
            ui.strong(text.console);
            if ui.button(text.clear).clicked() {
                self.console.clear();
            }
        });
        ui.add_space(f32::from(theme::SPACE_XS));
        let log_height = ui.available_height().clamp(72.0, 160.0);
        egui::Frame::new()
            .fill(theme::FIELD)
            .stroke(egui::Stroke::new(1.0, theme::STROKE))
            .corner_radius(4)
            .inner_margin(theme::SPACE_SM)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(log_height)
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for row in &self.console {
                            let mut line = egui::RichText::new(&row.text).monospace();
                            if row.error {
                                line = line.color(theme::ERROR);
                            }
                            ui.label(line);
                        }
                        if running {
                            ui.label(egui::RichText::new(text.start).monospace().weak());
                        }
                    });
            });
    }

    fn config_window(&mut self, ctx: &egui::Context) {
        let Some(id) = self.config else {
            return;
        };
        if self.snarl.get_node(id).is_none() {
            self.config = None;
            self.draft = Draft::None;
            return;
        }
        let mut open = true;
        let title = i18n::text(self.language).config_title.to_string();
        let mut apply = false;
        let mut fill = false;
        let mut cancel = false;
        theme::floating(title, ctx)
            .id(window_id("model-config", self.window_id))
            .open(&mut open)
            .resizable(true)
            .default_width(420.0)
            .show(ctx, |ui| {
                let text = i18n::text(self.language);
                theme::section(ui, text.config_title, text.config_hint, |ui| {
                    self.draft_ui(ui, text);
                    ui.add_space(f32::from(theme::SPACE_MD));
                    ui.horizontal(|ui| {
                        if theme::primary_command(ui, true, crate::icons::SAVE, text.apply)
                            .clicked()
                        {
                            apply = true;
                        }
                        if matches!(self.draft, Draft::Script { .. })
                            && ui.button(text.fill_template).clicked()
                        {
                            fill = true;
                        }
                        if ui.button(text.cancel).clicked() {
                            cancel = true;
                        }
                    });
                });
            });
        if fill {
            if let Draft::Script { source, error } = &mut self.draft {
                *source = basic_script().into();
                *error = String::new();
            }
        }
        if apply {
            self.apply_draft(id);
        }
        if cancel || !open {
            self.config = None;
            self.draft = Draft::None;
        }
    }

    fn draft_ui(&mut self, ui: &mut egui::Ui, text: &i18n::Text) {
        let names = self.host.with(|host| host.scale_names());
        let instruments = self.host.with(|host| host.instrument_names());
        match &mut self.draft {
            Draft::None => {}
            Draft::Midi => theme::hint_line(ui, text.midi_hint),
            Draft::Terminal {
                name,
                data,
                entry,
                text: value,
            } => {
                labeled(ui, text.name, |ui| {
                    ui.text_edit_singleline(name);
                });
                labeled(ui, text.type_label, |ui| {
                    type_combo(ui, data, text);
                });
                ui.checkbox(entry, text.entry);
                let path = match *data {
                    DataType::File => Some(false),
                    DataType::Book => Some(true),
                    _ => None,
                };
                labeled(ui, text.value, |ui| {
                    if let Some(book) = path {
                        file_path_field(ui, value, text.browse, book);
                    } else {
                        ui.text_edit_singleline(value);
                    }
                });
                if let Some(book) = path {
                    theme::hint_line(
                        ui,
                        if book {
                            text.book_path_hint
                        } else {
                            text.file_path_hint
                        },
                    );
                }
            }
            Draft::ScaleBox { scale, .. } => {
                if names.is_empty() {
                    theme::hint_line(ui, text.no_folder);
                }
                labeled(ui, text.scale, |ui| {
                    name_combo(ui, "model-scale", scale, &names, text.not_set);
                });
            }
            Draft::MidiSplit {
                first,
                last,
                channels,
            } => {
                labeled(ui, text.first_note, |ui| {
                    ui.add(egui::DragValue::new(first).range(0..=127));
                });
                labeled(ui, text.last_note, |ui| {
                    ui.add(egui::DragValue::new(last).range(0..=127));
                });
                labeled(ui, text.channels, |ui| {
                    ui.text_edit_singleline(channels);
                });
                theme::hint_line(ui, text.channels_hint);
            }
            Draft::Open { instrument } => {
                if instruments.is_empty() {
                    theme::hint_line(ui, text.no_folder);
                }
                labeled(ui, text.instrument, |ui| {
                    name_combo(
                        ui,
                        "model-instrument",
                        instrument,
                        &instruments,
                        text.not_set,
                    );
                });
            }
            Draft::Script { source, error } => {
                ui.label(text.script);
                theme::hint_line(ui, text.script_hint);
                ui.add(
                    egui::TextEdit::multiline(source)
                        .desired_rows(14)
                        .code_editor(),
                );
                if !error.is_empty() {
                    ui.add_space(f32::from(theme::SPACE_SM));
                    theme::error_banner(ui, error);
                }
            }
        }
    }

    fn confirm_window(&mut self, ctx: &egui::Context) {
        let Some(path) = self.confirm.clone() else {
            return;
        };
        let text = i18n::text(self.language);
        let mut open = true;
        let mut replace = false;
        let mut cancel = false;
        theme::floating(text.replace_title, ctx)
            .id(window_id("model-overwrite", self.window_id))
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(i18n::fill(
                    text.replace_body,
                    &[("name", &path.display().to_string())],
                ));
                ui.add_space(f32::from(theme::SPACE_MD));
                ui.horizontal(|ui| {
                    if ui.button(text.cancel).clicked() {
                        cancel = true;
                    }
                    ui.add_space(f32::from(theme::SPACE_LG));
                    if theme::danger(ui, true, text.replace).clicked() {
                        replace = true;
                    }
                });
            });
        if replace {
            self.confirm = None;
            self.write_path(&path);
        } else if cancel || !open {
            self.confirm = None;
        }
    }

    fn open_config(&mut self, id: NodeId) {
        let Some(kind) = self.snarl.get_node(id) else {
            return;
        };
        self.draft = match kind {
            Kind::MidiFile => Draft::Midi,
            Kind::Terminal {
                name,
                data,
                entry,
                text,
            } => Draft::Terminal {
                name: name.clone(),
                data: *data,
                entry: *entry,
                text: text.clone(),
            },
            Kind::Concentrator { scale } => Draft::ScaleBox {
                concentrator: true,
                scale: scale.clone(),
            },
            Kind::Distributor { scale } => Draft::ScaleBox {
                concentrator: false,
                scale: scale.clone(),
            },
            Kind::MidiDistributor {
                first,
                last,
                channels,
            } => Draft::MidiSplit {
                first: *first,
                last: *last,
                channels: channels.clone(),
            },
            Kind::OpenBook { instrument } => Draft::Open {
                instrument: instrument.clone(),
            },
            Kind::Script { source } => Draft::Script {
                source: source.clone(),
                error: String::new(),
            },
        };
        self.config = Some(id);
    }

    fn apply_draft(&mut self, id: NodeId) {
        let host = self.host.clone();
        let kind = match &self.draft {
            Draft::None | Draft::Midi => return,
            Draft::Terminal {
                name,
                data,
                entry,
                text,
            } => Kind::Terminal {
                name: name.clone(),
                data: *data,
                entry: *entry,
                text: text.clone(),
            },
            Draft::ScaleBox {
                concentrator: true,
                scale,
            } => Kind::Concentrator {
                scale: scale.clone(),
            },
            Draft::ScaleBox { scale, .. } => Kind::Distributor {
                scale: scale.clone(),
            },
            Draft::MidiSplit {
                first,
                last,
                channels,
            } => Kind::MidiDistributor {
                first: *first,
                last: *last,
                channels: channels.clone(),
            },
            Draft::Open { instrument } => Kind::OpenBook {
                instrument: instrument.clone(),
            },
            Draft::Script { source, .. } => Kind::Script {
                source: source.clone(),
            },
        };
        if let Draft::Script { source, error } = &mut self.draft {
            if let Err(message) = aprint_pipeline::compile_script(source, &host) {
                *error = message;
            } else {
                error.clear();
            }
        }
        self.edit(|snarl| {
            if let Some(node) = snarl.get_node_mut(id) {
                *node = kind;
            }
            prune_pins(snarl, id, &host);
        });
    }

    fn next_place(&mut self) -> egui::Pos2 {
        let origin = self
            .view
            .map(|(rect, transform)| transform.inverse() * rect.center())
            .unwrap_or(egui::Pos2::ZERO);
        let pos = origin + egui::vec2(self.place, self.place);
        self.place += 28.0;
        pos
    }

    fn paint_palette_drag(&self, ctx: &egui::Context, label: &str) {
        let Some(pos) = ctx.pointer_interact_pos() else {
            return;
        };
        egui::Area::new(egui::Id::unique(("aprint-palette-drag", label)))
            .order(egui::Order::Tooltip)
            .fixed_pos(pos + egui::vec2(12.0, 12.0))
            .interactable(false)
            .show(ctx, |ui| {
                ui.label(label);
            });
    }

    fn take_palette_drop(
        &mut self,
        ctx: &egui::Context,
        canvas: egui::Rect,
        transform: egui::emath::TSTransform,
    ) {
        let Some(pos) = ctx.pointer_interact_pos() else {
            return;
        };
        if !canvas.contains(pos) {
            return;
        }
        let Some(block) = egui::DragAndDrop::take_payload::<PaletteBlock>(ctx) else {
            return;
        };
        self.add_node(block.kind.clone(), transform.inverse() * pos);
    }

    fn add_node(&mut self, kind: Kind, pos: egui::Pos2) {
        self.edit(|snarl| {
            snarl.insert_node(pos, kind);
        });
    }

    fn replace_graph(&mut self, graph: Graph) {
        self.push_undo();
        self.snarl = graph_to_snarl(&graph, &self.host);
        self.selected.clear();
        self.previews.clear();
        self.path = None;
    }

    fn remove_selected(&mut self) {
        let ids: Vec<NodeId> = self.selected.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        self.edit(|snarl| {
            for id in ids {
                if snarl.get_node(id).is_some() {
                    snarl.remove_node(id);
                }
            }
        });
        self.selected.clear();
    }

    fn copy(&mut self) {
        let nodes: Vec<ClipNode> = self
            .snarl
            .nodes_pos_ids()
            .filter(|(id, _, _)| self.selected.contains(id))
            .map(|(id, pos, kind)| ClipNode {
                id,
                kind: kind.clone(),
                pos,
            })
            .collect();
        let ids: HashSet<NodeId> = nodes.iter().map(|node| node.id).collect();
        let links = self
            .snarl
            .wires()
            .filter(|(from, to)| ids.contains(&from.node) && ids.contains(&to.node))
            .map(|(from, to)| {
                (
                    from.node,
                    port_name(
                        self.snarl.get_node(from.node),
                        &self.host,
                        Direction::Out,
                        from.output,
                    ),
                    to.node,
                    port_name(
                        self.snarl.get_node(to.node),
                        &self.host,
                        Direction::In,
                        to.input,
                    ),
                )
            })
            .filter_map(|(from, from_port, to, to_port)| Some((from, from_port?, to, to_port?)))
            .collect();
        self.clipboard = Some(Clip { nodes, links });
    }

    fn paste(&mut self) {
        let Some(clip) = self.clipboard.as_ref() else {
            return;
        };
        let nodes = clip
            .nodes
            .iter()
            .map(|node| ClipNode {
                id: node.id,
                kind: node.kind.clone(),
                pos: node.pos + egui::vec2(24.0, 24.0),
            })
            .collect::<Vec<_>>();
        let links = clip.links.clone();
        let host = self.host.clone();
        self.selected.clear();
        self.edit(|snarl| {
            let mut map = HashMap::new();
            for node in nodes {
                let id = snarl.insert_node(node.pos, node.kind);
                map.insert(node.id, id);
            }
            for (from, from_port, to, to_port) in links {
                let _ = connect_pins(snarl, map[&from], &from_port, map[&to], &to_port, &host);
            }
        });
    }

    fn edit(&mut self, body: impl FnOnce(&mut Snarl<Kind>)) {
        self.push_undo();
        body(&mut self.snarl);
    }

    fn push_undo(&mut self) {
        self.push_snapshot(self.snarl.clone());
    }

    fn push_snapshot(&mut self, snapshot: Snarl<Kind>) {
        self.undo.push(snapshot);
        self.redo.clear();
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
    }

    fn layout(&mut self) {
        if self.snarl.nodes_pos_ids().next().is_none() {
            return;
        }
        self.push_undo();
        let placed = layout_positions(&self.snarl, &self.host, self.language);
        for (id, next) in placed {
            if let Some(node) = self.snarl.get_node_info_mut(id) {
                node.pos = next;
            }
        }
    }

    fn undo(&mut self) {
        if let Some(previous) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.snarl, previous));
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.snarl, next));
        }
    }

    fn start_run(&mut self) {
        if self.report_rx.is_some() {
            return;
        }
        let (graph, to_snarl) = snarl_to_graph(&self.snarl, &self.host);
        self.run_ids = to_snarl;
        let host = self.host.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = Arc::clone(&cancel);
        let (tx, rx) = mpsc::channel();
        self.worker = Some(std::thread::spawn(move || {
            let report = aprint_pipeline::run(&graph, &host, &cancel);
            let _ = tx.send(report);
        }));
        self.report_rx = Some(rx);
    }

    fn poll_run(&mut self) {
        let Some(rx) = &self.report_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(report) => {
                self.finish_report(report);
                if let Some(worker) = self.worker.take() {
                    let _ = worker.join();
                }
                self.report_rx = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.report_rx = None;
                self.worker = None;
            }
        }
    }

    fn finish_report(&mut self, report: aprint_pipeline::Report) {
        for line in &report.lines {
            self.console
                .push(ConsoleRow::from_line(self.language, line));
            if let Line::End { seconds } = line {
                self.console.push(ConsoleRow::note(i18n::duration_line(
                    self.language,
                    *seconds,
                )));
            }
        }
        self.previews.clear();
        for (id, preview) in report.previews {
            if let Some(node) = self.run_ids.get(&id) {
                self.previews.insert(*node, preview);
            }
        }
    }

    fn open_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Model", &["model"])
            .pick_file()
        else {
            return;
        };
        if let Err(err) = self.load_path(&path) {
            self.status = err;
        }
    }

    fn save_dialog(&mut self, replacing: bool) {
        let path = if let Some(path) = self.path.clone() {
            path
        } else {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Model", &["model"])
                .save_file()
            else {
                return;
            };
            with_extension(path)
        };
        if path.exists() && !replacing {
            self.confirm = Some(path);
            return;
        }
        self.write_path(&path);
    }

    fn write_path(&mut self, path: &Path) {
        let (graph, _) = snarl_to_graph(&self.snarl, &self.host);
        match write_graph(&graph)
            .and_then(|text| std::fs::write(path, text).map_err(|err| err.to_string()))
        {
            Ok(()) => {
                self.path = Some(path.to_path_buf());
                self.status = i18n::fill(
                    i18n::text(self.language).saved,
                    &[("name", &path.display().to_string())],
                );
            }
            Err(err) => self.status = err,
        }
    }
}

fn palette(text: &i18n::Text) -> Vec<(&'static str, Kind)> {
    vec![
        (text.block_midi, Kind::MidiFile),
        (
            text.block_concentrator,
            Kind::Concentrator {
                scale: String::new(),
            },
        ),
        (
            text.block_distributor,
            Kind::Distributor {
                scale: String::new(),
            },
        ),
        (
            text.block_midi_distributor,
            Kind::MidiDistributor {
                first: 0,
                last: 127,
                channels: String::new(),
            },
        ),
        (
            text.block_open,
            Kind::OpenBook {
                instrument: String::new(),
            },
        ),
        (
            text.block_terminal,
            Kind::Terminal {
                name: String::new(),
                data: DataType::Text,
                entry: true,
                text: String::new(),
            },
        ),
        (
            text.block_script,
            Kind::Script {
                source: String::new(),
            },
        ),
    ]
}

fn snarl_style() -> SnarlStyle {
    let hairline = egui::Stroke::new(1.0, theme::STROKE);
    let mut style = SnarlStyle::new();
    style.collapsible = Some(false);
    style.min_scale = Some(0.25);
    style.max_scale = Some(3.0);
    style.bg_frame = Some(egui::Frame::new().fill(PAPER).stroke(hairline));
    style.bg_pattern = Some(BackgroundPattern::grid(egui::vec2(32.0, 32.0), 0.0));
    style.bg_pattern_stroke = Some(egui::Stroke::new(1.0, GRID));
    style.node_frame = Some(
        egui::Frame::new()
            .fill(theme::WINDOW)
            .stroke(hairline)
            .corner_radius(4)
            .inner_margin(theme::SPACE_SM),
    );
    style.header_frame = Some(
        egui::Frame::new()
            .fill(theme::PANEL)
            .inner_margin(egui::Margin::symmetric(theme::SPACE_SM, theme::SPACE_XS)),
    );
    style.wire_style = Some(WireStyle::Bezier3);
    style.wire_width = Some(1.5);
    style.select_fill = Some(egui::Color32::from_rgba_unmultiplied(
        theme::ACCENT.r(),
        theme::ACCENT.g(),
        theme::ACCENT.b(),
        36,
    ));
    style.select_stoke = Some(egui::Stroke::new(1.0, theme::ACCENT));
    style
}

struct Viewer<'a> {
    host: &'a HostHandle,
    language: Language,
    scheduled: HashSet<NodeId>,
    previews: &'a HashMap<NodeId, String>,
    configure: Option<NodeId>,
    status: Option<String>,
    edited: bool,
    zoom: Option<Zoom>,
    empty: &'static str,
    menu: Vec<(&'static str, Kind)>,
    transform: egui::emath::TSTransform,
}

impl SnarlViewer<Kind> for Viewer<'_> {
    fn title(&mut self, node: &Kind) -> String {
        i18n::block_label(i18n::text(self.language), &node.block_name(self.host))
    }

    fn inputs(&mut self, node: &Kind) -> usize {
        directed(node, self.host, Direction::In).len()
    }

    fn outputs(&mut self, node: &Kind) -> usize {
        directed(node, self.host, Direction::Out).len()
    }

    fn show_input(
        &mut self,
        pin: &InPin,
        ui: &mut egui::Ui,
        snarl: &mut Snarl<Kind>,
    ) -> impl egui_snarl::ui::SnarlPin + 'static {
        self.show_pin(ui, snarl, pin.id.node, Direction::In, pin.id.input, PORT_IN)
    }

    fn show_output(
        &mut self,
        pin: &OutPin,
        ui: &mut egui::Ui,
        snarl: &mut Snarl<Kind>,
    ) -> impl egui_snarl::ui::SnarlPin + 'static {
        self.show_pin(
            ui,
            snarl,
            pin.id.node,
            Direction::Out,
            pin.id.output,
            PORT_OUT,
        )
    }

    fn show_header(
        &mut self,
        node: NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut egui::Ui,
        snarl: &mut Snarl<Kind>,
    ) {
        let Some(kind) = snarl.get_node(node) else {
            return;
        };
        let mut title = self.title(kind);
        if let Some(preview) = self.previews.get(&node) {
            if !preview.is_empty() {
                title.push(' ');
                title.push_str(preview);
            }
        }
        // A selectable label senses drag for text selection and keeps the box
        // from moving. The frame behind the title is what follows the pointer.
        ui.style_mut().interaction.selectable_labels = false;
        let response = ui
            .add(egui::Label::new(egui::RichText::new(title).strong()).sense(egui::Sense::click()));
        if response.double_clicked() {
            self.configure = Some(node);
        }
    }

    fn has_node_style(
        &mut self,
        _node: NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        _snarl: &Snarl<Kind>,
    ) -> bool {
        true
    }

    fn apply_node_style(
        &mut self,
        style: &mut egui::Style,
        _node: NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        _snarl: &Snarl<Kind>,
    ) {
        style.interaction.selectable_labels = false;
    }

    fn has_body(&mut self, node: &Kind) -> bool {
        config_line(node, self.host, self.language).is_some()
    }

    fn show_body(
        &mut self,
        node: NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut egui::Ui,
        snarl: &mut Snarl<Kind>,
    ) {
        let Some(kind) = snarl.get_node(node) else {
            return;
        };
        if let Some(line) = config_line(kind, self.host, self.language) {
            ui.label(egui::RichText::new(line).small().weak());
        }
        let file_book = match kind {
            Kind::Terminal {
                data: DataType::Book,
                entry: true,
                ..
            } => Some(true),
            Kind::Terminal {
                data: DataType::File,
                entry: true,
                ..
            } => Some(false),
            _ => None,
        };
        if let Some(book) = file_book {
            let browse = i18n::text(self.language).browse;
            let label =
                crate::icons::labeled(ui, crate::icons::OPEN, browse, egui::Color32::PLACEHOLDER);
            if ui.button(label).clicked() {
                if let Some(path) = pick_path(book) {
                    if let Some(Kind::Terminal { text, .. }) = snarl.get_node_mut(node) {
                        *text = path;
                        self.edited = true;
                    }
                }
            }
        }
    }

    fn node_frame(
        &mut self,
        mut frame: egui::Frame,
        node: NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        _snarl: &Snarl<Kind>,
    ) -> egui::Frame {
        if !self.scheduled.contains(&node) {
            frame.stroke.color = FADED;
        }
        frame
    }

    fn has_node_menu(&mut self, _node: &Kind) -> bool {
        true
    }

    fn show_node_menu(
        &mut self,
        node: NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut egui::Ui,
        snarl: &mut Snarl<Kind>,
    ) {
        let text = i18n::text(self.language);
        if ui.button(text.config_title).clicked() {
            self.configure = Some(node);
            ui.close();
        }
        if ui.button(text.remove).clicked() {
            snarl.remove_node(node);
            self.edited = true;
            ui.close();
        }
    }

    fn has_graph_menu(&mut self, _pos: egui::Pos2, _snarl: &mut Snarl<Kind>) -> bool {
        true
    }

    fn show_graph_menu(&mut self, pos: egui::Pos2, ui: &mut egui::Ui, snarl: &mut Snarl<Kind>) {
        for (label, kind) in self.menu.clone() {
            if ui.button(label).clicked() {
                snarl.insert_node(pos, kind);
                self.edited = true;
                ui.close();
            }
        }
    }

    fn connect(&mut self, from: &OutPin, to: &InPin, snarl: &mut Snarl<Kind>) {
        let Some(from_kind) = snarl.get_node(from.id.node).cloned() else {
            return;
        };
        let Some(to_kind) = snarl.get_node(to.id.node).cloned() else {
            return;
        };
        let Some(source) = directed(&from_kind, self.host, Direction::Out)
            .into_iter()
            .nth(from.id.output)
        else {
            return;
        };
        let Some(target) = directed(&to_kind, self.host, Direction::In)
            .into_iter()
            .nth(to.id.input)
        else {
            return;
        };
        if from.id.node == to.id.node || !target.ty.accepts(source.ty) {
            self.status = Some(i18n::text(self.language).link_refused.into());
            return;
        }
        if snarl.connect(from.id, to.id) {
            self.edited = true;
        }
    }

    fn disconnect(&mut self, from: &OutPin, to: &InPin, snarl: &mut Snarl<Kind>) {
        if snarl.disconnect(from.id, to.id) {
            self.edited = true;
        }
    }

    fn draw_background(
        &mut self,
        background: Option<&egui_snarl::ui::BackgroundPattern>,
        viewport: &egui::Rect,
        snarl_style: &SnarlStyle,
        style: &egui::Style,
        painter: &egui::Painter,
        snarl: &Snarl<Kind>,
    ) {
        if let Some(background) = background {
            background.draw(viewport, snarl_style, style, painter);
        }
        if snarl.nodes_pos_ids().next().is_none() {
            painter.text(
                viewport.center(),
                egui::Align2::CENTER_CENTER,
                self.empty,
                egui::FontId::proportional(14.0),
                theme::TEXT,
            );
        }
    }

    fn current_transform(
        &mut self,
        to_global: &mut egui::emath::TSTransform,
        _snarl: &mut Snarl<Kind>,
    ) {
        if let Some(zoom) = self.zoom.take() {
            to_global.scaling = match zoom {
                Zoom::In => (to_global.scaling * 1.25).min(3.0),
                Zoom::Out => (to_global.scaling / 1.25).max(0.25),
                Zoom::Actual => 1.0,
            };
        }
        self.transform = *to_global;
    }
}

impl Viewer<'_> {
    fn show_pin(
        &mut self,
        ui: &mut egui::Ui,
        snarl: &Snarl<Kind>,
        node: NodeId,
        direction: Direction,
        index: usize,
        fill: egui::Color32,
    ) -> PinInfo {
        ui.style_mut().interaction.selectable_labels = false;
        let text = i18n::text(self.language);
        if let Some(kind) = snarl.get_node(node) {
            if let Some(port) = directed(kind, self.host, direction).into_iter().nth(index) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
                    ui.label(i18n::port_label(text, &port.label));
                    let ty = ui.label(
                        egui::RichText::new(type_label(text, port.ty))
                            .small()
                            .weak(),
                    );
                    if port.ty == DataType::BookOrHoles {
                        ty.on_hover_text(text.type_book_or_holes_hint);
                    }
                });
            }
        }
        PinInfo::circle()
            .with_fill(fill)
            .with_stroke(egui::Stroke::new(1.0, fill))
    }
}

fn directed(kind: &Kind, host: &HostHandle, direction: Direction) -> Vec<Port> {
    kind.ports(host)
        .unwrap_or_default()
        .into_iter()
        .filter(|port| port.direction == direction)
        .collect()
}

fn port_name(
    kind: Option<&Kind>,
    host: &HostHandle,
    direction: Direction,
    index: usize,
) -> Option<String> {
    directed(kind?, host, direction)
        .into_iter()
        .nth(index)
        .map(|port| port.name)
}

fn connect_pins(
    snarl: &mut Snarl<Kind>,
    from: NodeId,
    from_port: &str,
    to: NodeId,
    to_port: &str,
    host: &HostHandle,
) -> bool {
    if from == to {
        return false;
    }
    let Some(from_kind) = snarl.get_node(from).cloned() else {
        return false;
    };
    let Some(to_kind) = snarl.get_node(to).cloned() else {
        return false;
    };
    let Some(source) = directed(&from_kind, host, Direction::Out)
        .into_iter()
        .find(|port| port.name == from_port)
    else {
        return false;
    };
    let Some(target) = directed(&to_kind, host, Direction::In)
        .into_iter()
        .find(|port| port.name == to_port)
    else {
        return false;
    };
    if !target.ty.accepts(source.ty) {
        return false;
    }
    let Some(output) = directed(&from_kind, host, Direction::Out)
        .iter()
        .position(|port| port.name == from_port)
    else {
        return false;
    };
    let Some(input) = directed(&to_kind, host, Direction::In)
        .iter()
        .position(|port| port.name == to_port)
    else {
        return false;
    };
    snarl.connect(OutPinId { node: from, output }, InPinId { node: to, input })
}

fn prune_pins(snarl: &mut Snarl<Kind>, id: NodeId, host: &HostHandle) {
    let Some(kind) = snarl.get_node(id).cloned() else {
        return;
    };
    let inputs = directed(&kind, host, Direction::In).len();
    let outputs = directed(&kind, host, Direction::Out).len();
    let wires: Vec<_> = snarl.wires().collect();
    for (from, to) in wires {
        if (from.node == id && from.output >= outputs) || (to.node == id && to.input >= inputs) {
            snarl.disconnect(from, to);
        }
    }
}

/// Places blocks left to right by dependency, stacked in each column.
///
/// Column order follows the wires, so a producer sits left of its consumer.
/// Each column starts after the widest block of the previous column, plus a
/// gap for the wires. Width follows the pin labels, including the long input
/// labels on a concentrator and the note labels on a MIDI distributor.
fn layout_positions(
    snarl: &Snarl<Kind>,
    host: &HostHandle,
    language: Language,
) -> HashMap<NodeId, egui::Pos2> {
    let ids: Vec<NodeId> = snarl.nodes_pos_ids().map(|(id, _, _)| id).collect();
    if ids.is_empty() {
        return HashMap::new();
    }
    let mut incoming: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    let mut outgoing: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    for id in &ids {
        incoming.entry(*id).or_default();
        outgoing.entry(*id).or_default();
    }
    for (from, to) in snarl.wires() {
        outgoing.entry(from.node).or_default().push(to.node);
        incoming.entry(to.node).or_default().push(from.node);
    }

    let mut depth: HashMap<NodeId, usize> = ids.iter().map(|id| (*id, 0)).collect();
    for _ in 0..ids.len() {
        let mut changed = false;
        for id in &ids {
            let next = incoming
                .get(id)
                .into_iter()
                .flatten()
                .map(|pred| depth.get(pred).copied().unwrap_or(0) + 1)
                .max()
                .unwrap_or(0);
            if depth.get(id).copied().unwrap_or(0) != next {
                depth.insert(*id, next);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let mut columns: HashMap<usize, Vec<NodeId>> = HashMap::new();
    for id in &ids {
        columns
            .entry(depth.get(id).copied().unwrap_or(0))
            .or_default()
            .push(*id);
    }
    let mut ranks: Vec<usize> = columns.keys().copied().collect();
    ranks.sort_unstable();
    for column in columns.values_mut() {
        column.sort_by_key(|id| id.0);
    }
    for _ in 0..4 {
        for rank in &ranks {
            let mut column = columns.get(rank).cloned().unwrap_or_default();
            order_column(&mut column, &incoming, &columns);
            columns.insert(*rank, column);
        }
        for rank in ranks.iter().rev() {
            let mut column = columns.get(rank).cloned().unwrap_or_default();
            order_column(&mut column, &outgoing, &columns);
            columns.insert(*rank, column);
        }
    }

    const ORIGIN_X: f32 = 40.0;
    const ORIGIN_Y: f32 = 40.0;
    const WIRE_GAP: f32 = 96.0;
    const ROW_GAP: f32 = 24.0;
    let mut placed = HashMap::new();
    let mut x = ORIGIN_X;
    for rank in &ranks {
        let mut y = ORIGIN_Y;
        let mut column_width = 0.0_f32;
        for id in columns.get(rank).into_iter().flatten() {
            placed.insert(*id, egui::pos2(x, y));
            column_width = column_width.max(node_width(snarl, host, language, *id));
            y += node_height(snarl, host, *id) + ROW_GAP;
        }
        x += column_width + WIRE_GAP;
    }
    placed
}

fn order_column(
    column: &mut [NodeId],
    neighbors: &HashMap<NodeId, Vec<NodeId>>,
    columns: &HashMap<usize, Vec<NodeId>>,
) {
    let mut index = HashMap::new();
    for nodes in columns.values() {
        for (rank, id) in nodes.iter().enumerate() {
            index.insert(*id, rank as f32);
        }
    }
    column.sort_by(|left, right| {
        let left_score = barycenter(*left, neighbors, &index);
        let right_score = barycenter(*right, neighbors, &index);
        left_score
            .partial_cmp(&right_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.0.cmp(&right.0))
    });
}

fn barycenter(
    id: NodeId,
    neighbors: &HashMap<NodeId, Vec<NodeId>>,
    index: &HashMap<NodeId, f32>,
) -> f32 {
    let Some(linked) = neighbors.get(&id) else {
        return index.get(&id).copied().unwrap_or(0.0);
    };
    if linked.is_empty() {
        return index.get(&id).copied().unwrap_or(0.0);
    }
    let mut sum = 0.0;
    let mut count = 0.0;
    for neighbor in linked {
        if let Some(rank) = index.get(neighbor) {
            sum += *rank;
            count += 1.0;
        }
    }
    if count == 0.0 {
        index.get(&id).copied().unwrap_or(0.0)
    } else {
        sum / count
    }
}

fn node_width(snarl: &Snarl<Kind>, host: &HostHandle, language: Language, id: NodeId) -> f32 {
    let Some(kind) = snarl.get_node(id) else {
        return 180.0;
    };
    let text = i18n::text(language);
    let title = i18n::block_label(text, &kind.block_name(host));
    let body = config_line(kind, host, language).unwrap_or_default();
    let pin_width = |direction: Direction| {
        directed(kind, host, direction)
            .iter()
            .map(|port| {
                28.0 + text_width(&i18n::port_label(text, &port.label))
                    + text_width(type_label(text, port.ty))
            })
            .fold(0.0_f32, f32::max)
    };
    let pins = pin_width(Direction::In) + pin_width(Direction::Out) + 24.0;
    let content = text_width(&title).max(text_width(&body)).max(pins);
    content + 32.0
}

fn text_width(text: &str) -> f32 {
    text.chars().count() as f32 * 8.0
}

fn node_height(snarl: &Snarl<Kind>, host: &HostHandle, id: NodeId) -> f32 {
    let Some(kind) = snarl.get_node(id) else {
        return 72.0;
    };
    let inputs = directed(kind, host, Direction::In).len();
    let outputs = directed(kind, host, Direction::Out).len();
    let pins = inputs.max(outputs).max(1) as f32;
    let body = if config_line(kind, host, Language::English).is_some() {
        22.0
    } else {
        0.0
    };
    52.0 + pins * 26.0 + body
}

fn positions(snarl: &Snarl<Kind>) -> Vec<(usize, egui::Pos2)> {
    snarl
        .nodes_pos_ids()
        .map(|(id, pos, _)| (id.0, pos))
        .collect()
}

fn graph_to_snarl(graph: &Graph, host: &HostHandle) -> Snarl<Kind> {
    let mut snarl = Snarl::new();
    let mut ids = HashMap::new();
    for node in graph.nodes() {
        let id = snarl.insert_node(egui::pos2(node.x, node.y), node.kind.clone());
        ids.insert(node.id, id);
    }
    for link in graph.links() {
        let Some(&from) = ids.get(&link.from_node) else {
            continue;
        };
        let Some(&to) = ids.get(&link.to_node) else {
            continue;
        };
        let _ = connect_pins(&mut snarl, from, &link.from_port, to, &link.to_port, host);
    }
    snarl
}

fn snarl_to_graph(snarl: &Snarl<Kind>, host: &HostHandle) -> (Graph, HashMap<u64, NodeId>) {
    let mut graph = Graph::default();
    let mut to_snarl = HashMap::new();
    let mut to_graph = HashMap::new();
    for (id, pos, kind) in snarl.nodes_pos_ids() {
        let graph_id = graph.add_node(kind.clone(), pos.x, pos.y);
        to_snarl.insert(graph_id, id);
        to_graph.insert(id, graph_id);
    }
    for (from, to) in snarl.wires() {
        let Some(&from_id) = to_graph.get(&from.node) else {
            continue;
        };
        let Some(&to_id) = to_graph.get(&to.node) else {
            continue;
        };
        let Some(from_port) =
            port_name(snarl.get_node(from.node), host, Direction::Out, from.output)
        else {
            continue;
        };
        let Some(to_port) = port_name(snarl.get_node(to.node), host, Direction::In, to.input)
        else {
            continue;
        };
        let _ = connect(&mut graph, from_id, &from_port, to_id, &to_port, host);
    }
    (graph, to_snarl)
}

/// Text inside a box that comes from its saved configuration.
///
/// A missing choice says so. A script that compiles has nothing extra here:
/// its ports are the configuration. The last run's preview is not part of this
/// line.
fn config_line(kind: &Kind, host: &HostHandle, language: Language) -> Option<String> {
    let text = i18n::text(language);
    match kind {
        Kind::MidiFile => None,
        Kind::Concentrator { scale } | Kind::Distributor { scale } => {
            Some(shown_name(scale, text.not_set))
        }
        Kind::OpenBook { instrument } => Some(shown_name(instrument, text.not_set)),
        Kind::MidiDistributor {
            first,
            last,
            channels,
        } => {
            let start = aprint_kernel::midi_label(i32::from(*first));
            let end = aprint_kernel::midi_label(i32::from(*last));
            let range = format!("{start}({first})–{end}({last})");
            Some(if channels.trim().is_empty() {
                range
            } else {
                format!("{range} · {channels}")
            })
        }
        Kind::Terminal {
            data,
            entry,
            text: value,
            ..
        } => {
            let ty = type_label(text, *data);
            let role = if *entry { text.entry } else { text.value };
            Some(if value.is_empty() {
                format!("{ty} · {role}")
            } else {
                format!("{ty} · {value}")
            })
        }
        Kind::Script { source } => aprint_pipeline::compile_script(source, host)
            .err()
            .filter(|error| !error.is_empty()),
    }
}

fn shown_name(name: &str, empty: &str) -> String {
    if name.trim().is_empty() {
        empty.to_string()
    } else {
        name.to_string()
    }
}

fn type_label(text: &i18n::Text, data: DataType) -> &'static str {
    match data {
        DataType::Text => text.type_text,
        DataType::Integer => text.type_integer,
        DataType::Decimal => text.type_decimal,
        DataType::Bool => text.type_bool,
        DataType::Scale => text.type_scale,
        DataType::Book => text.type_book,
        DataType::BookOrHoles => text.type_book_or_holes,
        DataType::File => text.type_file,
        DataType::Holes => text.type_holes,
        DataType::Midi => text.type_midi,
    }
}

fn file_path_field(ui: &mut egui::Ui, value: &mut String, browse: &str, book: bool) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(width, ui.spacing().interact_size.y),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            let label =
                crate::icons::labeled(ui, crate::icons::OPEN, browse, egui::Color32::PLACEHOLDER);
            if ui.button(label).clicked() {
                if let Some(path) = pick_path(book) {
                    *value = path;
                }
            }
            ui.add(egui::TextEdit::singleline(value).desired_width(ui.available_width()));
        },
    );
}

/// Opens a file dialog for a terminal path. Book inputs list `.book` files.
/// Other file inputs list MIDI and KAR first, then books.
fn pick_path(book: bool) -> Option<String> {
    let mut dialog = rfd::FileDialog::new();
    if book {
        dialog = dialog.add_filter("Book", &["book"]);
    } else {
        dialog = dialog
            .add_filter("MIDI", &["mid", "midi", "kar"])
            .add_filter("Book", &["book"]);
    }
    dialog.pick_file().map(|path| full_path(&path))
}

/// The path a file dialog returns, as an absolute path.
fn full_path(path: &Path) -> String {
    let absolute = path
        .canonicalize()
        .unwrap_or_else(|_| std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()));
    absolute.display().to_string()
}

fn labeled(ui: &mut egui::Ui, label: &str, body: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
        ui.label(label);
        body(ui);
    });
}

fn name_combo(ui: &mut egui::Ui, salt: &str, current: &mut String, names: &[String], empty: &str) {
    let shown = if current.is_empty() {
        empty
    } else {
        current.as_str()
    };
    egui::ComboBox::from_id_salt(salt)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            if ui.selectable_label(current.is_empty(), empty).clicked() {
                current.clear();
            }
            for name in names {
                ui.selectable_value(current, name.clone(), name);
            }
        });
}

fn type_combo(ui: &mut egui::Ui, data: &mut DataType, text: &i18n::Text) {
    let types = [
        (DataType::Text, text.type_text),
        (DataType::Integer, text.type_integer),
        (DataType::Decimal, text.type_decimal),
        (DataType::Bool, text.type_bool),
        (DataType::Scale, text.type_scale),
        (DataType::Book, text.type_book),
        (DataType::File, text.type_file),
        (DataType::Holes, text.type_holes),
        (DataType::Midi, text.type_midi),
    ];
    let shown = types
        .iter()
        .find(|(ty, _)| ty == data)
        .map(|(_, label)| *label)
        .unwrap_or(text.type_text);
    egui::ComboBox::from_id_salt("model-type")
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (ty, label) in types {
                ui.selectable_value(data, ty, label);
            }
        });
}

fn window_id(salt: &str, id: u64) -> egui::Id {
    egui::Id::unique((salt, id))
}

fn with_extension(path: PathBuf) -> PathBuf {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("model") => path,
        _ => path.with_extension("model"),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        config_line, full_path, graph_to_snarl, node_width, positions, snarl_to_graph, ModelEditor,
    };
    use crate::i18n::Language;
    use aprint_pipeline::{book_change, connect, share, DataType, FolderHost, Graph, Kind};
    use eframe::egui;

    #[test]
    fn a_chosen_file_is_stored_as_its_full_path() {
        let path =
            std::env::temp_dir().join(format!("aprint-model-path-{}.txt", std::process::id()));
        std::fs::write(&path, b"x").unwrap();
        let shown = full_path(&path);
        let _ = std::fs::remove_file(&path);
        assert!(
            shown.starts_with('/'),
            "expected an absolute path, got {shown}"
        );
        assert!(shown.ends_with(path.file_name().and_then(|name| name.to_str()).unwrap()));
    }

    #[test]
    fn layout_places_a_producer_left_of_its_consumer() {
        let host = share(FolderHost::default());
        let mut editor = ModelEditor::new(host.clone());
        editor.replace_graph(aprint_pipeline::midi_load());
        editor.layout();
        let snarl = &editor.snarl;
        let (graph, to_snarl) = snarl_to_graph(snarl, &host);
        let pos = |graph_id: u64| {
            let id = to_snarl[&graph_id];
            snarl.get_node_info(id).expect("node").pos
        };
        let entry = graph.nodes()[0].id;
        let reader = graph.nodes()[1].id;
        let distributor = graph.nodes()[2].id;
        let concentrator = graph.nodes()[3].id;
        let open = graph.nodes()[4].id;
        assert!(pos(entry).x < pos(reader).x);
        assert!(pos(reader).x < pos(distributor).x);
        assert!(pos(concentrator).x < pos(open).x);
        assert!(
            (pos(entry).y - pos(reader).y).abs() > 1.0
                || (pos(concentrator).y - pos(entry).y).abs() > 1.0,
            "the two chains should not sit on one point"
        );
    }

    #[test]
    fn layout_leaves_room_for_distributor_and_concentrator_pins() {
        let host = share(FolderHost::new(Some(
            aprint_repository::repository_data_dir(),
        )));
        let mut editor = ModelEditor::new(host.clone());
        let mut graph = Graph::default();
        let distributor = graph.add_node(
            Kind::MidiDistributor {
                first: 35,
                last: 89,
                channels: String::new(),
            },
            0.0,
            0.0,
        );
        let concentrator = graph.add_node(
            Kind::Concentrator {
                scale: "52 Limonaire".into(),
            },
            0.0,
            0.0,
        );
        connect(&mut graph, distributor, "72", concentrator, "18", &host).expect("wire");
        editor.replace_graph(graph);
        editor.layout();
        let (laid, to_snarl) = snarl_to_graph(&editor.snarl, &host);
        let pos = |graph_id: u64| {
            let id = to_snarl[&graph_id];
            editor.snarl.get_node_info(id).expect("node").pos
        };
        let distributor_id = laid.nodes()[0].id;
        let concentrator_id = laid.nodes()[1].id;
        let distributor_node = to_snarl[&distributor_id];
        let width = node_width(&editor.snarl, &host, Language::French, distributor_node);
        assert!(
            pos(concentrator_id).x >= pos(distributor_id).x + width + 48.0,
            "concentrator x {} overlaps distributor x {} width {width}",
            pos(concentrator_id).x,
            pos(distributor_id).x
        );
    }

    #[test]
    fn a_model_survives_the_graph_widget_and_the_file_graph() {
        let host = share(FolderHost::default());
        let graph = book_change();
        let snarl = graph_to_snarl(&graph, &host);
        let (back, _) = snarl_to_graph(&snarl, &host);
        assert_eq!(back.nodes().len(), graph.nodes().len());
        assert_eq!(back.links().len(), graph.links().len());
    }

    #[test]
    fn the_block_body_follows_the_saved_configuration() {
        let host = share(FolderHost::default());
        assert_eq!(
            config_line(
                &Kind::Concentrator {
                    scale: "29 notes".into(),
                },
                &host,
                Language::English,
            )
            .as_deref(),
            Some("29 notes")
        );
        assert_eq!(
            config_line(
                &Kind::OpenBook {
                    instrument: String::new(),
                },
                &host,
                Language::English,
            )
            .as_deref(),
            Some("Not set")
        );
        assert_eq!(
            config_line(
                &Kind::Terminal {
                    name: "Out".into(),
                    data: DataType::Text,
                    entry: false,
                    text: String::new(),
                },
                &host,
                Language::English,
            )
            .as_deref(),
            Some("Text · Value")
        );
        assert!(config_line(
            &Kind::Script {
                source: "this is not lua".into(),
            },
            &host,
            Language::English,
        )
        .is_some());
    }

    #[test]
    fn dragging_a_block_moves_it() {
        let ctx = egui::Context::default();
        let mut editor = ModelEditor::new(share(FolderHost::default()));
        editor.add_node(Kind::MidiFile, egui::pos2(160.0, 120.0));
        for _ in 0..4 {
            paint(&ctx, &mut editor, Vec::new());
        }
        let start = positions(&editor.snarl)[0].1;
        let (canvas, transform) = editor.view.unwrap();
        let screen = transform * (start + egui::vec2(24.0, 8.0));
        let press = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        paint(&ctx, &mut editor, vec![egui::Event::PointerMoved(screen)]);
        paint(&ctx, &mut editor, vec![press(screen, true)]);
        let step = screen + egui::vec2(24.0, 0.0);
        let moved = screen + egui::vec2(64.0, 0.0);
        paint(&ctx, &mut editor, vec![egui::Event::PointerMoved(step)]);
        paint(&ctx, &mut editor, vec![egui::Event::PointerMoved(moved)]);
        let end = positions(&editor.snarl)[0].1;
        assert!(
            (end.x - start.x).abs() > 8.0,
            "block stayed at {start:?}, canvas {canvas:?}, scale {} translation {:?}, press {screen:?}, end {end:?}",
            transform.scaling,
            transform.translation
        );
    }

    #[test]
    fn a_run_prints_in_the_console_and_the_console_stays_in_view() {
        let ctx = egui::Context::default();
        let mut editor = ModelEditor::new(share(FolderHost::default()));
        editor.add_node(
            Kind::OpenBook {
                instrument: String::new(),
            },
            egui::pos2(80.0, 80.0),
        );
        let height = 640.0;
        let mut used = egui::Rect::NOTHING;
        for _ in 0..2 {
            used = paint_bounded(&ctx, &mut editor, 1000.0, height);
        }
        assert!(
            used.height() <= height + 1.0,
            "the editor grew past the window: {used:?}"
        );
        editor.start_run();
        for _ in 0..40 {
            used = paint_bounded(&ctx, &mut editor, 1000.0, height);
            if editor.report_rx.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(editor.report_rx.is_none(), "the run never reported back");
        assert!(
            editor
                .console
                .iter()
                .any(|row| row.error && row.text.contains("ERROR IN Model")),
            "console was {:?}",
            editor
                .console
                .iter()
                .map(|row| row.text.as_str())
                .collect::<Vec<_>>()
        );
        assert!(
            used.height() <= height + 1.0,
            "the report pushed the console out of view: {used:?}"
        );
    }

    fn paint(ctx: &egui::Context, editor: &mut ModelEditor, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        ctx.run_pass(input, |ctx| {
            egui::Area::new(egui::Id::unique("model-editor-drag-test"))
                .fixed_pos(egui::Pos2::ZERO)
                .default_size(egui::vec2(1000.0, 800.0))
                .show(ctx, |ui| {
                    ui.set_width(1000.0);
                    ui.set_min_height(800.0);
                    editor.ui(ui);
                });
        })
        .drop_without_applying_deltas();
    }

    fn paint_bounded(
        ctx: &egui::Context,
        editor: &mut ModelEditor,
        width: f32,
        height: f32,
    ) -> egui::Rect {
        let mut used = egui::Rect::NOTHING;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, height),
            )),
            ..Default::default()
        };
        ctx.run_pass(input, |ctx| {
            egui::Area::new(egui::Id::unique("model-editor-console-test"))
                .fixed_pos(egui::Pos2::ZERO)
                .show(ctx, |ui| {
                    ui.set_width(width);
                    ui.set_max_height(height);
                    editor.ui(ui);
                    used = ui.min_rect();
                });
        })
        .drop_without_applying_deltas();
        used
    }
}
