//! Book-script dock.
//!
//! The source is edited here. Check asks Lua to compile it and shows the line
//! when that fails. Run copies the open book to a worker. Stop and a five
//! second budget abort that worker. The studio applies one undo after a
//! successful run.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::Duration;

use aprint_kernel::{Book, Hole, HoleId, Scale};
use aprint_pipeline::{
    check_book_script, run_book_script_limited, share, BookEffect, BookRun, BookScriptLimit,
    ParamKind, ParamValue, PipelineHost, ScriptParam, ScriptReport, SessionBinding,
};
use aprint_repository::Library;
use eframe::egui;

use crate::theme;

const TEMPLATE: &str = "\
function run(book, parameters)
    print(book:title(), book:hole_count())
end
";

struct Field {
    name: String,
    label: String,
    kind: ParamKind,
    text: String,
    flag: bool,
    instrument: String,
}

struct Job {
    cancel: Arc<AtomicBool>,
    rx: Receiver<Result<WorkerDone, String>>,
    document: Option<usize>,
    selection: Vec<HoleId>,
}

struct WorkerDone {
    run: BookRun,
    opened: Vec<(Book, String)>,
}

/// What the dock asks the studio to do after this frame.
pub struct ScriptOutcome {
    pub effect: BookEffect,
    pub opened: Vec<(Book, String)>,
    pub status: String,
    pub document: Option<usize>,
    pub selection: Vec<HoleId>,
    pub apply: bool,
}

impl ScriptOutcome {
    fn none() -> Self {
        Self {
            effect: BookEffect::None,
            opened: Vec::new(),
            status: String::new(),
            document: None,
            selection: Vec::new(),
            apply: false,
        }
    }
}

/// The open book and repository the dock reads. The dock does not apply edits.
pub struct ScriptInput<'a> {
    pub library: Option<&'a Library>,
    pub book: Option<&'a Book>,
    pub selection: &'a [Hole],
    pub selected_ids: &'a [HoleId],
    pub instrument: Option<&'a str>,
    pub scales: &'a [Scale],
    pub instruments: &'a [(String, Scale)],
    pub document: Option<usize>,
}

pub struct ScriptDesk {
    open: bool,
    name: String,
    source: String,
    loaded: Option<String>,
    title: String,
    fields: Vec<Field>,
    error: String,
    notice: String,
    output: String,
    confirm_delete: bool,
    confirm_overwrite: bool,
    confirm_rename: bool,
    /// A script is chosen. Until then the dock shows the list and New.
    editing: bool,
    /// The source editor is open. A chosen script starts with it closed, so Run is the action.
    show_source: bool,
    /// Narrows the script list. Empty shows every name.
    query: String,
    job: Option<Job>,
}

impl ScriptDesk {
    pub fn new() -> Self {
        Self {
            open: false,
            name: String::new(),
            source: String::new(),
            loaded: None,
            title: String::new(),
            fields: Vec::new(),
            error: String::new(),
            notice: String::new(),
            output: String::new(),
            confirm_delete: false,
            confirm_overwrite: false,
            confirm_rename: false,
            editing: false,
            show_source: false,
            query: String::new(),
            job: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The source editor is on screen, so the dock needs room for more than a few lines.
    pub fn shows_source(&self) -> bool {
        self.open && self.editing && self.show_source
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
        if let Some(job) = self.job.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, input: &ScriptInput<'_>) -> ScriptOutcome {
        let mut outcome = ScriptOutcome::none();
        self.poll(&mut outcome);
        if !self.open {
            return outcome;
        }
        let text = crate::i18n::t();
        ui.horizontal(|ui| {
            ui.strong(text.tools_scripts);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(text.script_close).clicked() {
                    self.close();
                }
            });
        });
        if !self.open {
            return outcome;
        }
        let names = instrument_names(input.instruments);
        ui.horizontal_top(|ui| {
            let height = ui.available_height();
            ui.allocate_ui_with_layout(
                egui::vec2(240.0, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| self.files(ui, input, &names, &mut outcome),
            );
            ui.add_space(f32::from(theme::SPACE_LG));
            ui.vertical(|ui| {
                ui.set_min_width(ui.available_width());
                if self.editing {
                    self.editor(ui, input, &names, &mut outcome);
                } else {
                    crate::editor_ui::hint_line(ui, text.script_pick);
                }
            });
        });
        if self.job.is_some() {
            ui.ctx().request_repaint();
        }
        outcome
    }

    fn poll(&mut self, outcome: &mut ScriptOutcome) {
        let Some(job) = self.job.take() else {
            return;
        };
        match job.rx.try_recv() {
            Ok(Ok(done)) => {
                self.output = done.run.printed.join("\n");
                self.error.clear();
                self.notice.clear();
                outcome.effect = done.run.effect;
                outcome.opened = done.opened;
                outcome.document = job.document;
                outcome.selection = job.selection;
                outcome.apply = true;
                if matches!(outcome.effect, BookEffect::None) {
                    outcome.status = crate::i18n::t().script_ran.into();
                }
            }
            Ok(Err(err)) => {
                self.output.clear();
                self.notice.clear();
                self.error = run_error(&err);
            }
            Err(mpsc::TryRecvError::Empty) => self.job = Some(job),
            Err(mpsc::TryRecvError::Disconnected) => {
                self.error = run_error("the script stopped before it returned");
            }
        }
    }

    fn files(
        &mut self,
        ui: &mut egui::Ui,
        input: &ScriptInput<'_>,
        instruments: &[String],
        outcome: &mut ScriptOutcome,
    ) {
        let running = self.job.is_some();
        if input.library.is_none() {
            crate::editor_ui::hint_line(ui, crate::i18n::t().script_open_folder);
        }
        self.script_list(ui, input, instruments, outcome, running);
    }

    fn script_list(
        &mut self,
        ui: &mut egui::Ui,
        input: &ScriptInput<'_>,
        instruments: &[String],
        outcome: &mut ScriptOutcome,
        running: bool,
    ) {
        let text = crate::i18n::t();
        let Some(library) = input.library else {
            self.new_button(ui, instruments, running);
            return;
        };
        let listed = match library.book_scripts() {
            Ok(names) => names,
            Err(err) => {
                crate::editor_ui::error_banner(
                    ui,
                    &crate::i18n::fill(text.script_list_failed, &[("err", &err.to_string())]),
                );
                self.new_button(ui, instruments, running);
                return;
            }
        };
        if !listed.is_empty() {
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text(text.script_find)
                    .desired_width(f32::INFINITY)
                    .interactive(!running),
            );
            let query = self.query.trim().to_lowercase();
            let shown: Vec<&String> = if query.is_empty() {
                listed.iter().collect()
            } else {
                listed
                    .iter()
                    .filter(|name| name.to_lowercase().contains(&query))
                    .collect()
            };
            if shown.is_empty() {
                crate::editor_ui::hint_line(ui, text.script_find_none);
            } else {
                let reserve = if self.loaded.is_some() { 96.0 } else { 40.0 };
                let height = ui.spacing().interact_size.y;
                egui::ScrollArea::vertical()
                    .id_salt("script-files")
                    .max_height((ui.available_height() - reserve).max(height))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for name in shown {
                            let selected = self.loaded.as_deref() == Some(name.as_str());
                            let width = ui.available_width();
                            let mut picked = false;
                            ui.add_enabled_ui(!running, |ui| {
                                if ui
                                    .add_sized(
                                        [width, height],
                                        egui::Button::new(name).selected(selected),
                                    )
                                    .clicked()
                                {
                                    picked = true;
                                }
                            });
                            if picked {
                                self.load(library, name, instruments);
                            }
                        }
                    });
            }
        }
        self.new_button(ui, instruments, running);
        if self.loaded.is_some() {
            ui.add_space(f32::from(theme::SPACE_LG));
            if self.confirm_delete {
                ui.label(text.script_delete_confirm);
            }
            if !running && crate::editor_ui::danger_button(ui, text.script_delete).clicked() {
                if self.confirm_delete {
                    self.delete(library, outcome);
                } else {
                    self.confirm_delete = true;
                }
            }
        }
    }

    fn new_button(&mut self, ui: &mut egui::Ui, instruments: &[String], running: bool) {
        let text = crate::i18n::t();
        let clicked = if self.editing {
            ui.add_enabled(!running, egui::Button::new(text.script_new))
                .clicked()
        } else {
            crate::editor_ui::primary_button(ui, !running, text.script_new).clicked()
        };
        if clicked {
            self.fresh(instruments);
        }
    }

    fn editor(
        &mut self,
        ui: &mut egui::Ui,
        input: &ScriptInput<'_>,
        instruments: &[String],
        outcome: &mut ScriptOutcome,
    ) {
        let text = crate::i18n::t();
        let heading = {
            let trimmed = self.name.trim();
            if trimmed.is_empty() {
                text.tools_scripts.to_string()
            } else {
                trimmed.to_string()
            }
        };
        crate::editor_ui::section(ui, &heading, text.script_run_hint, |ui| {
            self.script_editor(ui, input, instruments, outcome);
        });
    }

    fn script_editor(
        &mut self,
        ui: &mut egui::Ui,
        input: &ScriptInput<'_>,
        instruments: &[String],
        outcome: &mut ScriptOutcome,
    ) {
        let text = crate::i18n::t();
        let running = self.job.is_some();
        self.name_row(ui, input, outcome, running);
        if !self.show_source {
            for field in &mut self.fields {
                field_ui(ui, field, instruments, !running);
            }
            if !self.fields.is_empty() {
                ui.add_space(f32::from(theme::SPACE_MD));
            }
            self.action_row(ui, input, instruments, outcome, false);
            self.output_block(ui);
            return;
        }
        let editor_h = (ui.available_height() - 72.0).max(220.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = f32::from(theme::SPACE_XS);
            ui.label(text.script_source);
            egui::ScrollArea::both()
                .id_salt("book-script-source")
                .max_height(editor_h)
                .min_scrolled_height(editor_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let response = ui.add(
                        egui::TextEdit::multiline(&mut self.source)
                            .code_editor()
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(20)
                            .desired_width(f32::INFINITY)
                            .min_size(egui::vec2(ui.available_width(), editor_h))
                            .interactive(!running),
                    );
                    if response.lost_focus() && !running {
                        self.check(instruments);
                    }
                });
        });
        for field in &mut self.fields {
            field_ui(ui, field, instruments, !running);
        }
        ui.add_space(f32::from(theme::SPACE_MD));
        self.action_row(ui, input, instruments, outcome, true);
        self.output_block(ui);
    }

    fn name_row(
        &mut self,
        ui: &mut egui::Ui,
        input: &ScriptInput<'_>,
        outcome: &mut ScriptOutcome,
        running: bool,
    ) {
        let text = crate::i18n::t();
        if self.confirm_rename {
            ui.label(crate::i18n::fill(
                text.script_rename_overwrite,
                &[("name", self.name.trim())],
            ));
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
            ui.label(text.script_name);
            let previous = self.name.clone();
            ui.add(
                egui::TextEdit::singleline(&mut self.name)
                    .desired_width(160.0)
                    .interactive(!running),
            );
            if self.name != previous {
                self.confirm_delete = false;
                self.confirm_overwrite = false;
                self.confirm_rename = false;
            }
            let can_rename = input.library.is_some()
                && self
                    .loaded
                    .as_deref()
                    .is_some_and(|loaded| self.name.trim() != loaded);
            let mut rename = ui.add_enabled(
                !running && can_rename,
                egui::Button::new(text.script_rename),
            );
            if self.loaded.is_none() {
                rename = rename.on_disabled_hover_text(text.script_rename_hint);
            } else if input.library.is_none() {
                rename = rename.on_disabled_hover_text(text.script_open_folder);
            } else if !can_rename {
                rename = rename.on_disabled_hover_text(text.script_rename_hint);
            }
            if rename.clicked() {
                if let Some(library) = input.library {
                    self.rename(library, outcome);
                }
            }
        });
        ui.add_space(f32::from(theme::SPACE_SM));
    }

    fn action_row(
        &mut self,
        ui: &mut egui::Ui,
        input: &ScriptInput<'_>,
        instruments: &[String],
        outcome: &mut ScriptOutcome,
        source_tools: bool,
    ) {
        let text = crate::i18n::t();
        let running = self.job.is_some();
        if source_tools && self.confirm_overwrite {
            ui.label(crate::i18n::fill(
                text.script_overwrite_ask,
                &[("name", self.name.trim())],
            ));
        }
        ui.horizontal(|ui| {
            if running {
                if crate::editor_ui::primary_button(ui, true, text.stop).clicked() {
                    if let Some(job) = &self.job {
                        job.cancel.store(true, Ordering::Relaxed);
                    }
                }
                ui.add_enabled(false, egui::Button::new(text.script_run));
            } else {
                let mut run =
                    crate::editor_ui::primary_button(ui, input.book.is_some(), text.script_run);
                if input.book.is_none() {
                    run = run.on_disabled_hover_text(text.open_book_first);
                }
                if run.clicked() {
                    self.start(input, instruments, outcome);
                }
            }
            let edit_label = if self.show_source {
                text.script_hide_source
            } else {
                text.script_edit
            };
            if ui
                .add_enabled(!running, egui::Button::new(edit_label))
                .clicked()
            {
                self.show_source = !self.show_source;
            }
            if source_tools {
                if ui
                    .add_enabled(!running, egui::Button::new(text.script_check))
                    .clicked()
                {
                    self.check(instruments);
                }
                let mut save = ui.add_enabled(
                    !running && input.library.is_some(),
                    egui::Button::new(text.file_save),
                );
                if input.library.is_none() {
                    save = save.on_disabled_hover_text(text.script_open_folder);
                }
                if save.clicked() {
                    if let Some(library) = input.library {
                        self.save(library, outcome);
                    }
                }
            }
        });
    }

    fn output_block(&self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        let show_output =
            !self.output.is_empty() || !self.error.is_empty() || !self.notice.is_empty();
        if !show_output {
            return;
        }
        ui.add_space(f32::from(theme::SPACE_LG));
        ui.strong(text.script_output);
        if !self.output.is_empty() {
            ui.label(egui::RichText::new(&self.output).monospace());
        }
        if !self.error.is_empty() {
            crate::editor_ui::error_banner(ui, &self.error);
        } else if !self.notice.is_empty() {
            crate::editor_ui::hint_line(ui, &self.notice);
        }
    }

    fn fresh(&mut self, instruments: &[String]) {
        self.name = crate::i18n::t().script_new_name.into();
        self.source = TEMPLATE.into();
        self.loaded = None;
        self.title.clear();
        self.fields.clear();
        self.error.clear();
        self.notice.clear();
        self.output.clear();
        self.confirm_delete = false;
        self.confirm_overwrite = false;
        self.confirm_rename = false;
        self.editing = true;
        self.show_source = true;
        self.check(instruments);
    }

    fn load(&mut self, library: &Library, name: &str, instruments: &[String]) {
        match library.read_book_script(name) {
            Ok(source) => {
                self.source = source;
                self.name = name.to_string();
                self.loaded = Some(name.to_string());
                self.output.clear();
                self.notice.clear();
                self.confirm_delete = false;
                self.confirm_overwrite = false;
                self.confirm_rename = false;
                self.editing = true;
                self.show_source = false;
                self.check(instruments);
                self.notice.clear();
            }
            Err(err) => {
                self.error = crate::i18n::fill(
                    crate::i18n::t().script_read_failed,
                    &[("err", &err.to_string())],
                );
            }
        }
    }

    fn check(&mut self, instruments: &[String]) {
        match check_book_script(&self.source) {
            Ok(report) => {
                self.adopt(&report, instruments);
                self.error.clear();
                self.notice = crate::i18n::t().script_compiled.into();
            }
            Err(err) => {
                self.notice.clear();
                self.output.clear();
                self.error =
                    crate::i18n::fill(crate::i18n::t().script_compile_failed, &[("err", &err)]);
            }
        }
    }

    fn start(
        &mut self,
        input: &ScriptInput<'_>,
        instruments: &[String],
        outcome: &mut ScriptOutcome,
    ) {
        let Some(book) = input.book else {
            return;
        };
        self.confirm_delete = false;
        self.confirm_overwrite = false;
        self.confirm_rename = false;
        let report = match check_book_script(&self.source) {
            Ok(report) => report,
            Err(err) => {
                self.notice.clear();
                self.output.clear();
                self.error =
                    crate::i18n::fill(crate::i18n::t().script_compile_failed, &[("err", &err)]);
                return;
            }
        };
        if shape_changed(&self.fields, &report) {
            self.adopt(&report, instruments);
            self.error.clear();
            self.notice.clear();
            outcome.status = crate::i18n::t().script_fields_changed.into();
            return;
        }
        self.adopt(&report, instruments);
        let parameters = match self.parameters() {
            Ok(parameters) => parameters,
            Err(err) => {
                self.error = err;
                self.notice.clear();
                return;
            }
        };
        let mut binding = SessionBinding::default();
        binding.sync(
            input.scales.to_vec(),
            input.instruments.to_vec(),
            Some(book.clone()),
        );
        if let Some(library) = input.library {
            if let Err(err) = binding.set_repository(Some(library.root().to_path_buf())) {
                self.error = run_error(&err);
                return;
            }
        }
        let host = share(binding);
        let source = self.source.clone();
        let book = book.clone();
        let selection = input.selection.to_vec();
        let instrument = input.instrument.map(str::to_string);
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&cancel);
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("book-script".into())
            .spawn(move || {
                let result = run_book_script_limited(
                    &source,
                    &book,
                    &selection,
                    instrument.as_deref(),
                    &parameters,
                    &host,
                    BookScriptLimit {
                        cancel: &flag,
                        budget: Duration::from_secs(5),
                    },
                );
                let message = match result {
                    Ok(run) => {
                        let opened = host.with(|host| host.take_opened());
                        Ok(WorkerDone { run, opened })
                    }
                    Err(err) => {
                        let _ = host.with(|host| host.take_opened());
                        Err(err)
                    }
                };
                let _ = tx.send(message);
            });
        if let Err(err) = spawned {
            self.error = run_error(&err.to_string());
            return;
        }
        self.job = Some(Job {
            cancel,
            rx,
            document: input.document,
            selection: input.selected_ids.to_vec(),
        });
        self.error.clear();
        self.notice.clear();
        self.output.clear();
    }

    fn save(&mut self, library: &Library, outcome: &mut ScriptOutcome) {
        let text = crate::i18n::t();
        let name = self.name.trim().to_string();
        self.confirm_delete = false;
        self.confirm_rename = false;
        let listed = match library.book_scripts() {
            Ok(names) => names,
            Err(err) => {
                self.error = crate::i18n::fill(text.script_could_not, &[("err", &err.to_string())]);
                return;
            }
        };
        let exists = listed.iter().any(|item| item == &name);
        let same = self.loaded.as_deref() == Some(name.as_str());
        if exists && !same && !self.confirm_overwrite {
            self.confirm_overwrite = true;
            self.error.clear();
            return;
        }
        match library.write_book_script(&name, &self.source) {
            Ok(_) => {
                self.name = name.clone();
                self.loaded = Some(name.clone());
                self.confirm_overwrite = false;
                self.confirm_rename = false;
                self.error.clear();
                outcome.status = crate::i18n::fill(text.script_saved_status, &[("name", &name)]);
            }
            Err(err) => {
                self.error = crate::i18n::fill(text.script_could_not, &[("err", &err.to_string())]);
            }
        }
    }

    fn rename(&mut self, library: &Library, outcome: &mut ScriptOutcome) {
        let text = crate::i18n::t();
        let Some(from) = self.loaded.clone() else {
            return;
        };
        let to = self.name.trim().to_string();
        self.confirm_delete = false;
        self.confirm_overwrite = false;
        if to == from {
            self.confirm_rename = false;
            return;
        }
        let listed = match library.book_scripts() {
            Ok(names) => names,
            Err(err) => {
                self.error =
                    crate::i18n::fill(text.script_could_not_rename, &[("err", &err.to_string())]);
                return;
            }
        };
        let exists = listed.iter().any(|item| item == &to);
        if exists && !self.confirm_rename {
            self.confirm_rename = true;
            self.error.clear();
            return;
        }
        match library.write_book_script(&to, &self.source) {
            Ok(_) => {
                if from != to {
                    if let Err(err) = library.delete_book_script(&from) {
                        self.error = crate::i18n::fill(
                            text.script_could_not_rename,
                            &[("err", &err.to_string())],
                        );
                        return;
                    }
                }
                self.name = to.clone();
                self.loaded = Some(to.clone());
                self.confirm_rename = false;
                self.error.clear();
                outcome.status =
                    crate::i18n::fill(text.script_renamed, &[("from", &from), ("to", &to)]);
            }
            Err(err) => {
                self.error =
                    crate::i18n::fill(text.script_could_not_rename, &[("err", &err.to_string())]);
            }
        }
    }

    fn delete(&mut self, library: &Library, outcome: &mut ScriptOutcome) {
        let Some(name) = self.loaded.clone() else {
            return;
        };
        match library.delete_book_script(&name) {
            Ok(()) => {
                self.loaded = None;
                self.confirm_delete = false;
                self.error.clear();
                outcome.status =
                    crate::i18n::fill(crate::i18n::t().script_deleted, &[("name", &name)]);
            }
            Err(err) => {
                self.confirm_delete = false;
                self.error = crate::i18n::fill(
                    crate::i18n::t().script_could_not,
                    &[("err", &err.to_string())],
                );
            }
        }
    }

    fn adopt(&mut self, report: &ScriptReport, instruments: &[String]) {
        let previous = std::mem::take(&mut self.fields);
        self.title = report.title.clone();
        self.fields = report
            .parameters
            .iter()
            .map(|param| {
                if let Some(old) = previous
                    .iter()
                    .find(|field| field.name == param.name && field.kind == param.kind)
                {
                    Field {
                        name: param.name.clone(),
                        label: param.label.clone(),
                        kind: param.kind,
                        text: old.text.clone(),
                        flag: old.flag,
                        instrument: old.instrument.clone(),
                    }
                } else {
                    Field::from_param(param, instruments)
                }
            })
            .collect();
    }

    fn parameters(&self) -> Result<Vec<ScriptParam>, String> {
        let text = crate::i18n::t();
        let mut params = Vec::new();
        for field in &self.fields {
            let value = match field.kind {
                ParamKind::Integer => {
                    let number = field.text.trim().parse::<i64>().map_err(|_| {
                        crate::i18n::fill(text.script_need_integer, &[("name", &field.label)])
                    })?;
                    ParamValue::Integer(number)
                }
                ParamKind::Decimal => {
                    let number = field.text.trim().parse::<f64>().map_err(|_| {
                        crate::i18n::fill(text.script_need_decimal, &[("name", &field.label)])
                    })?;
                    ParamValue::Decimal(number)
                }
                ParamKind::Text => ParamValue::Text(field.text.clone()),
                ParamKind::Bool => ParamValue::Bool(field.flag),
                ParamKind::Instrument => {
                    if field.instrument.trim().is_empty() {
                        return Err(crate::i18n::fill(
                            text.script_need_instrument,
                            &[("name", &field.label)],
                        ));
                    }
                    ParamValue::Instrument(field.instrument.clone())
                }
            };
            params.push(ScriptParam {
                name: field.name.clone(),
                label: field.label.clone(),
                kind: field.kind,
                value,
            });
        }
        Ok(params)
    }
}

impl Field {
    fn from_param(param: &ScriptParam, instruments: &[String]) -> Self {
        let (text, flag, instrument) = match &param.value {
            ParamValue::Integer(number) => (number.to_string(), false, String::new()),
            ParamValue::Decimal(number) => (format_decimal(*number), false, String::new()),
            ParamValue::Text(text) => (text.clone(), false, String::new()),
            ParamValue::Bool(flag) => (String::new(), *flag, String::new()),
            ParamValue::Instrument(name) => {
                let known = instruments.iter().any(|item| item == name);
                (
                    String::new(),
                    false,
                    if known { name.clone() } else { String::new() },
                )
            }
        };
        Self {
            name: param.name.clone(),
            label: param.label.clone(),
            kind: param.kind,
            text,
            flag,
            instrument,
        }
    }
}

fn field_ui(ui: &mut egui::Ui, field: &mut Field, instruments: &[String], enabled: bool) {
    let text = crate::i18n::t();
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = f32::from(theme::SPACE_XS);
        match field.kind {
            ParamKind::Bool => {
                ui.add_enabled(enabled, egui::Checkbox::new(&mut field.flag, &field.label));
            }
            ParamKind::Instrument => {
                ui.label(&field.label);
                let shown = if field.instrument.is_empty() {
                    text.script_instrument_empty.to_string()
                } else {
                    field.instrument.clone()
                };
                let salt = field.name.clone();
                ui.add_enabled_ui(enabled, |ui| {
                    egui::ComboBox::from_id_salt(("script-instrument", salt))
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            for name in instruments {
                                ui.selectable_value(&mut field.instrument, name.clone(), name);
                            }
                        });
                });
            }
            ParamKind::Integer | ParamKind::Decimal | ParamKind::Text => {
                ui.label(&field.label);
                ui.add_enabled(
                    enabled,
                    egui::TextEdit::singleline(&mut field.text).desired_width(160.0),
                );
            }
        }
    });
}

fn shape_changed(fields: &[Field], report: &ScriptReport) -> bool {
    if fields.len() != report.parameters.len() {
        return true;
    }
    fields
        .iter()
        .zip(&report.parameters)
        .any(|(field, param)| field.name != param.name || field.kind != param.kind)
}

fn instrument_names(instruments: &[(String, Scale)]) -> Vec<String> {
    instruments.iter().map(|(name, _)| name.clone()).collect()
}

fn format_decimal(number: f64) -> String {
    if number.fract() == 0.0 && number.is_finite() {
        format!("{}", number as i64)
    } else {
        number.to_string()
    }
}

fn run_error(err: &str) -> String {
    let text = crate::i18n::t();
    if err.contains("the script was stopped") {
        text.script_stopped.into()
    } else if err.contains("more than 5 seconds") {
        text.script_timed_out.into()
    } else {
        crate::i18n::fill(text.script_run_failed, &[("err", err)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library_with_script(stem: &str, source: &str) -> (std::path::PathBuf, Library) {
        let root = std::env::temp_dir().join(format!(
            "aprint-script-desk-{}-{}",
            std::process::id(),
            stem.replace(' ', "-")
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("root");
        let library = Library::read(&root).expect("library");
        library.write_book_script(stem, source).expect("write");
        (root, library)
    }

    #[test]
    fn rename_moves_the_saved_script() {
        let (root, library) = library_with_script("Shift holes", "function run() end\n");
        let mut desk = ScriptDesk::new();
        desk.load(&library, "Shift holes", &[]);
        desk.name = "Shift later".into();
        let mut outcome = ScriptOutcome::none();
        desk.rename(&library, &mut outcome);
        assert_eq!(desk.loaded.as_deref(), Some("Shift later"));
        assert_eq!(
            library.book_scripts().expect("list"),
            vec!["Shift later".to_string()]
        );
        assert!(outcome.status.contains("Shift later"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_long_source_draws_inside_the_editor() {
        let source = (0..80)
            .map(|line| format!("-- line {line}\n"))
            .collect::<String>();
        let (root, library) = library_with_script("Long", &source);
        let mut desk = ScriptDesk::new();
        desk.open = true;
        desk.load(&library, "Long", &[]);
        desk.show_source = true;
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let input = ScriptInput {
            library: Some(&library),
            book: None,
            selection: &[],
            selected_ids: &[],
            instrument: None,
            scales: &[],
            instruments: &[],
            document: None,
        };
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_min_size(egui::vec2(760.0, 680.0));
            let _ = desk.show(ui, &input);
        });
        output.textures_delta.clear();
        let _ = std::fs::remove_dir_all(&root);
    }
}
