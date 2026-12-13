//! Instrument editor component.
//!
//! [`InstrumentEditor::ui`] is the panel: general information, the scale editor,
//! melodic samples, percussion samples, and the bundle scripts. The studio
//! hosts that panel in a window. [`crate::run_instrument_editor`] hosts the
//! same panel in its own frame.

use std::path::{Path, PathBuf};

use aprint_kernel::{Scale, TrackDef};
use aprint_repository::{
    editor_sound_groups, read_instrument_document, write_instrument_document, InstrumentDocument,
    InstrumentSample, InstrumentScript, RepoError, ScriptKind,
};
use eframe::egui;

use crate::editor_ui;
use crate::scale_editor::ScaleEditor;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    General,
    Scale,
    Sounds,
    Drums,
    Scripts,
}

struct SoundUi {
    group: String,
    selected: Option<usize>,
    marked: Option<u8>,
    anchor: Option<u8>,
    name_buf: String,
    name_focus: bool,
    add_name: String,
    add_root: u8,
    add_loop: bool,
    add_loop_start: i64,
    add_loop_end: i64,
    confirm_remove: Option<usize>,
}

impl Default for SoundUi {
    fn default() -> Self {
        Self {
            group: "DEFAULT".into(),
            selected: None,
            marked: None,
            anchor: None,
            name_buf: String::new(),
            name_focus: false,
            add_name: "sample".into(),
            add_root: 60,
            add_loop: false,
            add_loop_start: 0,
            add_loop_end: 1,
            confirm_remove: None,
        }
    }
}

/// Editable instrument, independent of the book window.
pub struct InstrumentEditor {
    document: InstrumentDocument,
    path: Option<PathBuf>,
    dirty: bool,
    saved: Option<PathBuf>,
    page: Page,
    scale_editor: ScaleEditor,
    sounds: SoundUi,
    status: String,
    status_error: bool,
    confirm_open: bool,
    /// Decoded picture for the general page. Dropped when the JPEG changes.
    picture_view: Option<PictureView>,
}

impl InstrumentEditor {
    /// Opens one `.instrumentbundle`.
    pub fn open(path: &Path) -> Result<Self, RepoError> {
        let document = read_instrument_document(path)?;
        let mut editor = Self::from_document(document);
        editor.path = Some(path.to_path_buf());
        editor.status = format!("Opened {}", path.display());
        Ok(editor)
    }

    /// An instrument with a default scale and no samples.
    pub fn blank() -> Self {
        Self::from_document(InstrumentDocument::blank())
    }

    fn from_document(document: InstrumentDocument) -> Self {
        Self {
            document,
            path: None,
            dirty: false,
            saved: None,
            page: Page::General,
            scale_editor: ScaleEditor::new(),
            sounds: SoundUi::default(),
            status: "New instrument.".into(),
            status_error: false,
            confirm_open: false,
            picture_view: None,
        }
    }

    pub fn name(&self) -> &str {
        &self.document.name
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.document.name = name.into();
        self.touch();
    }

    pub fn set_scale(&mut self, scale: Scale) {
        self.document.scale = scale;
        self.scale_editor.refresh();
        self.ensure_sound_group();
        self.touch();
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn title(&self) -> String {
        let mark = if self.dirty { "*" } else { "" };
        format!("Instrument — {}{mark}", self.document.name)
    }

    /// Path written by the last successful save since this was last called.
    pub fn take_saved(&mut self) -> Option<PathBuf> {
        self.saved.take()
    }

    /// Draws the editor. File commands and the five pages live in this panel,
    /// so a host only has to give it a [`egui::Ui`].
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.toolbar(ui);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (page, label) in [
                (Page::General, "General"),
                (Page::Scale, "Scale"),
                (Page::Sounds, "Sounds"),
                (Page::Drums, "Drums"),
                (Page::Scripts, "Scripts"),
            ] {
                if ui.selectable_label(self.page == page, label).clicked() {
                    self.page = page;
                }
            }
        });
        editor_ui::hint_line(ui, page_purpose(self.page));
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .id_salt("instrument-editor-page")
            .auto_shrink([false; 2])
            .show(ui, |ui| match self.page {
                Page::General => self.general_page(ui),
                Page::Scale => self.scale_page(ui),
                Page::Sounds => self.sounds_page(ui),
                Page::Drums => self.drums_page(ui),
                Page::Scripts => self.scripts_page(ui),
            });
        ui.separator();
        editor_ui::status_line(ui, &self.status, self.status_error);
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let mut open = false;
        let mut save = false;
        let mut save_as = false;
        let can_save = self.dirty || self.path.is_none();
        ui.horizontal(|ui| {
            open = ui
                .button("Open…")
                .on_hover_text(if self.dirty {
                    "Unsaved edits. Click again after the warning to discard them."
                } else {
                    "Open an instrument bundle."
                })
                .clicked();
            save = editor_ui::primary_button(
                ui,
                can_save,
                if self.path.is_none() {
                    "Save…"
                } else {
                    "Save"
                },
            )
            .on_hover_text(if self.path.is_none() {
                "Choose where to write the bundle."
            } else if self.dirty {
                "Write the open bundle."
            } else {
                "Nothing new to save."
            })
            .clicked();
            save_as = ui
                .button("Save as…")
                .on_hover_text("Write a copy to a new file.")
                .clicked();
            if self.dirty {
                ui.colored_label(ui.visuals().warn_fg_color, "Unsaved changes");
            } else if self.path.is_some() {
                ui.weak("Saved");
            }
        });
        if let Some(path) = &self.path {
            ui.label(
                egui::RichText::new(path.display().to_string())
                    .small()
                    .weak(),
            );
        }
        if open {
            self.open_dialog();
        }
        if save {
            self.save_current();
        }
        if save_as {
            self.save_as_dialog();
        }
    }

    fn general_page(&mut self, ui: &mut egui::Ui) {
        let columns = editor_ui::column_count(ui.available_width(), 300.0);
        if columns >= 3 {
            ui.columns(3, |cols| {
                self.identity_section(&mut cols[0]);
                self.picture_section(&mut cols[1]);
                self.glance_section(&mut cols[2]);
            });
        } else if columns == 2 {
            ui.columns(2, |cols| {
                self.identity_section(&mut cols[0]);
                self.picture_section(&mut cols[1]);
                cols[1].add_space(f32::from(crate::theme::SPACE_LG));
                self.glance_section(&mut cols[1]);
            });
        } else {
            self.identity_section(ui);
            ui.add_space(f32::from(crate::theme::SPACE_LG));
            self.picture_section(ui);
            ui.add_space(f32::from(crate::theme::SPACE_LG));
            self.glance_section(ui);
        }
    }

    fn identity_section(&mut self, ui: &mut egui::Ui) {
        editor_ui::section(
            ui,
            "Identity",
            "The name is the window title and is stored in the bundle.",
            |ui| {
                ui.label("Name");
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.document.name)
                            .desired_width(ui.available_width()),
                    )
                    .changed()
                {
                    self.touch();
                }
                ui.label("Description");
                if egui::TextEdit::multiline(&mut self.document.description)
                    .desired_rows(4)
                    .desired_width(ui.available_width())
                    .show(ui)
                    .response
                    .changed()
                {
                    self.touch();
                }
            },
        );
    }

    fn glance_section(&mut self, ui: &mut egui::Ui) {
        editor_ui::section(
            ui,
            "At a glance",
            "Change these on the Scale, Sounds, Drums, and Scripts pages.",
            |ui| {
                let scale = &self.document.scale;
                ui.label(format!("Scale: {}", scale.name()));
                ui.label(format!("{} tracks", scale.tracks().len()));
                ui.label(format!("{} pipe-stop groups", scale.pipe_stops().len()));
                ui.label(format!("Speed {} mm/s", scale.speed_mm_s()));
                let notes = self
                    .document
                    .samples
                    .iter()
                    .filter(|sample| !sample.drum && sample.mapped)
                    .count();
                let drums = self
                    .document
                    .samples
                    .iter()
                    .filter(|sample| sample.drum)
                    .count();
                ui.label(format!("{notes} samples in use"));
                ui.label(format!("{drums} percussion samples"));
                ui.label(format!("{} scripts", self.document.scripts.len()));
            },
        );
    }

    fn picture_section(&mut self, ui: &mut egui::Ui) {
        self.ensure_picture_view(ui.ctx());
        let texture = self
            .picture_view
            .as_ref()
            .and_then(|view| view.texture.clone());
        let has_picture = self.document.picture.is_some();
        let mut choose = false;
        let mut clear = false;
        editor_ui::section(ui, "Picture", "A JPEG kept in the bundle.", |ui| {
            if let Some(texture) = &texture {
                let max_width = ui.available_width().min(THUMBNAIL_MAX as f32);
                ui.add(
                    egui::Image::from_texture(texture)
                        .max_width(max_width)
                        .max_height(THUMBNAIL_MAX as f32)
                        .fit_to_original_size(1.0)
                        .alt_text("Instrument picture"),
                );
                ui.add_space(f32::from(crate::theme::SPACE_SM));
            } else if has_picture {
                editor_ui::error_banner(ui, "This picture could not be shown. Choose a JPEG file.");
            } else {
                editor_ui::hint_line(ui, "No picture yet. Choose a JPEG.");
            }
            ui.horizontal(|ui| {
                choose = editor_ui::primary_button(ui, true, "Choose JPEG…")
                    .on_hover_text("Replace the picture with a JPEG file.")
                    .clicked();
                clear = ui
                    .add_enabled_ui(has_picture, |ui| {
                        editor_ui::danger_button(ui, "Remove picture")
                    })
                    .inner
                    .on_hover_text(if has_picture {
                        "Remove the picture from this instrument."
                    } else {
                        "There is no picture to remove."
                    })
                    .clicked();
            });
        });
        if choose {
            self.choose_picture();
        }
        if clear {
            self.document.picture = None;
            self.picture_view = None;
            self.touch();
            self.tell(false, "Removed the picture. Save the bundle to keep that.");
        }
    }

    fn ensure_picture_view(&mut self, ctx: &egui::Context) {
        let Some(bytes) = self.document.picture.as_deref() else {
            self.picture_view = None;
            return;
        };
        let key = picture_key(bytes);
        if self
            .picture_view
            .as_ref()
            .is_some_and(|view| view.key == key)
        {
            return;
        }
        let texture = thumbnail_rgba(bytes).ok().map(|thumb| {
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [thumb.width as usize, thumb.height as usize],
                &thumb.rgba,
            );
            ctx.load_texture("instrument-picture", color, egui::TextureOptions::LINEAR)
        });
        self.picture_view = Some(PictureView { key, texture });
    }

    fn scale_page(&mut self, ui: &mut egui::Ui) {
        let mut import = false;
        let mut export = false;
        let changed = self.scale_editor.ui_with_preface(
            ui,
            &mut self.document.scale,
            |ui| {
                editor_ui::section(
                    ui,
                    "Scale file",
                    "Import replaces the scale in this instrument. Saving the instrument writes it into the bundle.",
                    |ui| {
                        ui.horizontal(|ui| {
                            import = ui
                                .button("Import .gamme…")
                                .on_hover_text("Replace the scale shown below.")
                                .clicked();
                            export = ui
                                .button("Save scale as .gamme…")
                                .on_hover_text("Write only the scale, not the samples.")
                                .clicked();
                        });
                    },
                );
                ui.add_space(f32::from(crate::theme::SPACE_LG));
            },
        );
        if import {
            self.import_gamme();
        }
        if export {
            self.export_gamme();
        }
        if changed {
            self.ensure_sound_group();
            self.touch();
        }
    }

    fn sounds_page(&mut self, ui: &mut egui::Ui) {
        self.ensure_sound_group();
        let groups = editor_sound_groups(&self.document.scale, &self.document.samples);
        let mut group = self.sounds.group.clone();
        let hint = editor_ui::sound_group_hint(&group);
        editor_ui::section(ui, "Pipe stop", &hint, |ui| {
            ui.horizontal(|ui| {
                ui.label("Show");
                egui::ComboBox::from_id_salt("sound-group")
                    .selected_text(&group)
                    .show_ui(ui, |ui| {
                        for key in &groups {
                            ui.selectable_value(&mut group, key.clone(), key);
                        }
                    });
            });
            editor_ui::hint_line(
                ui,
                "DEFAULT plays on every note. A group's DEFAULT plays that group. A named stop plays only while that stop is on.",
            );
        });
        if group != self.sounds.group {
            self.sounds.group = group;
            self.sounds.selected = None;
            self.sounds.name_focus = false;
            self.sounds.confirm_remove = None;
        }
        ui.add_space(8.0);
        let rows: Vec<usize> = self
            .document
            .samples
            .iter()
            .enumerate()
            .filter(|(_, sample)| !sample.drum && sample.group == self.sounds.group)
            .map(|(index, _)| index)
            .collect();
        let wide = ui.available_width() > 760.0;
        if wide {
            let strip_w = 280.0_f32.min(ui.available_width() * 0.38);
            let main_w = (ui.available_width() - strip_w - 12.0).max(220.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_min_width(main_w);
                    ui.set_max_width(main_w);
                    self.sample_column(ui, &rows);
                });
                ui.vertical(|ui| {
                    ui.set_width(strip_w);
                    self.coverage_column(ui, &rows);
                });
            });
        } else {
            self.sample_column(ui, &rows);
            ui.add_space(8.0);
            self.coverage_column(ui, &rows);
        }
        ui.add_space(8.0);
        self.add_sample_bar(ui);
    }

    fn sample_column(&mut self, ui: &mut egui::Ui, rows: &[usize]) {
        ui.strong("Samples");
        editor_ui::hint_line(ui, "Select one to edit its name, range, and loop.");
        self.sample_list(ui, rows);
    }

    fn coverage_column(&mut self, ui: &mut egui::Ui, rows: &[usize]) {
        editor_ui::section(
            ui,
            "Where it plays",
            "Drag across the keys to set the selected sample. Click a scale note to extend that range.",
            |ui| {
                self.piano(ui, rows);
                ui.add_space(4.0);
                ui.strong("Scale");
                self.scale_strip(ui);
            },
        );
    }

    fn piano(&mut self, ui: &mut egui::Ui, rows: &[usize]) {
        let (lo, hi) = piano_bounds(&self.document.scale, &self.document.samples, rows);
        let width = ui.available_width().max(1.0);
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, 96.0), egui::Sense::click_and_drag());
        if ui.is_rect_visible(rect) {
            paint_piano(
                ui.painter(),
                rect,
                lo,
                hi,
                &self.document.samples,
                rows,
                self.sounds.selected,
                self.sounds.marked,
            );
        }
        let at = response
            .interact_pointer_pos()
            .map(|pos| midi_at(rect, pos.x, lo, hi));
        if response.drag_started() {
            self.sounds.anchor = at;
        }
        if response.dragged() {
            if let (Some(anchor), Some(now), Some(index)) =
                (self.sounds.anchor, at, self.sounds.selected)
            {
                self.set_range(index, anchor.min(now), anchor.max(now));
            } else if let Some(now) = at {
                self.sounds.marked = Some(now);
            }
        }
        if response.drag_stopped() {
            self.sounds.anchor = None;
        } else if response.clicked() {
            if let Some(now) = at {
                self.sounds.marked = Some(now);
            }
        }
        let marked = self
            .sounds
            .marked
            .map(editor_ui::note_text)
            .unwrap_or_else(|| "no note".into());
        editor_ui::hint_line(ui, &format!("Marked note: {marked}."));
    }

    fn sample_list(&mut self, ui: &mut egui::Ui, rows: &[usize]) {
        let mut pick = None;
        egui::ScrollArea::vertical()
            .id_salt("sound-samples")
            .max_height(180.0)
            .show(ui, |ui| {
                if rows.is_empty() {
                    editor_ui::hint_line(
                        ui,
                        "No samples on this pipe stop. Add one under New sample.",
                    );
                }
                for index in rows {
                    let sample = &self.document.samples[*index];
                    let range = if sample.mapped {
                        format!(
                            "{}–{}",
                            editor_ui::note_text(sample.key_lo),
                            editor_ui::note_text(sample.key_hi)
                        )
                    } else {
                        "No range".into()
                    };
                    let label = format!(
                        "{}   {range}   root {}",
                        sample.name,
                        editor_ui::note_text(sample.root)
                    );
                    if ui
                        .selectable_label(self.sounds.selected == Some(*index), label)
                        .clicked()
                    {
                        pick = Some(*index);
                    }
                }
            });
        if let Some(index) = pick {
            self.select_sample(Some(index));
        }
        let Some(index) = self.sounds.selected else {
            editor_ui::hint_line(ui, "Select a sample to edit it.");
            return;
        };
        if index >= self.document.samples.len() || self.document.samples[index].drum {
            self.select_sample(None);
            return;
        }
        self.sample_form(ui, index);
    }

    fn sample_form(&mut self, ui: &mut egui::Ui, index: usize) {
        if !self.sounds.name_focus && self.sounds.name_buf != self.document.samples[index].name {
            self.sounds
                .name_buf
                .clone_from(&self.document.samples[index].name);
        }
        let title = if self.document.samples[index].name.is_empty() {
            "Selected sample".to_string()
        } else {
            self.document.samples[index].name.clone()
        };
        editor_ui::section(
            ui,
            &title,
            "This recording plays on the range below.",
            |ui| {
                ui.horizontal(|ui| {
                    ui.label("Name");
                    let response = ui.text_edit_singleline(&mut self.sounds.name_buf);
                    self.sounds.name_focus = response.has_focus();
                    if response.changed() {
                        self.document.samples[index]
                            .name
                            .clone_from(&self.sounds.name_buf);
                        self.sounds.confirm_remove = None;
                        self.touch();
                    }
                });
                let mut root = self.document.samples[index].root;
                let mut key_lo = self.document.samples[index].key_lo;
                let mut key_hi = self.document.samples[index].key_hi;
                let mut mapped = self.document.samples[index].mapped;
                let mut edited = false;
                ui.horizontal(|ui| {
                    ui.label("Root")
                        .on_hover_text("The pitch this recording was made at.");
                    edited |= ui
                        .add(egui::DragValue::new(&mut root).range(0..=127))
                        .changed();
                    ui.label(editor_ui::note_text(root));
                });
                ui.horizontal(|ui| {
            ui.label("From");
            edited |= ui
                .add(egui::DragValue::new(&mut key_lo).range(0..=127))
                .changed();
            ui.label(editor_ui::note_text(key_lo));
            ui.label("to");
            edited |= ui
                .add(egui::DragValue::new(&mut key_hi).range(0..=127))
                .changed();
            ui.label(editor_ui::note_text(key_hi));
            edited |= ui
                .checkbox(&mut mapped, "Use this range")
                .on_hover_text(
                    "A sample without a range stays in this list and is left out of the saved bundle.",
                )
                .changed();
        });
                if edited && key_lo > key_hi {
                    std::mem::swap(&mut key_lo, &mut key_hi);
                }
                let looped = loop_enabled(&self.document.samples[index]);
                let mut use_loop = looped;
                let mut loop_start = self.document.samples[index].loop_start.max(0);
                let mut loop_end = self.document.samples[index].loop_end.max(loop_start);
                ui.horizontal(|ui| {
                    edited |= ui
                        .checkbox(&mut use_loop, "Loop")
                        .on_hover_text("Repeats from the start sample to the end sample.")
                        .changed();
                    if use_loop {
                        ui.label("Start").on_hover_text("First sample of the loop.");
                        edited |= ui
                            .add(egui::DragValue::new(&mut loop_start).range(0..=10_000_000))
                            .changed();
                        ui.label("End").on_hover_text("Last sample of the loop.");
                        edited |= ui
                            .add(egui::DragValue::new(&mut loop_end).range(0..=10_000_000))
                            .changed();
                    }
                });
                if edited {
                    self.sounds.confirm_remove = None;
                    let sample = &mut self.document.samples[index];
                    sample.root = root;
                    sample.key_lo = key_lo;
                    sample.key_hi = key_hi;
                    sample.mapped = mapped;
                    if use_loop {
                        sample.loop_start = loop_start;
                        sample.loop_end = loop_end.max(loop_start);
                    } else if looped || sample.loop_start >= 0 {
                        sample.loop_start = -1;
                        sample.loop_end = -1;
                    }
                    self.touch();
                }
                let groups = editor_sound_groups(&self.document.scale, &self.document.samples);
                let mut group = self.document.samples[index].group.clone();
                ui.horizontal(|ui| {
                    ui.label("Pipe stop")
                        .on_hover_text("Move this sample to another pipe stop.");
                    egui::ComboBox::from_id_salt("sample-group")
                        .selected_text(&group)
                        .show_ui(ui, |ui| {
                            for key in &groups {
                                ui.selectable_value(&mut group, key.clone(), key);
                            }
                        });
                });
                if group != self.document.samples[index].group {
                    self.document.samples[index].group = group;
                    self.sounds.confirm_remove = None;
                    self.touch();
                }
                ui.add_space(6.0);
                let confirming = self.sounds.confirm_remove == Some(index);
                let mut clear = false;
                let mut remove = false;
                ui.horizontal(|ui| {
                    clear = ui
                        .button("Clear range")
                        .on_hover_text(
                            "Keep the sample here, and leave it out of the saved bundle.",
                        )
                        .clicked();
                    remove = ui
                        .button(if confirming {
                            "Remove this sample"
                        } else {
                            "Remove sample"
                        })
                        .on_hover_text(if confirming {
                            "Delete this recording from the instrument."
                        } else {
                            "Asks once more before deleting."
                        })
                        .clicked();
                });
                if clear {
                    self.sounds.confirm_remove = None;
                    self.document.samples[index].mapped = false;
                    self.touch();
                    self.tell(
                false,
                "Cleared the range. The sample stays in the list and is left out of the saved bundle.",
            );
                }
                if remove {
                    if confirming {
                        self.document.samples.remove(index);
                        self.select_sample(None);
                        self.touch();
                        self.tell(false, "Removed the sample.");
                    } else {
                        self.sounds.confirm_remove = Some(index);
                        self.tell(true, "Click Remove this sample to delete it.");
                    }
                }
            },
        );
    }

    fn add_sample_bar(&mut self, ui: &mut egui::Ui) {
        editor_ui::section(
            ui,
            "New sample",
            "Adds a WAV to the pipe stop selected above. It starts on its root note.",
            |ui| {
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.text_edit_singleline(&mut self.sounds.add_name);
                    ui.label("Root")
                        .on_hover_text("The pitch this recording was made at.");
                    ui.add(egui::DragValue::new(&mut self.sounds.add_root).range(0..=127));
                    ui.label(editor_ui::note_text(self.sounds.add_root));
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.sounds.add_loop, "Loop")
                        .on_hover_text("Repeats from the start sample to the end sample.");
                    if self.sounds.add_loop {
                        ui.label("Start");
                        ui.add(
                            egui::DragValue::new(&mut self.sounds.add_loop_start)
                                .range(0..=10_000_000),
                        );
                        ui.label("End");
                        ui.add(
                            egui::DragValue::new(&mut self.sounds.add_loop_end)
                                .range(0..=10_000_000),
                        );
                    }
                });
                if ui
                    .button("Add WAV…")
                    .on_hover_text("Choose a WAV file for this pipe stop.")
                    .clicked()
                {
                    self.add_wav(false, None);
                }
            },
        );
    }

    fn scale_strip(&mut self, ui: &mut egui::Ui) {
        let rows: Vec<(String, Option<u8>)> = self
            .document
            .scale
            .tracks()
            .iter()
            .enumerate()
            .map(|(index, track)| (track_line(index, track), note_midi(track)))
            .collect();
        egui::ScrollArea::vertical()
            .id_salt("instrument-scale-strip")
            .max_height(360.0)
            .show(ui, |ui| {
                for (label, midi) in &rows {
                    let selected = midi.is_some() && self.sounds.marked == *midi;
                    let response = ui.selectable_label(selected, label);
                    if response.hovered() {
                        self.sounds.marked = *midi;
                    }
                    if response.clicked() {
                        self.apply_strip_click(*midi);
                    }
                }
            });
    }

    fn apply_strip_click(&mut self, midi: Option<u8>) {
        let Some(note) = midi else {
            self.sounds.marked = None;
            return;
        };
        self.sounds.marked = Some(note);
        let Some(index) = self.sounds.selected else {
            return;
        };
        if index >= self.document.samples.len() || self.document.samples[index].drum {
            return;
        }
        let sample = &mut self.document.samples[index];
        let changed = if !sample.mapped {
            sample.key_lo = note;
            sample.key_hi = note;
            sample.mapped = true;
            true
        } else if note < sample.key_lo {
            sample.key_lo = note;
            true
        } else if note > sample.key_hi {
            sample.key_hi = note;
            true
        } else {
            false
        };
        if changed {
            self.touch();
        }
    }

    fn drums_page(&mut self, ui: &mut egui::Ui) {
        let notes = percussion_notes(&self.document.scale);
        if notes.is_empty() {
            editor_ui::hint_line(
                ui,
                "This scale has no percussion tracks. On the Scale page, set a track to Percussion.",
            );
        }
        let note_count = notes.len();
        editor_ui::columns_for(ui, 360.0, note_count, |ui, index| {
            self.drum_row(ui, notes[index]);
        });
        let notes_set: Vec<u8> = percussion_notes(&self.document.scale);
        let extras: Vec<usize> = self
            .document
            .samples
            .iter()
            .enumerate()
            .filter(|(_, sample)| sample.drum && !notes_set.contains(&sample.root))
            .map(|(index, _)| index)
            .collect();
        if !extras.is_empty() {
            ui.add_space(8.0);
            editor_ui::section(
                ui,
                "Not on this scale",
                "These recordings use a note the scale no longer has.",
                |ui| {
                    for index in extras.into_iter().rev() {
                        let name = self.document.samples[index].name.clone();
                        let root = self.document.samples[index].root;
                        ui.horizontal(|ui| {
                            ui.label(format!("{name}  {}", editor_ui::note_text(root)));
                            if ui
                                .button("Remove")
                                .on_hover_text("Delete this recording.")
                                .clicked()
                            {
                                self.document.samples.remove(index);
                                self.touch();
                            }
                        });
                    }
                },
            );
        }
    }

    fn drum_row(&mut self, ui: &mut egui::Ui, midi: u8) {
        ui.push_id(midi, |ui| self.drum_row_inner(ui, midi));
    }

    fn drum_row_inner(&mut self, ui: &mut egui::Ui, midi: u8) {
        let title = editor_ui::note_text(midi);
        let found = self
            .document
            .samples
            .iter()
            .enumerate()
            .find(|(_, sample)| sample.drum && sample.root == midi)
            .map(|(index, _)| index);
        let mut load = false;
        let mut clear = false;
        editor_ui::section(
            ui,
            &title,
            if found.is_some() {
                "Plays when this percussion note is punched."
            } else {
                "No recording yet."
            },
            |ui| {
                if let Some(index) = found {
                    let mut name = self.document.samples[index].name.clone();
                    let looped = loop_enabled(&self.document.samples[index]);
                    let mut use_loop = looped;
                    let mut loop_start = self.document.samples[index].loop_start.max(0);
                    let mut loop_end = self.document.samples[index].loop_end.max(loop_start);
                    let mut edited = false;
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        edited |= ui.text_edit_singleline(&mut name).changed();
                    });
                    ui.horizontal(|ui| {
                        edited |= ui
                            .checkbox(&mut use_loop, "Loop")
                            .on_hover_text("Repeats from the start sample to the end sample.")
                            .changed();
                        if use_loop {
                            ui.label("Start");
                            edited |= ui
                                .add(egui::DragValue::new(&mut loop_start).range(0..=10_000_000))
                                .changed();
                            ui.label("End");
                            edited |= ui
                                .add(egui::DragValue::new(&mut loop_end).range(0..=10_000_000))
                                .changed();
                        }
                    });
                    if edited {
                        let sample = &mut self.document.samples[index];
                        sample.name = name;
                        if use_loop {
                            sample.loop_start = loop_start;
                            sample.loop_end = loop_end.max(loop_start);
                        } else {
                            sample.loop_start = -1;
                            sample.loop_end = -1;
                        }
                        self.touch();
                    }
                }
                ui.horizontal(|ui| {
                    load = ui
                        .button(if found.is_some() {
                            "Replace WAV…"
                        } else {
                            "Assign WAV…"
                        })
                        .on_hover_text("Choose a WAV for this percussion note.")
                        .clicked();
                    clear = ui
                        .add_enabled(found.is_some(), egui::Button::new("Clear"))
                        .on_hover_text(if found.is_some() {
                            "Remove the recording for this note."
                        } else {
                            "There is no recording to clear."
                        })
                        .clicked();
                });
            },
        );
        ui.add_space(4.0);
        if load {
            self.add_wav(true, Some(midi));
        }
        if clear {
            self.document
                .samples
                .retain(|sample| !(sample.drum && sample.root == midi));
            self.touch();
            self.tell(
                false,
                format!(
                    "Cleared the percussion sample for {}.",
                    editor_ui::note_text(midi)
                ),
            );
        }
    }

    fn scripts_page(&mut self, ui: &mut egui::Ui) {
        if self.document.scripts.is_empty() {
            editor_ui::hint_line(ui, "No scripts in this bundle yet.");
        }
        let mut remove = None;
        let count = self.document.scripts.len();
        editor_ui::columns_for(ui, 420.0, count, |ui, index| {
            ui.push_id(index, |ui| {
                let title = {
                    let name = self.document.scripts[index].name.trim();
                    if name.is_empty() {
                        "Script".to_string()
                    } else {
                        name.to_string()
                    }
                };
                editor_ui::section(
                    ui,
                    &title,
                    "Written back into the bundle when you save.",
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Name");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(
                                        &mut self.document.scripts[index].name,
                                    )
                                    .desired_width(ui.available_width()),
                                )
                                .changed()
                            {
                                self.touch();
                            }
                            let mut kind = self.document.scripts[index].kind;
                            egui::ComboBox::from_id_salt("script-kind")
                                .selected_text(script_kind_label(kind))
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut kind, ScriptKind::Import, "Import");
                                    ui.selectable_value(&mut kind, ScriptKind::Export, "Export");
                                });
                            if kind != self.document.scripts[index].kind {
                                self.document.scripts[index].kind = kind;
                                self.touch();
                            }
                        });
                        ui.label("Script");
                        if egui::TextEdit::multiline(&mut self.document.scripts[index].content)
                            .desired_rows(6)
                            .desired_width(ui.available_width())
                            .show(ui)
                            .response
                            .changed()
                        {
                            self.touch();
                        }
                        ui.add_space(4.0);
                        if ui
                            .button("Remove script")
                            .on_hover_text("Remove this script from the bundle.")
                            .clicked()
                        {
                            remove = Some(index);
                        }
                    },
                );
            });
            ui.add_space(f32::from(crate::theme::SPACE_SM));
        });
        if let Some(index) = remove {
            self.document.scripts.remove(index);
            self.touch();
        }
        ui.horizontal(|ui| {
            if ui
                .button("Add import script")
                .on_hover_text("A script that reads MIDI into a book.")
                .clicked()
            {
                self.document.scripts.push(InstrumentScript {
                    name: "Import".into(),
                    kind: ScriptKind::Import,
                    content: String::new(),
                });
                self.touch();
            }
            if ui
                .button("Add export script")
                .on_hover_text("A script that writes a book out to MIDI.")
                .clicked()
            {
                self.document.scripts.push(InstrumentScript {
                    name: "Export".into(),
                    kind: ScriptKind::Export,
                    content: String::new(),
                });
                self.touch();
            }
        });
    }

    fn select_sample(&mut self, index: Option<usize>) {
        self.sounds.confirm_remove = None;
        self.sounds.selected = index;
        self.sounds.name_focus = false;
        self.sounds.name_buf = index
            .and_then(|index| self.document.samples.get(index))
            .map(|sample| sample.name.clone())
            .unwrap_or_default();
    }

    fn set_range(&mut self, index: usize, lo: u8, hi: u8) {
        let Some(sample) = self.document.samples.get_mut(index) else {
            return;
        };
        if sample.drum {
            return;
        }
        if sample.mapped && sample.key_lo == lo && sample.key_hi == hi {
            return;
        }
        sample.key_lo = lo;
        sample.key_hi = hi;
        sample.mapped = true;
        self.touch();
    }

    fn ensure_sound_group(&mut self) {
        let groups = editor_sound_groups(&self.document.scale, &self.document.samples);
        if !groups.iter().any(|group| group == &self.sounds.group) {
            self.sounds.group = groups
                .into_iter()
                .next()
                .unwrap_or_else(|| "DEFAULT".into());
        }
    }

    fn touch(&mut self) {
        self.dirty = true;
        self.confirm_open = false;
    }

    fn tell(&mut self, problem: bool, text: impl Into<String>) {
        self.status_error = problem;
        self.status = text.into();
    }

    fn open_dialog(&mut self) {
        if self.dirty && !self.confirm_open {
            self.confirm_open = true;
            self.tell(
                true,
                "This instrument has unsaved edits. Open again to discard them.",
            );
            return;
        }
        self.confirm_open = false;
        let Some(path) = pick_file(
            "Open instrument",
            &[("Instrument bundle", &["instrumentbundle"][..])],
        ) else {
            return;
        };
        match Self::open(&path) {
            Ok(editor) => *self = editor,
            Err(err) => self.tell(true, format!("Could not open the bundle: {err}")),
        }
    }

    fn save_current(&mut self) {
        let Some(path) = self.path.clone() else {
            self.save_as_dialog();
            return;
        };
        self.write_to(&path);
    }

    fn save_as_dialog(&mut self) {
        let Some(path) = save_file(
            "Save instrument",
            &[("Instrument bundle", &["instrumentbundle"][..])],
            &bundle_file_name(&self.document.name),
        ) else {
            return;
        };
        let path = ensure_extension(path, "instrumentbundle");
        self.write_to(&path);
    }

    fn write_to(&mut self, path: &Path) {
        let omitted = self
            .document
            .samples
            .iter()
            .filter(|sample| !sample.drum && !sample.mapped)
            .count();
        match write_instrument_document(path, &self.document) {
            Ok(()) => {
                self.path = Some(path.to_path_buf());
                self.dirty = false;
                self.saved = Some(path.to_path_buf());
                let message = if omitted == 0 {
                    format!("Saved {}", path.display())
                } else {
                    format!(
                        "Saved {}. {omitted} samples without a range were left out of the file.",
                        path.display()
                    )
                };
                self.tell(false, message);
            }
            Err(err) => self.tell(true, format!("Could not save the bundle: {err}")),
        }
    }

    fn choose_picture(&mut self) {
        let Some(path) = pick_file("Instrument picture", &[("JPEG", &["jpg", "jpeg"][..])]) else {
            return;
        };
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.tell(true, format!("Could not read the picture: {err}"));
                return;
            }
        };
        if bytes.len() < 3 || bytes[0] != 0xFF || bytes[1] != 0xD8 || bytes[2] != 0xFF {
            self.tell(true, "The picture must be a JPEG.");
            return;
        }
        self.document.picture = Some(bytes);
        self.touch();
        self.tell(false, format!("Picture loaded from {}.", path.display()));
    }

    fn import_gamme(&mut self) {
        let Some(path) = pick_file("Import scale", &[("Scale", &["gamme"][..])]) else {
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                self.tell(true, format!("Could not read the scale: {err}"));
                return;
            }
        };
        match aprint_formats::read_gamme(&text) {
            Ok(scale) => {
                self.document.scale = scale;
                self.scale_editor.refresh();
                self.ensure_sound_group();
                self.touch();
                self.tell(
                    false,
                    format!("Replaced the scale from {}.", path.display()),
                );
            }
            Err(err) => self.tell(true, format!("Could not read the scale: {err}")),
        }
    }

    fn export_gamme(&mut self) {
        let Some(path) = save_file(
            "Save scale",
            &[("Scale", &["gamme"][..])],
            &format!("{}.gamme", self.document.scale.name()),
        ) else {
            return;
        };
        let path = ensure_extension(path, "gamme");
        let text = match aprint_formats::write_gamme(&self.document.scale) {
            Ok(text) => text,
            Err(err) => {
                self.tell(true, format!("Could not write the scale: {err}"));
                return;
            }
        };
        match std::fs::write(&path, text) {
            Ok(()) => self.tell(false, format!("Saved the scale to {}.", path.display())),
            Err(err) => self.tell(true, format!("Could not write the scale: {err}")),
        }
    }

    fn add_wav(&mut self, drum: bool, midi: Option<u8>) {
        let Some(path) = pick_file("Add WAV", &[("WAV", &["wav"][..])]) else {
            return;
        };
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.tell(true, format!("Could not read the WAV: {err}"));
                return;
            }
        };
        if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            self.tell(true, "The file is not a WAV.");
            return;
        }
        let stem = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .filter(|stem| !stem.is_empty());
        if drum {
            let midi = midi.unwrap_or(self.sounds.add_root);
            let name = stem.unwrap_or_else(|| format!("percussion {midi}"));
            let (loop_start, loop_end) = if self.sounds.add_loop {
                (self.sounds.add_loop_start, self.sounds.add_loop_end)
            } else {
                (-1, -1)
            };
            if let Some(index) = self
                .document
                .samples
                .iter()
                .position(|sample| sample.drum && sample.root == midi)
            {
                let sample = &mut self.document.samples[index];
                sample.name = name;
                sample.bytes = bytes;
                sample.loop_start = loop_start;
                sample.loop_end = loop_end;
            } else {
                self.document.samples.push(InstrumentSample {
                    name,
                    group: String::new(),
                    key_lo: midi,
                    key_hi: midi,
                    root: midi,
                    loop_start,
                    loop_end,
                    drum: true,
                    mapped: true,
                    bytes,
                });
            }
            self.touch();
            self.tell(
                false,
                format!(
                    "Assigned a percussion sample to {}.",
                    editor_ui::note_text(midi)
                ),
            );
            return;
        }
        let name = if self.sounds.add_name.trim().is_empty() {
            stem.unwrap_or_else(|| "sample".into())
        } else {
            self.sounds.add_name.trim().to_string()
        };
        let root = self.sounds.add_root;
        let (loop_start, loop_end) = if self.sounds.add_loop {
            (
                self.sounds.add_loop_start,
                self.sounds.add_loop_end.max(self.sounds.add_loop_start),
            )
        } else {
            (-1, -1)
        };
        let index = self.document.samples.len();
        self.document.samples.push(InstrumentSample {
            name,
            group: self.sounds.group.clone(),
            key_lo: root,
            key_hi: root,
            root,
            loop_start,
            loop_end,
            drum: false,
            mapped: true,
            bytes,
        });
        self.select_sample(Some(index));
        self.touch();
        self.tell(
            false,
            format!(
                "Added the sample on {}. Drag a range on the keys, or click a note on the scale.",
                self.sounds.group
            ),
        );
    }
}

fn loop_enabled(sample: &InstrumentSample) -> bool {
    sample.loop_start >= 0 && sample.loop_end >= sample.loop_start
}

fn percussion_notes(scale: &Scale) -> Vec<u8> {
    let mut seen = std::collections::HashSet::new();
    let mut notes = Vec::new();
    for track in scale.tracks() {
        if let TrackDef::Percussion { midi, .. } = track {
            if seen.insert(*midi) {
                notes.push(*midi);
            }
        }
    }
    notes
}

fn note_midi(track: &TrackDef) -> Option<u8> {
    match track {
        TrackDef::Note { midi, .. } => Some(*midi),
        _ => None,
    }
}

fn track_line(index: usize, track: &TrackDef) -> String {
    match track {
        TrackDef::Note {
            midi,
            pipe_stop_group,
        } => match pipe_stop_group {
            Some(group) if !group.is_empty() => {
                format!("{index:>3}  {}  {group}", editor_ui::note_text(*midi))
            }
            _ => format!("{index:>3}  {}", editor_ui::note_text(*midi)),
        },
        TrackDef::Percussion { midi, .. } => {
            format!("{index:>3}  Percussion  {}", editor_ui::note_text(*midi))
        }
        TrackDef::RegisterStart { group, stop, .. } => {
            format!("{index:>3}  Register on  {group} {stop}")
        }
        TrackDef::RegisterReset { group, .. } => format!("{index:>3}  Register off  {group}"),
        TrackDef::Silent => format!("{index:>3}  Empty"),
    }
}

fn page_purpose(page: Page) -> &'static str {
    match page {
        Page::General => "Name the instrument and attach its picture.",
        Page::Scale => {
            "Paper, pipe stops, and tracks. Saving the instrument stores this scale in the bundle."
        }
        Page::Sounds => "Choose which recording plays for each note.",
        Page::Drums => "One recording for each percussion note on the scale.",
        Page::Scripts => "Scripts kept in the bundle for MIDI import and export.",
    }
}

fn piano_bounds(scale: &Scale, samples: &[InstrumentSample], rows: &[usize]) -> (u8, u8) {
    let mut lo = 127u8;
    let mut hi = 0u8;
    let mut any = false;
    for track in scale.tracks() {
        if let TrackDef::Note { midi, .. } = track {
            any = true;
            lo = lo.min(*midi);
            hi = hi.max(*midi);
        }
    }
    for index in rows {
        let sample = &samples[*index];
        if !sample.mapped {
            continue;
        }
        any = true;
        lo = lo.min(sample.key_lo);
        hi = hi.max(sample.key_hi);
    }
    if !any || lo > hi {
        return (48, 72);
    }
    (lo.saturating_sub(2), hi.saturating_add(2).min(127))
}

fn midi_at(rect: egui::Rect, x: f32, lo: u8, hi: u8) -> u8 {
    let span = u16::from(hi.saturating_sub(lo)) + 1;
    let t = ((x - rect.min.x) / rect.width().max(1.0)).clamp(0.0, 0.999);
    let offset = (t * f32::from(span)) as u16;
    lo.saturating_add(u8::try_from(offset).unwrap_or(0)).min(hi)
}

fn paint_piano(
    painter: &egui::Painter,
    rect: egui::Rect,
    lo: u8,
    hi: u8,
    samples: &[InstrumentSample],
    rows: &[usize],
    selected: Option<usize>,
    marked: Option<u8>,
) {
    let keys = egui::Rect::from_min_max(egui::pos2(rect.min.x, rect.min.y + 32.0), rect.max);
    let span = u16::from(hi.saturating_sub(lo)) + 1;
    let key_w = keys.width() / f32::from(span);
    for offset in 0..span {
        let midi = lo.saturating_add(u8::try_from(offset).unwrap_or(0));
        let x = keys.min.x + f32::from(offset) * key_w;
        let key =
            egui::Rect::from_min_size(egui::pos2(x, keys.min.y), egui::vec2(key_w, keys.height()));
        let black = is_black_key(midi);
        painter.rect_filled(
            key,
            0.0,
            if black {
                egui::Color32::from_rgb(40, 40, 44)
            } else {
                egui::Color32::from_rgb(245, 244, 240)
            },
        );
    }
    for (lane, index) in rows.iter().enumerate() {
        let sample = &samples[*index];
        if !sample.mapped {
            continue;
        }
        let y = rect.min.y + 2.0 + (lane % 4) as f32 * 7.0;
        let x0 = keys.min.x + f32::from(u16::from(sample.key_lo.saturating_sub(lo))) * key_w;
        let x1 = keys.min.x + f32::from(u16::from(sample.key_hi.saturating_sub(lo)) + 1) * key_w;
        let bar =
            egui::Rect::from_min_max(egui::pos2(x0, y), egui::pos2(x1.max(x0 + 2.0), y + 6.0));
        painter.rect_filled(bar, 1.0, sample_color(*index));
        if selected == Some(*index) {
            painter.rect_stroke(
                bar,
                1.0,
                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(20, 20, 20)),
                egui::StrokeKind::Inside,
            );
        }
    }
    if let Some(midi) = marked {
        if (lo..=hi).contains(&midi) {
            let x = keys.min.x + f32::from(u16::from(midi - lo)) * key_w + key_w * 0.5;
            painter.line_segment(
                [egui::pos2(x, rect.min.y), egui::pos2(x, rect.max.y)],
                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(180, 40, 40)),
            );
        }
    }
}

fn is_black_key(midi: u8) -> bool {
    matches!(midi % 12, 1 | 3 | 6 | 8 | 10)
}

fn sample_color(index: usize) -> egui::Color32 {
    const COLORS: [egui::Color32; 4] = [
        egui::Color32::from_rgb(70, 110, 170),
        egui::Color32::from_rgb(46, 130, 86),
        egui::Color32::from_rgb(176, 104, 42),
        egui::Color32::from_rgb(126, 72, 150),
    ];
    COLORS[index % COLORS.len()]
}

fn script_kind_label(kind: ScriptKind) -> &'static str {
    match kind {
        ScriptKind::Import => "Import",
        ScriptKind::Export => "Export",
    }
}

/// Longest side of the picture shown on the general page.
const THUMBNAIL_MAX: u32 = 300;

struct PictureView {
    key: u64,
    texture: Option<egui::TextureHandle>,
}

struct Thumbnail {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

fn picture_key(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// Decode a JPEG and fit it inside [`THUMBNAIL_MAX`], keeping the aspect ratio.
/// A picture that is already smaller is left at its own size.
fn thumbnail_rgba(bytes: &[u8]) -> Result<Thumbnail, ()> {
    let image = image::load_from_memory(bytes).map_err(|_| ())?;
    let (width, height) = (image.width(), image.height());
    if width == 0 || height == 0 {
        return Err(());
    }
    let image = if width > THUMBNAIL_MAX || height > THUMBNAIL_MAX {
        let (width, height) = fit_edge(width, height, THUMBNAIL_MAX);
        image.resize_exact(width, height, image::imageops::FilterType::Triangle)
    } else {
        image
    };
    let rgba = image.to_rgba8();
    Ok(Thumbnail {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

fn fit_edge(width: u32, height: u32, max_edge: u32) -> (u32, u32) {
    if width >= height {
        let height = (u64::from(height) * u64::from(max_edge) / u64::from(width)).max(1) as u32;
        (max_edge, height)
    } else {
        let width = (u64::from(width) * u64::from(max_edge) / u64::from(height)).max(1) as u32;
        (width, max_edge)
    }
}

fn bundle_file_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, ' ' | '-' | '_') {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let out = out.trim();
    if out.is_empty() {
        "instrument.instrumentbundle".into()
    } else {
        format!("{out}.instrumentbundle")
    }
}

fn ensure_extension(path: PathBuf, extension: &str) -> PathBuf {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case(extension) => path,
        _ => {
            let mut name = path.into_os_string();
            name.push(".");
            name.push(extension);
            PathBuf::from(name)
        }
    }
}

fn pick_file(title: &str, filters: &[(&str, &[&str])]) -> Option<PathBuf> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (title, filters);
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut dialog = rfd::FileDialog::new().set_title(title);
        for (name, extensions) in filters {
            dialog = dialog.add_filter(*name, extensions);
        }
        dialog.pick_file()
    }
}

fn save_file(title: &str, filters: &[(&str, &[&str])], file_name: &str) -> Option<PathBuf> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (title, filters, file_name);
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut dialog = rfd::FileDialog::new()
            .set_title(title)
            .set_file_name(file_name);
        for (name, extensions) in filters {
            dialog = dialog.add_filter(*name, extensions);
        }
        dialog.save_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_jpeg(width: u32, height: u32, red: u8) -> Vec<u8> {
        let mut rgb = vec![0_u8; (width * height * 3) as usize];
        for pixel in rgb.chunks_exact_mut(3) {
            pixel[0] = red;
            pixel[1] = 16;
            pixel[2] = 16;
        }
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut bytes)
            .encode(&rgb, width, height, image::ExtendedColorType::Rgb8)
            .expect("jpeg");
        bytes
    }

    #[test]
    fn wide_jpeg_thumbnail_fits_the_preview() {
        let thumb = thumbnail_rgba(&encode_jpeg(600, 100, 220)).expect("decode");
        assert_eq!((thumb.width, thumb.height), (300, 50));
        assert_eq!(thumb.rgba.len(), 300 * 50 * 4);
        assert!(thumb.rgba[0] > 180);
    }

    #[test]
    fn tall_jpeg_thumbnail_fits_the_preview() {
        let thumb = thumbnail_rgba(&encode_jpeg(100, 600, 220)).expect("decode");
        assert_eq!((thumb.width, thumb.height), (50, 300));
    }

    #[test]
    fn small_jpeg_is_not_enlarged() {
        let thumb = thumbnail_rgba(&encode_jpeg(40, 20, 200)).expect("decode");
        assert_eq!((thumb.width, thumb.height), (40, 20));
    }

    #[test]
    fn corrupt_jpeg_is_not_a_thumbnail() {
        assert!(thumbnail_rgba(&[0xFF, 0xD8, 0xFF, 1, 2, 3]).is_err());
    }

    #[test]
    fn bundle_picture_decodes_at_its_own_size() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/repository/52_limonaire_fournier_-226381177.instrumentbundle");
        let doc = read_instrument_document(&path).expect("bundle");
        let bytes = doc.picture.expect("image.jpg");
        let thumb = thumbnail_rgba(&bytes).expect("jpeg");
        assert_eq!((thumb.width, thumb.height), (225, 300));
    }
}
