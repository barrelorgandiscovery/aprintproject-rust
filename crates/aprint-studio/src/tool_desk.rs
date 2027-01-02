//! Lua canvas tools.
//!
//! The source is edited here. Use loads the text onto the book canvas. Save
//! writes `tools/<name>.lua` in the instrument repository. The canvas keeps
//! the Lua state and applies each edit as one undo.

use aprint_pipeline::check_book_tool;
use aprint_repository::Library;
use eframe::egui;

use crate::theme;

const TEMPLATE: &str = "\
function title()
    return \"Punch\"
end

local size_mm = 5
local hover = nil

function mouse_moved(event)
    hover = event
end

function mouse_released(event)
    if event.track == nil or event.start_us == nil then
        return
    end
    local length = book:scale():mm_to_time(size_mm)
    local punched = hole(event.track, event.start_us, length)
    if event.button == \"right\" then
        return { cut = { punched } }
    end
    return { add_and_merge = { punched } }
end

function paint()
    if hover == nil or hover.track == nil or hover.start_us == nil then
        return {}
    end
    local length = book:scale():mm_to_time(size_mm)
    return {
        {
            kind = \"hole\",
            track = hover.track,
            start_us = hover.start_us,
            length_us = length,
            label = tostring(size_mm) .. \" mm\",
        },
    }
end
";

/// What the desk asks the studio to do after this frame.
pub struct ToolDeskOutcome {
    pub activate: Option<(String, String)>,
    pub status: String,
}

impl ToolDeskOutcome {
    fn none() -> Self {
        Self {
            activate: None,
            status: String::new(),
        }
    }
}

/// The repository the desk reads. The desk does not touch the canvas.
pub struct ToolDeskInput<'a> {
    pub library: Option<&'a Library>,
    pub book_open: bool,
}

pub struct ToolDesk {
    open: bool,
    name: String,
    source: String,
    loaded: Option<String>,
    error: String,
    notice: String,
    confirm_delete: bool,
    confirm_overwrite: bool,
    confirm_rename: bool,
    editing: bool,
    query: String,
}

impl ToolDesk {
    pub fn new() -> Self {
        Self {
            open: false,
            name: String::new(),
            source: String::new(),
            loaded: None,
            error: String::new(),
            notice: String::new(),
            confirm_delete: false,
            confirm_overwrite: false,
            confirm_rename: false,
            editing: false,
            query: String::new(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open = true;
        }
    }

    /// Opens the window. A saved name loads that tool into the editor.
    pub fn open_named(&mut self, library: Option<&Library>, name: Option<&str>) {
        self.open = true;
        if let (Some(library), Some(name)) = (library, name) {
            if !name.is_empty() {
                self.load(library, name);
            }
        }
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, input: &ToolDeskInput<'_>) -> ToolDeskOutcome {
        let mut outcome = ToolDeskOutcome::none();
        if !self.open {
            return outcome;
        }
        let text = crate::i18n::t();
        ui.horizontal(|ui| {
            ui.strong(text.tools_lua_tools);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(text.script_close).clicked() {
                    self.close();
                }
            });
        });
        if !self.open {
            return outcome;
        }
        ui.horizontal_top(|ui| {
            let height = ui.available_height();
            ui.allocate_ui_with_layout(
                egui::vec2(240.0, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| self.files(ui, input),
            );
            ui.add_space(f32::from(theme::SPACE_LG));
            ui.vertical(|ui| {
                ui.set_min_width(ui.available_width());
                if self.editing {
                    self.editor(ui, input, &mut outcome);
                } else {
                    crate::editor_ui::hint_line(ui, text.tool_pick);
                }
            });
        });
        outcome
    }

    fn files(&mut self, ui: &mut egui::Ui, input: &ToolDeskInput<'_>) {
        let text = crate::i18n::t();
        if input.library.is_none() {
            crate::editor_ui::hint_line(ui, text.script_open_folder);
        }
        let Some(library) = input.library else {
            self.new_button(ui);
            return;
        };
        let listed = match library.book_tools() {
            Ok(names) => names,
            Err(err) => {
                crate::editor_ui::error_banner(
                    ui,
                    &crate::i18n::fill(text.tool_list_failed, &[("err", &err.to_string())]),
                );
                self.new_button(ui);
                return;
            }
        };
        if listed.is_empty() {
            crate::editor_ui::hint_line(ui, text.tool_none);
        } else {
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text(text.tool_find)
                    .desired_width(f32::INFINITY),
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
                crate::editor_ui::hint_line(ui, text.tool_find_none);
            } else {
                let reserve = if self.loaded.is_some() { 96.0 } else { 40.0 };
                let height = ui.spacing().interact_size.y;
                egui::ScrollArea::vertical()
                    .id_salt("lua-tool-files")
                    .max_height((ui.available_height() - reserve).max(height))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for name in shown {
                            let selected = self.loaded.as_deref() == Some(name.as_str());
                            let width = ui.available_width();
                            if ui
                                .add_sized(
                                    [width, height],
                                    egui::Button::new(name).selected(selected),
                                )
                                .clicked()
                            {
                                self.load(library, name);
                            }
                        }
                    });
            }
        }
        ui.add_space(f32::from(theme::SPACE_LG));
        self.new_button(ui);
        if self.loaded.is_some() {
            ui.add_space(f32::from(theme::SPACE_LG));
            if self.confirm_delete {
                ui.label(text.tool_delete_confirm);
                ui.horizontal(|ui| {
                    if crate::editor_ui::danger_button(ui, text.script_delete).clicked() {
                        self.delete(library);
                    }
                    if ui.button(text.script_close).clicked() {
                        self.confirm_delete = false;
                    }
                });
            } else if crate::editor_ui::danger_button(ui, text.script_delete).clicked() {
                self.confirm_delete = true;
            }
        }
    }

    fn new_button(&mut self, ui: &mut egui::Ui) {
        if ui.button(crate::i18n::t().script_new).clicked() {
            self.name = crate::i18n::t().tool_new_name.into();
            self.source = TEMPLATE.into();
            self.loaded = None;
            self.editing = true;
            self.error.clear();
            self.notice.clear();
            self.confirm_delete = false;
            self.confirm_overwrite = false;
            self.confirm_rename = false;
        }
    }

    fn editor(
        &mut self,
        ui: &mut egui::Ui,
        input: &ToolDeskInput<'_>,
        outcome: &mut ToolDeskOutcome,
    ) {
        let text = crate::i18n::t();
        crate::editor_ui::hint_line(ui, text.tool_use_hint);
        ui.add_space(f32::from(theme::SPACE_SM));
        self.name_row(ui, input);
        let editor_h = source_height(ui, self);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = f32::from(theme::SPACE_XS);
            ui.label(text.script_source);
            source_editor(ui, &mut self.source, editor_h);
        });
        ui.add_space(f32::from(theme::SPACE_MD));
        if self.confirm_overwrite {
            ui.label(crate::i18n::fill(
                text.tool_overwrite_ask,
                &[("name", self.name.trim())],
            ));
        }
        ui.horizontal(|ui| {
            let mut use_tool = crate::editor_ui::primary_button(ui, input.book_open, text.tool_use);
            if !input.book_open {
                use_tool = use_tool.on_disabled_hover_text(text.open_book_first);
            }
            if use_tool.clicked() {
                self.use_tool(outcome);
            }
            if ui.button(text.script_check).clicked() {
                self.check();
            }
            let can_save = input.library.is_some();
            let mut save = ui.add_enabled(can_save, egui::Button::new(text.file_save));
            if !can_save {
                save = save.on_disabled_hover_text(text.script_open_folder);
            }
            if save.clicked() {
                if let Some(library) = input.library {
                    self.save(library, outcome);
                }
            }
        });
        if !self.error.is_empty() {
            ui.add_space(f32::from(theme::SPACE_SM));
            crate::editor_ui::error_banner(ui, &self.error);
        } else if !self.notice.is_empty() {
            ui.add_space(f32::from(theme::SPACE_SM));
            ui.label(&self.notice);
        }
    }

    fn name_row(&mut self, ui: &mut egui::Ui, input: &ToolDeskInput<'_>) {
        let text = crate::i18n::t();
        if self.confirm_rename {
            ui.label(crate::i18n::fill(
                text.tool_rename_overwrite,
                &[("name", self.name.trim())],
            ));
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
            ui.label(text.script_name);
            let previous = self.name.clone();
            ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(160.0));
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
            let mut rename = ui.add_enabled(can_rename, egui::Button::new(text.script_rename));
            if !can_rename {
                rename = rename.on_disabled_hover_text(text.script_rename_hint);
            }
            if rename.clicked() {
                if let Some(library) = input.library {
                    self.rename(library);
                }
            }
        });
        ui.add_space(f32::from(theme::SPACE_SM));
    }

    fn load(&mut self, library: &Library, name: &str) {
        match library.read_book_tool(name) {
            Ok(source) => {
                self.name = name.to_string();
                self.source = source;
                self.loaded = Some(name.to_string());
                self.editing = true;
                self.error.clear();
                self.notice.clear();
                self.confirm_delete = false;
                self.confirm_overwrite = false;
                self.confirm_rename = false;
                self.check();
            }
            Err(err) => {
                self.error = crate::i18n::fill(
                    crate::i18n::t().tool_read_failed,
                    &[("err", &err.to_string())],
                );
            }
        }
    }

    fn check(&mut self) {
        match check_book_tool(&self.source) {
            Ok(report) => {
                self.error.clear();
                self.notice = if report.title.is_empty() {
                    crate::i18n::t().script_compiled.into()
                } else {
                    report.title
                };
            }
            Err(err) => {
                self.notice.clear();
                self.error =
                    crate::i18n::fill(crate::i18n::t().script_compile_failed, &[("err", &err)]);
            }
        }
    }

    fn use_tool(&mut self, outcome: &mut ToolDeskOutcome) {
        match check_book_tool(&self.source) {
            Ok(_) => {
                self.error.clear();
                let name = self.name.trim();
                let name = if name.is_empty() {
                    crate::i18n::t().tool_new_name
                } else {
                    name
                };
                outcome.activate = Some((name.to_string(), self.source.clone()));
            }
            Err(err) => {
                self.notice.clear();
                self.error =
                    crate::i18n::fill(crate::i18n::t().script_compile_failed, &[("err", &err)]);
            }
        }
    }

    fn save(&mut self, library: &Library, outcome: &mut ToolDeskOutcome) {
        let text = crate::i18n::t();
        let name = self.name.trim().to_string();
        self.confirm_delete = false;
        self.confirm_rename = false;
        let listed = match library.book_tools() {
            Ok(names) => names,
            Err(err) => {
                self.error = crate::i18n::fill(text.tool_list_failed, &[("err", &err.to_string())]);
                return;
            }
        };
        let exists = listed.iter().any(|item| item == &name);
        let renaming = self.loaded.as_deref() != Some(name.as_str());
        if exists && renaming && !self.confirm_overwrite {
            self.confirm_overwrite = true;
            return;
        }
        match library.write_book_tool(&name, &self.source) {
            Ok(_) => {
                if let Some(previous) = self.loaded.clone() {
                    if previous != name {
                        let _ = library.delete_book_tool(&previous);
                    }
                }
                self.loaded = Some(name.clone());
                self.confirm_overwrite = false;
                self.error.clear();
                self.notice = crate::i18n::fill(text.tool_saved_status, &[("name", &name)]);
                outcome.status = self.notice.clone();
            }
            Err(err) => {
                self.error = crate::i18n::fill(text.tool_could_not, &[("err", &err.to_string())]);
            }
        }
    }

    fn rename(&mut self, library: &Library) {
        let text = crate::i18n::t();
        let Some(from) = self.loaded.clone() else {
            return;
        };
        let to = self.name.trim().to_string();
        match library.rename_book_tool(&from, &to, self.confirm_rename) {
            Ok(_) => {
                self.loaded = Some(to.clone());
                self.confirm_rename = false;
                self.error.clear();
                self.notice =
                    crate::i18n::fill(text.script_renamed, &[("from", &from), ("to", &to)]);
            }
            Err(err) => {
                let message = err.to_string();
                if message.contains("already exists") {
                    self.confirm_rename = true;
                } else {
                    self.error =
                        crate::i18n::fill(text.tool_could_not_rename, &[("err", &message)]);
                }
            }
        }
    }

    fn delete(&mut self, library: &Library) {
        let Some(name) = self.loaded.clone() else {
            return;
        };
        match library.delete_book_tool(&name) {
            Ok(()) => {
                self.loaded = None;
                self.editing = false;
                self.source.clear();
                self.confirm_delete = false;
                self.error.clear();
                self.notice = crate::i18n::fill(crate::i18n::t().tool_deleted, &[("name", &name)]);
            }
            Err(err) => {
                self.error = crate::i18n::fill(
                    crate::i18n::t().tool_could_not,
                    &[("err", &err.to_string())],
                );
            }
        }
    }
}

/// Height left for the source after the action row and any message under it.
fn source_height(ui: &egui::Ui, desk: &ToolDesk) -> f32 {
    let row = ui.spacing().interact_size.y;
    let mut footer = row + f32::from(theme::SPACE_MD);
    if desk.confirm_overwrite {
        footer += row;
    }
    if !desk.error.is_empty() || !desk.notice.is_empty() {
        footer += row + f32::from(theme::SPACE_SM);
    }
    let line = ui.text_style_height(&egui::TextStyle::Monospace);
    let label = ui.text_style_height(&egui::TextStyle::Body) + f32::from(theme::SPACE_XS);
    (ui.available_height() - footer - label).max(line * 16.0)
}

/// Monospace source. Lines stay intact and scroll inside the box.
fn source_editor(
    ui: &mut egui::Ui,
    source: &mut String,
    height: f32,
) -> egui::scroll_area::ScrollAreaOutput<()> {
    let line = ui.text_style_height(&egui::TextStyle::Monospace);
    let rows = ((height / line).floor() as usize).max(8);
    ui.scope(|ui| {
        ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
        ui.style_mut().spacing.scroll.fade.strength = 0.0;
        egui::ScrollArea::both()
            .id_salt("book-tool-source")
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                let viewport = ui.available_width();
                let width = unwrapped_width(ui, source).max(viewport);
                ui.set_min_width(width);
                let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, _wrap: f32| {
                    source_galley(ui, buf.as_str())
                };
                ui.add(
                    egui::TextEdit::multiline(source)
                        .code_editor()
                        .font(egui::TextStyle::Monospace)
                        .desired_rows(rows)
                        .desired_width(width)
                        .min_size(egui::vec2(width, 0.0))
                        .layouter(&mut layouter),
                );
            })
    })
    .inner
}

fn unwrapped_width(ui: &egui::Ui, text: &str) -> f32 {
    source_galley(ui, text).size().x
}

fn source_galley(ui: &egui::Ui, text: &str) -> std::sync::Arc<egui::text::Galley> {
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let color = ui
        .visuals()
        .override_text_color
        .unwrap_or(ui.visuals().widgets.inactive.fg_stroke.color);
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, f32::INFINITY);
    job.keep_trailing_whitespace = true;
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library_with_tool(stem: &str, source: &str) -> (std::path::PathBuf, Library) {
        let root = std::env::temp_dir().join(format!(
            "aprint-tool-desk-{}-{}",
            std::process::id(),
            stem.replace(' ', "-")
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("root");
        let library = Library::read(&root).expect("library");
        library.write_book_tool(stem, source).expect("write");
        (root, library)
    }

    #[test]
    fn a_long_source_draws_inside_the_editor() {
        let mut source = String::from(
            "-- Punch a hole of a chosen width. Left click punches. Right click fills.\n",
        );
        for line in 0..80 {
            source.push_str(&format!("-- line {line}\n"));
        }
        let (root, library) = library_with_tool("Long", &source);
        let mut desk = ToolDesk::new();
        desk.open = true;
        desk.load(&library, "Long");
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let input = ToolDeskInput {
            library: Some(&library),
            book_open: true,
        };
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_min_size(egui::vec2(1000.0, 800.0));
            let _ = desk.show(ui, &input);
        });
        output.textures_delta.clear();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_long_source_can_scroll() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut source = (0..80)
            .map(|line| {
                format!("-- line {line} with a long tail so the editor must scroll across\n")
            })
            .collect::<String>();
        let mut content = egui::Vec2::ZERO;
        let mut view = egui::Vec2::ZERO;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_max_size(egui::vec2(480.0, 360.0));
            let shown = source_editor(ui, &mut source, 240.0);
            content = shown.content_size;
            view = shown.inner_rect.size();
        });
        output.textures_delta.clear();
        assert!(
            content.y > view.y + 1.0,
            "source height {} should exceed view {}",
            content.y,
            view.y
        );
        assert!(
            content.x > view.x + 1.0,
            "source width {} should exceed view {}",
            content.x,
            view.x
        );
    }

    #[test]
    fn a_long_line_stays_wider_than_the_editor() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let line = "-- Punch a hole of a chosen width. Left click punches. Right click fills.";
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_max_width(240.0);
            let width = unwrapped_width(ui, line);
            assert!(width > 240.0, "unwrapped line was {width}");
        });
        output.textures_delta.clear();
    }
}
