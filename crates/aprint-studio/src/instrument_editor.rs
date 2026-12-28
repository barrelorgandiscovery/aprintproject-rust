//! Instrument editor component.
//!
//! [`InstrumentEditor::ui`] is the panel: the File menu, general information,
//! the scale editor, melodic samples, percussion samples, and the bundle
//! scripts. The studio hosts that panel in a window and the panel follows the
//! studio language. [`crate::run_instrument_editor`] hosts the same panel in
//! its own frame, which carries the language menu.

use std::path::{Path, PathBuf};

use aprint_kernel::{Scale, TrackDef};
use aprint_repository::{
    editor_sound_groups, read_instrument_document, write_instrument_document, InstrumentDocument,
    InstrumentSample, InstrumentScript, RepoError, ScriptKind,
};
use eframe::egui;

use crate::editor_ui;
use crate::icons;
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
    view: crate::scale_view::ScaleView,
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
            view: crate::scale_view::ScaleView::new(),
        }
    }
}

/// Which frame is drawing the editor.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InstrumentWindow {
    /// Opened from the studio. Language follows the studio menu.
    Included,
    /// The editor's own frame. This window has the language menu.
    Standalone,
}

/// Arguments for adding one WAV to the open instrument.
#[derive(Clone, Debug, Default)]
pub struct SampleAdd {
    pub drum: bool,
    pub midi: Option<u8>,
    pub group: Option<String>,
    pub root: Option<u8>,
    pub key_lo: Option<u8>,
    pub key_hi: Option<u8>,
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
    /// Recent path waiting for a second click while the instrument is dirty.
    #[cfg(not(target_arch = "wasm32"))]
    pending_recent: Option<PathBuf>,
    /// Decoded picture for the general page. Dropped when the JPEG changes.
    picture_view: Option<PictureView>,
    #[cfg(not(target_arch = "wasm32"))]
    scale_pdf_open: bool,
    #[cfg(not(target_arch = "wasm32"))]
    scale_pdf_paper: aprint_print::Paper,
    #[cfg(not(target_arch = "wasm32"))]
    scale_pdf_orientation: aprint_print::Orientation,
}

impl InstrumentEditor {
    /// Opens one `.instrumentbundle`.
    pub fn open(path: &Path) -> Result<Self, RepoError> {
        let document = read_instrument_document(path)?;
        let mut editor = Self::from_document(document);
        editor.path = Some(path.to_path_buf());
        editor.status = format!("Opened {}", path.display());
        #[cfg(not(target_arch = "wasm32"))]
        crate::preferences::remember_instrument(path);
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
            #[cfg(not(target_arch = "wasm32"))]
            pending_recent: None,
            picture_view: None,
            #[cfg(not(target_arch = "wasm32"))]
            scale_pdf_open: false,
            #[cfg(not(target_arch = "wasm32"))]
            scale_pdf_paper: aprint_print::Paper::A4,
            #[cfg(not(target_arch = "wasm32"))]
            scale_pdf_orientation: aprint_print::Orientation::Portrait,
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

    pub fn document(&self) -> &InstrumentDocument {
        &self.document
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn set_description(&mut self, description: impl Into<String>) {
        self.document.description = description.into();
        self.touch();
    }

    /// Writes the bundle to `path`. The editor stays open on that file.
    pub fn save_to(&mut self, path: &Path) -> Result<(), String> {
        self.write_to(path);
        if self.dirty {
            Err(self.status.clone())
        } else {
            Ok(())
        }
    }

    /// Adds a WAV from disk. Melodic samples use `group`, `root`, and the key range.
    pub fn add_wav_from_path(&mut self, path: &Path, spec: SampleAdd) -> Result<usize, String> {
        let drum = spec.drum;
        let midi = spec.midi;
        let group = spec.group.as_deref();
        let root = spec.root;
        let key_lo = spec.key_lo;
        let key_hi = spec.key_hi;
        let bytes = std::fs::read(path).map_err(|err| err.to_string())?;
        if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return Err("not a WAV".into());
        }
        let stem = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .filter(|stem| !stem.is_empty())
            .unwrap_or_else(|| "sample".into());
        if drum {
            let midi = midi.or(root).unwrap_or(60);
            if let Some(index) = self
                .document
                .samples
                .iter()
                .position(|sample| sample.drum && sample.root == midi)
            {
                let sample = &mut self.document.samples[index];
                sample.name = stem;
                sample.bytes = bytes;
                self.touch();
                return Ok(index);
            }
            let index = self.document.samples.len();
            self.document.samples.push(InstrumentSample {
                name: stem,
                group: String::new(),
                key_lo: midi,
                key_hi: midi,
                root: midi,
                loop_start: -1,
                loop_end: -1,
                drum: true,
                mapped: true,
                bytes,
            });
            self.touch();
            return Ok(index);
        }
        let root = root.unwrap_or(60);
        let lo = key_lo.unwrap_or(root);
        let hi = key_hi.unwrap_or(root).max(lo);
        let group = group
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or("DEFAULT")
            .to_string();
        let index = self.document.samples.len();
        self.document.samples.push(InstrumentSample {
            name: stem,
            group,
            key_lo: lo,
            key_hi: hi,
            root,
            loop_start: -1,
            loop_end: -1,
            drum: false,
            mapped: true,
            bytes,
        });
        self.touch();
        Ok(index)
    }

    pub fn map_sample(&mut self, index: usize, key_lo: u8, key_hi: u8) -> Result<(), String> {
        if index >= self.document.samples.len() {
            return Err("no sample at that index".into());
        }
        if self.document.samples[index].drum {
            return Err("a percussion sample keeps its MIDI code".into());
        }
        self.set_range(index, key_lo, key_hi.max(key_lo));
        Ok(())
    }

    /// Draws the editor. File commands and the five pages live in this panel,
    /// so a host only has to give it a [`egui::Ui`].
    ///
    /// [`InstrumentWindow::Included`] leaves language to the studio menu.
    /// [`InstrumentWindow::Standalone`] puts Language on the right of this menu bar.
    pub fn ui(&mut self, ui: &mut egui::Ui, window: InstrumentWindow) {
        self.menu_bar(ui, window);
        self.file_status(ui);
        ui.add_space(f32::from(crate::theme::SPACE_LG));
        let text = crate::i18n::t();
        editor_ui::tab_bar(ui, |tabs| {
            for (page, icon, label) in [
                (Page::General, icons::GENERAL, text.page_general),
                (Page::Scale, icons::MUSICAL_SCALE, text.page_scale),
                (Page::Sounds, icons::SOUNDS, text.page_sounds),
                (Page::Drums, icons::DRUMS, text.page_drums),
                (Page::Scripts, icons::SCRIPTS, text.page_scripts),
            ] {
                if tabs.tab(self.page == page, icon, label).clicked() {
                    self.page = page;
                }
            }
        });
        editor_ui::hint_line(ui, page_purpose(self.page));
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
        #[cfg(not(target_arch = "wasm32"))]
        self.scale_pdf_window(ui.ctx());
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui, window: InstrumentWindow) {
        let mut open = false;
        let mut save = false;
        let mut save_as = false;
        #[cfg(not(target_arch = "wasm32"))]
        let mut recent = None;
        let can_save = self.dirty || self.path.is_none();
        let (open_key, save_key) = Self::file_accelerators(ui, window);
        let text = crate::i18n::t();
        let save_label = if self.path.is_none() {
            text.save_ellipsis
        } else {
            text.file_save
        };
        egui::MenuBar::new().ui(ui, |ui| {
            egui::Sides::new().show(
                ui,
                |ui| {
                    ui.menu_button(text.menu_file, |ui| {
                        if editor_ui::menu_command(
                            ui,
                            true,
                            icons::BUNDLE,
                            text.open,
                            Some(&crate::accelerators::OPEN),
                        )
                        .on_hover_text(open_hover(self.dirty, text))
                        .clicked()
                        {
                            open = true;
                        }
                        #[cfg(not(target_arch = "wasm32"))]
                        if let Some(path) = editor_ui::recent_menu(
                            ui,
                            icons::BUNDLE,
                            text.file_open_recent_instrument,
                            text.recent_empty_instruments,
                            &crate::preferences::recent_instruments(),
                        ) {
                            recent = Some(PathBuf::from(path));
                        }
                        if editor_ui::menu_command(
                            ui,
                            can_save,
                            icons::SAVE,
                            save_label,
                            Some(&crate::accelerators::SAVE),
                        )
                        .on_hover_text(save_hover(self.path.is_none(), self.dirty, text))
                        .clicked()
                        {
                            save = true;
                        }
                        if editor_ui::command_button(ui, icons::SAVE_AS, text.save_as)
                            .on_hover_text(text.hover_save_as)
                            .clicked()
                        {
                            save_as = true;
                        }
                        #[cfg(not(target_arch = "wasm32"))]
                        if editor_ui::command_button(
                            ui,
                            icons::MUSICAL_SCALE,
                            text.export_scale_pdf,
                        )
                        .on_hover_text(text.export_scale_pdf_hover)
                        .clicked()
                        {
                            self.scale_pdf_open = true;
                        }
                    });
                },
                |ui| {
                    if window == InstrumentWindow::Standalone {
                        crate::i18n::language_menu(ui);
                    }
                },
            );
        });
        self.apply_file_action(open || open_key, save || (save_key && can_save), save_as);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = recent {
            self.open_recent(&path);
        }
    }

    /// Open and Save when this editor owns the keyboard.
    /// A text field keeps the keys. The book window keeps them otherwise.
    fn file_accelerators(ui: &egui::Ui, window: InstrumentWindow) -> (bool, bool) {
        if ui.ctx().egui_wants_keyboard_input() {
            return (false, false);
        }
        let claim = match window {
            InstrumentWindow::Standalone => true,
            InstrumentWindow::Included => crate::accelerators::window_has_keyboard(ui),
        };
        if !claim {
            return (false, false);
        }
        ui.ctx()
            .input_mut(crate::accelerators::take_instrument_file)
    }

    /// Saved or unsaved, then the path. Open, Save, and Save as live in File.
    fn file_status(&self, ui: &mut egui::Ui) {
        if !self.dirty && self.path.is_none() {
            return;
        }
        let text = crate::i18n::t();
        if self.dirty {
            ui.colored_label(ui.visuals().warn_fg_color, text.unsaved_changes);
        } else {
            ui.weak(text.saved_word);
        }
        if let Some(path) = &self.path {
            ui.label(
                egui::RichText::new(path.display().to_string())
                    .small()
                    .weak(),
            );
        }
    }

    fn apply_file_action(&mut self, open: bool, save: bool, save_as: bool) {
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
        let text = crate::i18n::t();
        editor_ui::section(ui, text.identity, text.identity_hint, |ui| {
            ui.label(text.name);
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.document.name)
                        .desired_width(ui.available_width()),
                )
                .changed()
            {
                self.touch();
            }
            ui.label(text.description);
            if egui::TextEdit::multiline(&mut self.document.description)
                .desired_rows(4)
                .desired_width(ui.available_width())
                .show(ui)
                .response
                .changed()
            {
                self.touch();
            }
        });
    }

    fn glance_section(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        editor_ui::section(ui, text.glance, text.glance_hint, |ui| {
            let scale = &self.document.scale;
            let name = scale.name().to_string();
            ui.label(crate::i18n::fill(text.glance_scale, &[("name", &name)]));
            crate::instrument_pick::facts(ui, scale, true);
            ui.add_space(f32::from(crate::theme::SPACE_SM));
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
            let notes = notes.to_string();
            let drums = drums.to_string();
            let scripts = self.document.scripts.len().to_string();
            ui.label(crate::i18n::fill(text.glance_samples, &[("n", &notes)]));
            ui.label(crate::i18n::fill(text.glance_drums, &[("n", &drums)]));
            ui.label(crate::i18n::fill(text.glance_scripts, &[("n", &scripts)]));
        });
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
        let text = crate::i18n::t();
        editor_ui::section(ui, text.picture, text.picture_hint, |ui| {
            if let Some(texture) = &texture {
                let max_width = ui.available_width().min(THUMBNAIL_MAX as f32);
                ui.add(
                    egui::Image::from_texture(texture)
                        .max_width(max_width)
                        .max_height(THUMBNAIL_MAX as f32)
                        .fit_to_original_size(1.0)
                        .alt_text(text.picture_alt),
                );
                ui.add_space(f32::from(crate::theme::SPACE_SM));
            } else if has_picture {
                editor_ui::error_banner(ui, text.picture_broken);
            } else {
                editor_ui::hint_line(ui, text.no_picture);
            }
            ui.horizontal(|ui| {
                choose = editor_ui::primary_button(ui, true, text.choose_jpeg)
                    .on_hover_text(text.replace_picture)
                    .clicked();
                clear = ui
                    .add_enabled_ui(has_picture, |ui| {
                        editor_ui::danger_button(ui, text.remove_picture)
                    })
                    .inner
                    .on_hover_text(if has_picture {
                        text.remove_picture_hover
                    } else {
                        text.no_picture_to_remove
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
            self.tell(false, crate::i18n::t().removed_picture);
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
        let changed = self
            .scale_editor
            .ui_with_preface(ui, &mut self.document.scale, |ui| {
                let text = crate::i18n::t();
                editor_ui::section(ui, text.scale_file, text.scale_file_hint, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(
                            f32::from(crate::theme::SPACE_SM),
                            f32::from(crate::theme::SPACE_SM),
                        );
                        import = ui
                            .button(text.import_gamme)
                            .on_hover_text(text.import_gamme_hover)
                            .clicked();
                        export = ui
                            .button(text.save_gamme)
                            .on_hover_text(text.save_gamme_hover)
                            .clicked();
                        #[cfg(not(target_arch = "wasm32"))]
                        if ui
                            .button(text.export_scale_pdf)
                            .on_hover_text(text.export_scale_pdf_hover)
                            .clicked()
                        {
                            self.scale_pdf_open = true;
                        }
                    });
                });
                ui.add_space(f32::from(crate::theme::SPACE_LG));
            });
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
        let text = crate::i18n::t();
        editor_ui::section(ui, text.pipe_stop, text.sounds_scope, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = f32::from(crate::theme::SPACE_XS);
                ui.label(text.pipe_stop);
                egui::ComboBox::from_id_salt("sound-group")
                    .selected_text(&group)
                    .width(240.0)
                    .show_ui(ui, |ui| {
                        for key in &groups {
                            ui.selectable_value(&mut group, key.clone(), key);
                        }
                    });
            });
        });
        if group != self.sounds.group {
            self.sounds.group = group.clone();
            self.sounds.selected = None;
            self.sounds.name_focus = false;
            self.sounds.confirm_remove = None;
        }
        let stop = group;
        ui.add_space(f32::from(crate::theme::SPACE_LG));
        let rows: Vec<usize> = self
            .document
            .samples
            .iter()
            .enumerate()
            .filter(|(_, sample)| !sample.drum && sample.group == self.sounds.group)
            .map(|(index, _)| index)
            .collect();
        let frame = crate::i18n::fill(text.for_stop, &[("stop", &stop)]);
        let meaning = editor_ui::sound_group_hint(&stop);
        editor_ui::section(ui, &frame, &meaning, |ui| {
            self.keyboard_section(ui, &rows);
            ui.add_space(f32::from(crate::theme::SPACE_LG));
            self.sample_column(ui, &rows);
            ui.add_space(f32::from(crate::theme::SPACE_LG));
            self.add_sample_bar(ui);
        });
    }

    fn sample_column(&mut self, ui: &mut egui::Ui, rows: &[usize]) {
        let text = crate::i18n::t();
        editor_ui::section(ui, text.samples, text.samples_hint, |ui| {
            self.sample_list(ui, rows);
        });
    }

    fn keyboard_section(&mut self, ui: &mut egui::Ui, rows: &[usize]) {
        let text = crate::i18n::t();
        editor_ui::section(ui, text.keyboard, text.where_it_plays_hint, |ui| {
            self.piano(ui, rows);
            ui.add_space(f32::from(crate::theme::SPACE_SM));
            ui.strong(text.scale_drawing);
            editor_ui::hint_line(ui, text.scale_map_hint);
            ui.add_space(f32::from(crate::theme::SPACE_SM));
            self.scale_strip(ui);
        });
    }

    fn piano(&mut self, ui: &mut egui::Ui, rows: &[usize]) {
        let (lo, hi) = piano_bounds(&self.document.scale, &self.document.samples, rows);
        let whites = white_key_count(lo, hi).max(1);
        let available = ui.available_width().max(1.0);
        let width = available.max(whites as f32 * MIN_WHITE_KEY);
        let mut draw = |ui: &mut egui::Ui| self.piano_keys(ui, width, rows);
        if width > available + 1.0 {
            egui::ScrollArea::horizontal()
                .id_salt("sound-piano")
                .scroll_source(egui::scroll_area::ScrollSource {
                    // Dragging a key marks a note. Scrolling stays on the bar and the wheel.
                    drag: egui::scroll_area::DragScroll::Never,
                    ..Default::default()
                })
                .show(ui, draw);
        } else {
            draw(ui);
        }
        let marked = self
            .sounds
            .marked
            .map(editor_ui::note_text)
            .unwrap_or_else(|| crate::i18n::t().no_note.into());
        editor_ui::hint_line(
            ui,
            &crate::i18n::fill(crate::i18n::t().marked_note, &[("marked", &marked)]),
        );
    }

    fn piano_keys(&mut self, ui: &mut egui::Ui, width: f32, rows: &[usize]) {
        let (lo, hi) = piano_bounds(&self.document.scale, &self.document.samples, rows);
        let (rect, mut response) = ui.allocate_exact_size(
            egui::vec2(width, PIANO_HEIGHT),
            egui::Sense::click_and_drag(),
        );
        let keys = layout_piano(rect, lo, hi);
        if ui.is_rect_visible(rect) {
            paint_piano(
                ui.painter(),
                rect,
                &keys,
                &self.document.samples,
                rows,
                self.sounds.selected,
                self.sounds.marked,
            );
        }
        if let Some(pos) = response.hover_pos() {
            if let Some(midi) = midi_on_piano(&keys, pos) {
                response = response.on_hover_text(editor_ui::note_text(midi));
            }
        }
        let at = response.interact_pointer_pos().and_then(|pos| {
            if response.dragged() || response.drag_started() {
                midi_for_pointer(&keys, pos)
            } else {
                midi_on_piano(&keys, pos)
            }
        });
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
    }

    fn sample_list(&mut self, ui: &mut egui::Ui, rows: &[usize]) {
        let mut pick = None;
        egui::ScrollArea::vertical()
            .id_salt("sound-samples")
            .max_height(180.0)
            .show(ui, |ui| {
                if rows.is_empty() {
                    editor_ui::hint_line(ui, crate::i18n::t().no_samples_here);
                    return;
                }
                for index in rows {
                    let sample = &self.document.samples[*index];
                    let text = crate::i18n::t();
                    let range = if sample.mapped {
                        format!(
                            "{}–{}",
                            editor_ui::note_text(sample.key_lo),
                            editor_ui::note_text(sample.key_hi)
                        )
                    } else {
                        text.no_range.to_string()
                    };
                    let root = editor_ui::note_text(sample.root);
                    let label = crate::i18n::fill(
                        text.sample_row,
                        &[
                            ("name", sample.name.as_str()),
                            ("range", range.as_str()),
                            ("root", root.as_str()),
                        ],
                    );
                    if ui
                        .selectable_label(self.sounds.selected == Some(*index), label)
                        .clicked()
                    {
                        pick = Some(*index);
                    }
                }
            });
        if rows.is_empty() {
            return;
        }
        if let Some(index) = pick {
            self.select_sample(Some(index));
        }
        let Some(index) = self.sounds.selected else {
            editor_ui::hint_line(ui, crate::i18n::t().select_sample);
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
        let text = crate::i18n::t();
        let title = if self.document.samples[index].name.is_empty() {
            text.selected_sample.to_string()
        } else {
            self.document.samples[index].name.clone()
        };
        editor_ui::section(ui, &title, text.recording_plays, |ui| {
            ui.horizontal(|ui| {
                ui.label(text.name);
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
                ui.label(text.root).on_hover_text(text.root_hover);
                edited |= ui
                    .add(egui::DragValue::new(&mut root).range(0..=127))
                    .changed();
                ui.label(editor_ui::note_text(root));
            });
            ui.horizontal(|ui| {
                ui.label(text.from_note);
                edited |= ui
                    .add(egui::DragValue::new(&mut key_lo).range(0..=127))
                    .changed();
                ui.label(editor_ui::note_text(key_lo));
                ui.label(text.to_note);
                edited |= ui
                    .add(egui::DragValue::new(&mut key_hi).range(0..=127))
                    .changed();
                ui.label(editor_ui::note_text(key_hi));
                edited |= ui
                    .checkbox(&mut mapped, text.use_range)
                    .on_hover_text(text.use_range_hover)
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
                    .checkbox(&mut use_loop, text.loop_label)
                    .on_hover_text(text.loop_hover)
                    .changed();
                if use_loop {
                    ui.label(text.loop_start)
                        .on_hover_text(text.loop_start_hover);
                    edited |= ui
                        .add(egui::DragValue::new(&mut loop_start).range(0..=10_000_000))
                        .changed();
                    ui.label(text.loop_end).on_hover_text(text.loop_end_hover);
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
                ui.label(text.pipe_stop)
                    .on_hover_text(text.move_sample_hover);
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
                    .button(text.clear_range)
                    .on_hover_text(text.clear_range_hover)
                    .clicked();
                remove = ui
                    .button(if confirming {
                        text.remove_this_sample
                    } else {
                        text.remove_sample
                    })
                    .on_hover_text(if confirming {
                        text.remove_sample_confirm_hover
                    } else {
                        text.remove_sample_ask_hover
                    })
                    .clicked();
            });
            if clear {
                self.sounds.confirm_remove = None;
                self.document.samples[index].mapped = false;
                self.touch();
                self.tell(false, text.cleared_range);
            }
            if remove {
                if confirming {
                    self.document.samples.remove(index);
                    self.select_sample(None);
                    self.touch();
                    self.tell(false, text.removed_sample);
                } else {
                    self.sounds.confirm_remove = Some(index);
                    self.tell(true, text.confirm_remove_sample);
                }
            }
        });
    }

    fn add_sample_bar(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        editor_ui::section(ui, text.new_sample, text.new_sample_hint, |ui| {
            ui.horizontal(|ui| {
                ui.label(text.name);
                ui.text_edit_singleline(&mut self.sounds.add_name);
                ui.label(text.root).on_hover_text(text.root_hover);
                ui.add(egui::DragValue::new(&mut self.sounds.add_root).range(0..=127));
                ui.label(editor_ui::note_text(self.sounds.add_root));
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.sounds.add_loop, text.loop_label)
                    .on_hover_text(text.loop_hover);
                if self.sounds.add_loop {
                    ui.label(text.loop_start);
                    ui.add(
                        egui::DragValue::new(&mut self.sounds.add_loop_start).range(0..=10_000_000),
                    );
                    ui.label(text.loop_end);
                    ui.add(
                        egui::DragValue::new(&mut self.sounds.add_loop_end).range(0..=10_000_000),
                    );
                }
            });
            if ui
                .button(text.add_wav)
                .on_hover_text(text.add_wav_hover)
                .clicked()
            {
                self.add_wav(false, None);
            }
        });
    }

    fn scale_strip(&mut self, ui: &mut egui::Ui) {
        let selected = self.marked_track();
        let hit = self.sounds.view.show(
            ui,
            &self.document.scale,
            selected,
            "instrument-scale-drawing",
        );
        if let Some(index) = hit.hovered {
            self.sounds.marked = self
                .document
                .scale
                .tracks()
                .get(index)
                .and_then(crate::scale_view::note_midi);
        }
        if let Some(index) = hit.clicked {
            let midi = self
                .document
                .scale
                .tracks()
                .get(index)
                .and_then(crate::scale_view::note_midi);
            self.apply_strip_click(midi);
        }
    }

    fn marked_track(&self) -> Option<usize> {
        let midi = self.sounds.marked?;
        self.document
            .scale
            .tracks()
            .iter()
            .position(|track| crate::scale_view::note_midi(track) == Some(midi))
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
            editor_ui::hint_line(ui, crate::i18n::t().no_percussion);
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
            let text = crate::i18n::t();
            editor_ui::section(ui, text.not_on_scale, text.not_on_scale_hint, |ui| {
                for index in extras.into_iter().rev() {
                    let name = self.document.samples[index].name.clone();
                    let root = self.document.samples[index].root;
                    ui.horizontal(|ui| {
                        ui.label(format!("{name}  {}", editor_ui::note_text(root)));
                        if ui
                            .button(text.remove)
                            .on_hover_text(text.delete_recording)
                            .clicked()
                        {
                            self.document.samples.remove(index);
                            self.touch();
                        }
                    });
                }
            });
        }
    }

    fn drum_row(&mut self, ui: &mut egui::Ui, midi: u8) {
        ui.push_id(midi, |ui| self.drum_row_inner(ui, midi));
    }

    fn drum_row_inner(&mut self, ui: &mut egui::Ui, midi: u8) {
        let text = crate::i18n::t();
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
                text.plays_when_punched
            } else {
                text.no_recording_yet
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
                        ui.label(text.name);
                        edited |= ui.text_edit_singleline(&mut name).changed();
                    });
                    ui.horizontal(|ui| {
                        edited |= ui
                            .checkbox(&mut use_loop, text.loop_label)
                            .on_hover_text(text.loop_hover)
                            .changed();
                        if use_loop {
                            ui.label(text.loop_start);
                            edited |= ui
                                .add(egui::DragValue::new(&mut loop_start).range(0..=10_000_000))
                                .changed();
                            ui.label(text.loop_end);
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
                            text.replace_wav
                        } else {
                            text.assign_wav
                        })
                        .on_hover_text(text.assign_wav_hover)
                        .clicked();
                    clear = ui
                        .add_enabled(found.is_some(), egui::Button::new(text.clear))
                        .on_hover_text(if found.is_some() {
                            text.clear_recording_hover
                        } else {
                            text.nothing_to_clear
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
            let note = editor_ui::note_text(midi);
            self.tell(
                false,
                crate::i18n::fill(crate::i18n::t().cleared_percussion, &[("note", &note)]),
            );
        }
    }

    fn scripts_page(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        if self.document.scripts.is_empty() {
            editor_ui::hint_line(ui, text.no_scripts);
        }
        let mut remove = None;
        let count = self.document.scripts.len();
        for index in 0..count {
            if index > 0 {
                ui.add_space(f32::from(crate::theme::SPACE_LG));
            }
            ui.push_id(index, |ui| {
                let title = script_title(&self.document.scripts[index].name);
                editor_ui::section(ui, &title, text.script_hint, |ui| {
                    if self.script_fields(ui, index) {
                        remove = Some(index);
                    }
                });
            });
        }
        if let Some(index) = remove {
            self.document.scripts.remove(index);
            self.touch();
        }
        if count > 0 {
            ui.add_space(f32::from(crate::theme::SPACE_LG));
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(text.add_import_script)
                .on_hover_text(text.add_import_hover)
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
                .button(text.add_export_script)
                .on_hover_text(text.add_export_hover)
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

    /// Name, how the script is used, then the source. Remove sits under that.
    fn script_fields(&mut self, ui: &mut egui::Ui, index: usize) -> bool {
        let text = crate::i18n::t();
        tight_field(ui, text.name, |ui| {
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.document.scripts[index].name)
                        .clip_text(true)
                        .desired_width(ui.available_width()),
                )
                .changed()
            {
                self.touch();
            }
        });
        tight_field(ui, text.script_use, |ui| {
            let mut kind = self.document.scripts[index].kind;
            egui::ComboBox::from_id_salt("script-kind")
                .selected_text(script_kind_label(kind))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut kind, ScriptKind::Import, text.import);
                    ui.selectable_value(&mut kind, ScriptKind::Export, text.export);
                });
            if kind != self.document.scripts[index].kind {
                self.document.scripts[index].kind = kind;
                self.touch();
            }
        });
        tight_field(ui, text.script_body, |ui| {
            if script_source(ui, &mut self.document.scripts[index].content) {
                self.touch();
            }
        });
        ui.add_space(f32::from(crate::theme::SPACE_MD));
        editor_ui::danger_button(ui, text.remove_script)
            .on_hover_text(text.remove_script_hover)
            .clicked()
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
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.pending_recent = None;
        }
    }

    fn tell(&mut self, problem: bool, text: impl Into<String>) {
        self.status_error = problem;
        self.status = text.into();
    }

    /// Opens a bundle from the recent list. Unsaved edits need a second click
    /// on that same path. A path that is gone leaves the list.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_recent(&mut self, path: &Path) {
        if self.dirty && self.pending_recent.as_deref() != Some(path) {
            self.confirm_open = true;
            self.pending_recent = Some(path.to_path_buf());
            self.tell(true, crate::i18n::t().unsaved_open_recent);
            return;
        }
        self.confirm_open = false;
        self.pending_recent = None;
        if !path.is_file() {
            if let Some(stored) = path.to_str() {
                crate::preferences::forget_instrument(stored);
            }
            self.tell(
                true,
                crate::i18n::fill(
                    crate::i18n::t().could_not_open_bundle,
                    &[("err", crate::i18n::t().recent_missing)],
                ),
            );
            return;
        }
        match Self::open(path) {
            Ok(editor) => *self = editor,
            Err(err) => {
                let err = err.to_string();
                self.tell(
                    true,
                    crate::i18n::fill(crate::i18n::t().could_not_open_bundle, &[("err", &err)]),
                );
            }
        }
    }

    fn open_dialog(&mut self) {
        if self.dirty && !self.confirm_open {
            self.confirm_open = true;
            #[cfg(not(target_arch = "wasm32"))]
            {
                self.pending_recent = None;
            }
            self.tell(true, crate::i18n::t().unsaved_open);
            return;
        }
        self.confirm_open = false;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.pending_recent = None;
        }
        let text = crate::i18n::t();
        let Some(path) = pick_file(
            text.dialog_open_instrument,
            &[(text.filter_bundle, &["instrumentbundle"][..])],
        ) else {
            return;
        };
        match Self::open(&path) {
            Ok(editor) => *self = editor,
            Err(err) => {
                let err = err.to_string();
                self.tell(
                    true,
                    crate::i18n::fill(crate::i18n::t().could_not_open_bundle, &[("err", &err)]),
                );
            }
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
        let text = crate::i18n::t();
        let Some(path) = save_file(
            text.dialog_save_instrument,
            &[(text.filter_bundle, &["instrumentbundle"][..])],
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
                #[cfg(not(target_arch = "wasm32"))]
                crate::preferences::remember_instrument(path);
                self.path = Some(path.to_path_buf());
                self.dirty = false;
                self.saved = Some(path.to_path_buf());
                let shown = path.display().to_string();
                let omitted_text = omitted.to_string();
                let message = if omitted == 0 {
                    crate::i18n::fill(crate::i18n::t().saved_path, &[("path", &shown)])
                } else {
                    crate::i18n::fill(
                        crate::i18n::t().saved_bundle_omitted,
                        &[("path", &shown), ("omitted", &omitted_text)],
                    )
                };
                self.tell(false, message);
            }
            Err(err) => {
                let err = err.to_string();
                self.tell(
                    true,
                    crate::i18n::fill(crate::i18n::t().could_not_save_bundle, &[("err", &err)]),
                );
            }
        }
    }

    fn choose_picture(&mut self) {
        let text = crate::i18n::t();
        let Some(path) = pick_file(
            text.dialog_picture,
            &[(text.filter_jpeg, &["jpg", "jpeg"][..])],
        ) else {
            return;
        };
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                let err = err.to_string();
                self.tell(
                    true,
                    crate::i18n::fill(crate::i18n::t().could_not_read_picture, &[("err", &err)]),
                );
                return;
            }
        };
        if bytes.len() < 3 || bytes[0] != 0xFF || bytes[1] != 0xD8 || bytes[2] != 0xFF {
            self.tell(true, crate::i18n::t().picture_must_be_jpeg);
            return;
        }
        self.document.picture = Some(bytes);
        self.touch();
        let shown = path.display().to_string();
        self.tell(
            false,
            crate::i18n::fill(crate::i18n::t().picture_loaded, &[("path", &shown)]),
        );
    }

    fn import_gamme(&mut self) {
        let text = crate::i18n::t();
        let Some(path) = pick_file(
            text.dialog_import_scale,
            &[(text.filter_scale, &["gamme"][..])],
        ) else {
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                let err = err.to_string();
                self.tell(
                    true,
                    crate::i18n::fill(crate::i18n::t().could_not_read_scale, &[("err", &err)]),
                );
                return;
            }
        };
        match aprint_formats::read_gamme(&text) {
            Ok(scale) => {
                self.document.scale = scale;
                self.scale_editor.refresh();
                self.ensure_sound_group();
                self.touch();
                let shown = path.display().to_string();
                self.tell(
                    false,
                    crate::i18n::fill(crate::i18n::t().replaced_scale, &[("path", &shown)]),
                );
            }
            Err(err) => {
                let err = err.to_string();
                self.tell(
                    true,
                    crate::i18n::fill(crate::i18n::t().could_not_read_scale, &[("err", &err)]),
                );
            }
        }
    }

    fn export_gamme(&mut self) {
        let text = crate::i18n::t();
        let Some(path) = save_file(
            text.save_scale,
            &[(text.filter_scale, &["gamme"][..])],
            &format!("{}.gamme", self.document.scale.name()),
        ) else {
            return;
        };
        let path = ensure_extension(path, "gamme");
        let text = match aprint_formats::write_gamme(&self.document.scale) {
            Ok(text) => text,
            Err(err) => {
                let err = err.to_string();
                self.tell(
                    true,
                    crate::i18n::fill(crate::i18n::t().could_not_write_scale, &[("err", &err)]),
                );
                return;
            }
        };
        match std::fs::write(&path, text) {
            Ok(()) => {
                let shown = path.display().to_string();
                self.tell(
                    false,
                    crate::i18n::fill(crate::i18n::t().saved_scale_to, &[("path", &shown)]),
                );
            }
            Err(err) => {
                let err = err.to_string();
                self.tell(
                    true,
                    crate::i18n::fill(crate::i18n::t().could_not_write_scale, &[("err", &err)]),
                );
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn scale_pdf_window(&mut self, ctx: &egui::Context) {
        if !self.scale_pdf_open {
            return;
        }
        let mut open = true;
        let text = crate::i18n::t();
        let paper = self.scale_pdf_paper;
        let orientation = self.scale_pdf_orientation;
        let notice = match aprint_print::plan_scale(&self.document.scale, paper, orientation) {
            Ok(_) => ScalePdfNotice::Ready(text.scale_pdf_real.into()),
            Err(aprint_print::PrintError::ScaleDoesNotFit(fit)) => {
                ScalePdfNotice::Blocked(scale_pdf_too_big(&fit))
            }
            Err(err) => ScalePdfNotice::Blocked(crate::i18n::fill(
                text.pdf_unusable,
                &[("err", &err.to_string())],
            )),
        };
        let can_export = matches!(notice, ScalePdfNotice::Ready(_));
        crate::theme::floating(text.dialog_export_scale_pdf, ctx)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                if let ScalePdfNotice::Blocked(message) = &notice {
                    editor_ui::error_banner(ui, message);
                }
                editor_ui::section(ui, text.pdf_page, text.scale_pdf_hint, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = f32::from(crate::theme::SPACE_XS);
                        ui.label(text.pdf_paper);
                        egui::ComboBox::from_id_salt("scale-pdf-paper")
                            .selected_text(self.scale_pdf_paper.label())
                            .show_ui(ui, |ui| {
                                for paper in aprint_print::Paper::ALL {
                                    ui.selectable_value(
                                        &mut self.scale_pdf_paper,
                                        paper,
                                        paper.label(),
                                    );
                                }
                            });
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = f32::from(crate::theme::SPACE_XS);
                        ui.label(text.pdf_orientation);
                        let orientation =
                            if self.scale_pdf_orientation == aprint_print::Orientation::Portrait {
                                text.pdf_portrait
                            } else {
                                text.pdf_landscape
                            };
                        egui::ComboBox::from_id_salt("scale-pdf-orientation")
                            .selected_text(orientation)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.scale_pdf_orientation,
                                    aprint_print::Orientation::Portrait,
                                    text.pdf_portrait,
                                );
                                ui.selectable_value(
                                    &mut self.scale_pdf_orientation,
                                    aprint_print::Orientation::Landscape,
                                    text.pdf_landscape,
                                );
                            });
                    });
                    if let ScalePdfNotice::Ready(message) = &notice {
                        ui.label(message);
                    }
                });
                ui.add_space(f32::from(crate::theme::SPACE_MD));
                ui.horizontal(|ui| {
                    let export = editor_ui::primary_button(ui, can_export, text.export_button);
                    let export = if can_export {
                        export
                    } else if let ScalePdfNotice::Blocked(message) = &notice {
                        export.on_disabled_hover_text(message)
                    } else {
                        export
                    };
                    if export.clicked() {
                        self.scale_pdf_open = false;
                        self.export_scale_pdf();
                    }
                    if ui.button(text.cancel).clicked() {
                        self.scale_pdf_open = false;
                    }
                });
            });
        if !open {
            self.scale_pdf_open = false;
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn export_scale_pdf(&mut self) {
        let text = crate::i18n::t();
        let Some(path) = save_file(
            text.dialog_export_scale_pdf,
            &[(text.filter_pdf, &["pdf"][..])],
            &format!("{}.pdf", self.document.scale.name()),
        ) else {
            return;
        };
        let path = ensure_extension(path, "pdf");
        let options = aprint_print::ScalePrintOptions {
            paper: self.scale_pdf_paper,
            orientation: self.scale_pdf_orientation,
            copy: scale_print_copy(),
        };
        match aprint_print::export_scale_pdf(&self.document.scale, &options) {
            Ok(bytes) => match std::fs::write(&path, bytes) {
                Ok(()) => {
                    let shown = path.display().to_string();
                    self.tell(
                        false,
                        crate::i18n::fill(crate::i18n::t().saved_scale_pdf, &[("path", &shown)]),
                    );
                }
                Err(err) => {
                    let err = err.to_string();
                    self.tell(
                        true,
                        crate::i18n::fill(
                            crate::i18n::t().could_not_write_scale_pdf,
                            &[("err", &err)],
                        ),
                    );
                }
            },
            Err(err) => {
                let err = err.to_string();
                self.tell(
                    true,
                    crate::i18n::fill(crate::i18n::t().could_not_write_scale_pdf, &[("err", &err)]),
                );
            }
        }
    }

    fn add_wav(&mut self, drum: bool, midi: Option<u8>) {
        let text = crate::i18n::t();
        let Some(path) = pick_file(text.add_wav, &[(text.filter_wav, &["wav"][..])]) else {
            return;
        };
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                let err = err.to_string();
                self.tell(
                    true,
                    crate::i18n::fill(crate::i18n::t().could_not_read_wav, &[("err", &err)]),
                );
                return;
            }
        };
        if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            self.tell(true, crate::i18n::t().not_a_wav);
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
            let note = editor_ui::note_text(midi);
            self.tell(
                false,
                crate::i18n::fill(crate::i18n::t().assigned_percussion, &[("note", &note)]),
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
        let group = self.sounds.group.clone();
        self.tell(
            false,
            crate::i18n::fill(crate::i18n::t().added_sample_on, &[("group", &group)]),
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

fn open_hover(dirty: bool, text: &crate::i18n::Text) -> &str {
    if dirty {
        text.hover_open_dirty
    } else {
        text.hover_open
    }
}

fn save_hover(needs_path: bool, dirty: bool, text: &crate::i18n::Text) -> &str {
    if needs_path {
        text.hover_save_where
    } else if dirty {
        text.hover_save_write
    } else {
        text.hover_save_nothing
    }
}

fn page_purpose(page: Page) -> &'static str {
    let text = crate::i18n::t();
    match page {
        Page::General => text.purpose_general,
        Page::Scale => text.purpose_scale,
        Page::Sounds => text.purpose_sounds,
        Page::Drums => text.purpose_drums,
        Page::Scripts => text.purpose_scripts,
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

/// White keys stay wide enough to read a note name. A wider keyboard scrolls.
const MIN_WHITE_KEY: f32 = 28.0;
const PIANO_HEIGHT: f32 = 104.0;
/// Cursor on the key under the pointer. Not a sample range.
const MARKED_KEY: egui::Color32 = egui::Color32::from_rgb(180, 40, 40);

struct PianoKey {
    midi: u8,
    rect: egui::Rect,
    black: bool,
}

/// Include the white keys a black key sits on, so a sharp is never a lone block.
fn seated_span(lo: u8, hi: u8) -> (u8, u8) {
    let lo = if is_black_key(lo) {
        lo.saturating_sub(1)
    } else {
        lo
    };
    let hi = if is_black_key(hi) {
        hi.saturating_add(1).min(127)
    } else {
        hi
    };
    (lo, hi)
}

fn white_key_count(lo: u8, hi: u8) -> usize {
    let (lo, hi) = seated_span(lo, hi);
    (lo..=hi).filter(|midi| !is_black_key(*midi)).count()
}

fn layout_piano(rect: egui::Rect, lo: u8, hi: u8) -> Vec<PianoKey> {
    let (lo, hi) = seated_span(lo, hi);
    if lo > hi || rect.width() < 1.0 || rect.height() < 1.0 {
        return Vec::new();
    }
    let whites: Vec<u8> = (lo..=hi).filter(|midi| !is_black_key(*midi)).collect();
    if whites.is_empty() {
        return Vec::new();
    }
    let white_w = rect.width() / whites.len() as f32;
    let black_w = (white_w * 0.58).clamp(4.0, white_w * 0.72);
    let black_h = rect.height() * 0.62;
    let mut keys = Vec::with_capacity(usize::from(hi - lo) + 1);
    for (index, midi) in whites.iter().copied().enumerate() {
        let x = rect.min.x + index as f32 * white_w;
        let width = if index + 1 == whites.len() {
            (rect.right() - x).max(1.0)
        } else {
            (white_w - 1.0).max(1.0)
        };
        keys.push(PianoKey {
            midi,
            rect: egui::Rect::from_min_size(
                egui::pos2(x, rect.min.y),
                egui::vec2(width, rect.height()),
            ),
            black: false,
        });
    }
    for midi in lo..=hi {
        if !is_black_key(midi) {
            continue;
        }
        let Some(prev_index) = whites.iter().position(|white| *white + 1 == midi) else {
            continue;
        };
        let boundary = rect.min.x + (prev_index as f32 + 1.0) * white_w;
        let mut x = boundary - black_w * 0.5;
        let mut width = black_w;
        if x < rect.left() {
            width -= rect.left() - x;
            x = rect.left();
        }
        if x + width > rect.right() {
            width = rect.right() - x;
        }
        if width < 1.0 {
            continue;
        }
        keys.push(PianoKey {
            midi,
            rect: egui::Rect::from_min_size(egui::pos2(x, rect.min.y), egui::vec2(width, black_h)),
            black: true,
        });
    }
    keys
}

fn midi_on_piano(keys: &[PianoKey], pos: egui::Pos2) -> Option<u8> {
    if let Some(key) = keys
        .iter()
        .filter(|key| key.black)
        .find(|key| key.rect.contains(pos))
    {
        return Some(key.midi);
    }
    keys.iter()
        .filter(|key| !key.black)
        .find(|key| key.rect.contains(pos))
        .map(|key| key.midi)
}

fn midi_for_pointer(keys: &[PianoKey], pos: egui::Pos2) -> Option<u8> {
    if let Some(midi) = midi_on_piano(keys, pos) {
        return Some(midi);
    }
    let whites: Vec<_> = keys.iter().filter(|key| !key.black).collect();
    let first = whites.first()?;
    if pos.x <= first.rect.left() {
        return Some(first.midi);
    }
    for key in &whites {
        if pos.x >= key.rect.left() && pos.x < key.rect.right() + 1.0 {
            return Some(key.midi);
        }
    }
    whites.last().map(|key| key.midi)
}

fn paint_piano(
    painter: &egui::Painter,
    rect: egui::Rect,
    keys: &[PianoKey],
    samples: &[InstrumentSample],
    rows: &[usize],
    selected: Option<usize>,
    marked: Option<u8>,
) {
    painter.rect_filled(rect, 0.0, crate::theme::PANEL);
    for key in keys.iter().filter(|key| !key.black) {
        painter.rect_filled(key.rect, 0.0, crate::theme::FIELD);
        painter.rect_stroke(
            key.rect,
            0.0,
            egui::Stroke::new(1.0_f32, crate::theme::STROKE),
            egui::StrokeKind::Inside,
        );
        if let Some((index, chosen)) = covering(samples, rows, selected, key.midi) {
            painter.rect_filled(white_range_bar(key, chosen), 0.0, sample_color(index));
        }
        if let Some(label) = white_caption(key.midi, key.rect.width()) {
            let size = if key.rect.width() >= 48.0 { 14.0 } else { 12.0 };
            painter.text(
                egui::pos2(
                    key.rect.center().x,
                    key.rect.bottom() - f32::from(crate::theme::SPACE_XS),
                ),
                egui::Align2::CENTER_BOTTOM,
                label,
                egui::FontId::new(size, egui::FontFamily::Proportional),
                crate::theme::TEXT,
            );
        }
    }
    for key in keys.iter().filter(|key| key.black) {
        painter.rect_filled(key.rect, 0.0, crate::theme::TEXT);
        if let Some((index, chosen)) = covering(samples, rows, selected, key.midi) {
            painter.rect_filled(black_range_bar(key, chosen), 0.0, sample_color(index));
        }
    }
    if let Some(index) = selected {
        let color = sample_color(index);
        for key in keys
            .iter()
            .filter(|key| key_in_sample(samples, index, key.midi))
        {
            painter.rect_stroke(
                key.rect,
                0.0,
                egui::Stroke::new(2.0_f32, color),
                egui::StrokeKind::Inside,
            );
        }
    }
    if let Some(midi) = marked {
        if let Some(key) = keys.iter().find(|key| key.midi == midi) {
            painter.rect_stroke(
                key.rect,
                0.0,
                egui::Stroke::new(2.0_f32, MARKED_KEY),
                egui::StrokeKind::Inside,
            );
        }
    }
}

fn covering(
    samples: &[InstrumentSample],
    rows: &[usize],
    selected: Option<usize>,
    midi: u8,
) -> Option<(usize, bool)> {
    let mut other = None;
    for index in rows {
        if !key_in_sample(samples, *index, midi) {
            continue;
        }
        if selected == Some(*index) {
            return Some((*index, true));
        }
        other.get_or_insert(*index);
    }
    other.map(|index| (index, false))
}

fn key_in_sample(samples: &[InstrumentSample], index: usize, midi: u8) -> bool {
    let Some(sample) = samples.get(index) else {
        return false;
    };
    sample.mapped && midi >= sample.key_lo && midi <= sample.key_hi
}

fn white_range_bar(key: &PianoKey, chosen: bool) -> egui::Rect {
    let height = if chosen { 8.0 } else { 4.0 };
    let bottom = key.rect.bottom() - 20.0;
    egui::Rect::from_min_max(
        egui::pos2(key.rect.left() + 3.0, bottom - height),
        egui::pos2(key.rect.right() - 3.0, bottom),
    )
}

fn black_range_bar(key: &PianoKey, chosen: bool) -> egui::Rect {
    let height = if chosen { 6.0 } else { 3.0 };
    egui::Rect::from_min_max(
        egui::pos2(key.rect.left() + 1.0, key.rect.bottom() - height - 2.0),
        egui::pos2(key.rect.right() - 1.0, key.rect.bottom() - 2.0),
    )
}

fn white_caption(midi: u8, width: f32) -> Option<String> {
    if is_black_key(midi) || (width < 22.0 && !midi.is_multiple_of(12)) {
        return None;
    }
    Some(aprint_kernel::midi_label(i32::from(midi)))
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

fn script_title(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        crate::i18n::t().script_fallback.to_string()
    } else {
        name.to_string()
    }
}

fn script_kind_label(kind: ScriptKind) -> &'static str {
    let text = crate::i18n::t();
    match kind {
        ScriptKind::Import => text.import,
        ScriptKind::Export => text.export,
    }
}

/// A label and its control, closer than the gap between fields.
fn tight_field(ui: &mut egui::Ui, label: &str, body: impl FnOnce(&mut egui::Ui)) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = f32::from(crate::theme::SPACE_XS);
        ui.label(label);
        body(ui);
    });
}

/// Rows kept on screen. A longer script scrolls inside the box.
const SCRIPT_VIEW_ROWS: f32 = 16.0;
/// Shortest the source field gets, so an empty script is still a place to type.
const SCRIPT_MIN_ROWS: usize = 10;

/// Monospace source. Lines stay intact and scroll inside the box, so a long
/// mapping cannot push the page wider than the window.
fn script_source(ui: &mut egui::Ui, content: &mut String) -> bool {
    let row = ui.text_style_height(&egui::TextStyle::Monospace);
    let height = row * SCRIPT_VIEW_ROWS + f32::from(crate::theme::SPACE_LG);
    let mut changed = false;
    egui::ScrollArea::both()
        .id_salt("script-source")
        .max_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let viewport = ui.available_width();
            let width = unwrapped_width(ui, content).max(viewport);
            // The field is as wide as the longest line. The box stays the page width.
            ui.set_min_width(width);
            let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, _wrap: f32| {
                source_galley(ui, buf.as_str())
            };
            changed = egui::TextEdit::multiline(content)
                .code_editor()
                .desired_rows(SCRIPT_MIN_ROWS)
                .min_size(egui::vec2(width, 0.0))
                .desired_width(width)
                .layouter(&mut layouter)
                .show(ui)
                .response
                .changed();
        });
    changed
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

#[cfg(not(target_arch = "wasm32"))]
enum ScalePdfNotice {
    Ready(String),
    Blocked(String),
}

#[cfg(not(target_arch = "wasm32"))]
fn scale_print_copy() -> aprint_print::ScalePrintCopy {
    let text = crate::i18n::t();
    aprint_print::ScalePrintCopy {
        width: text.field_width.into(),
        tracks: text.scale_info_tracks.into(),
        first_track: text.field_first_track.into(),
        between: text.field_between.into(),
        perforation: text.field_perforation.into(),
        speed: text.speed.into(),
        stops: text.scale_info_stops.into(),
        group: text.scale_info_group.into(),
        group_stops: text.scale_info_group_stops.into(),
        hole_limit: text.instrument_limit_hole.into(),
        gap_limit: text.instrument_limit_gap.into(),
        state: text.state.into(),
        state_not_set: text.state_not_set.into(),
        state_in_progress: text.state_in_progress.into(),
        state_completed: text.state_completed.into(),
        contact: text.contact.into(),
        contact_none: text.scale_contact_none.into(),
        reference: text.scale_reference.into(),
        kind_empty: text.kind_empty.into(),
        kind_percussion: text.kind_percussion.into(),
        kind_register_on: text.kind_register_on.into(),
        kind_register_off: text.kind_register_off.into(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn scale_pdf_too_big(fit: &aprint_print::ScaleDoesNotFit) -> String {
    let text = crate::i18n::t();
    let along = format!("{:.1}", fit.along_mm);
    let width = format!("{:.1}", fit.width_mm);
    let usable_w = format!("{:.1}", fit.usable_w);
    let usable_h = format!("{:.1}", fit.usable_h);
    if fit.fits.is_empty() {
        crate::i18n::fill(
            text.scale_pdf_too_big_none,
            &[
                ("along", along.as_str()),
                ("width", width.as_str()),
                ("usable_w", usable_w.as_str()),
                ("usable_h", usable_h.as_str()),
            ],
        )
    } else {
        let formats = fit
            .fits
            .iter()
            .map(|choice| {
                let turn = match choice.orientation {
                    aprint_print::Orientation::Portrait => text.pdf_portrait,
                    aprint_print::Orientation::Landscape => text.pdf_landscape,
                };
                format!("{} {turn}", choice.paper.label())
            })
            .collect::<Vec<_>>()
            .join(", ");
        crate::i18n::fill(
            text.scale_pdf_too_big,
            &[
                ("along", along.as_str()),
                ("width", width.as_str()),
                ("usable_w", usable_w.as_str()),
                ("usable_h", usable_h.as_str()),
                ("formats", formats.as_str()),
            ],
        )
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

    #[test]
    fn a_long_script_line_stays_inside_the_page() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut editor = InstrumentEditor::blank();
        editor.page = Page::Scripts;
        let line = "mapping ".repeat(80);
        editor.document.scripts = vec![
            InstrumentScript {
                name: "42 TM Registres".into(),
                kind: ScriptKind::Import,
                content: line.clone(),
            },
            InstrumentScript {
                name: "52 TM Registres".into(),
                kind: ScriptKind::Export,
                content: line,
            },
        ];
        let screen = 480.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(screen, 640.0),
            )),
            ..Default::default()
        };
        let mut used = 0.0;
        for _ in 0..2 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                editor.ui(ui, InstrumentWindow::Included);
                used = ui.min_rect().width();
            });
            output.textures_delta.clear();
        }
        assert!(
            used <= screen + 1.0,
            "script page grew to {used} in a {screen} window"
        );
    }

    fn encode_jpeg(width: u32, height: u32, red: u8) -> Vec<u8> {
        let mut rgb = vec![0_u8; (width * height * 3) as usize];
        for pixel in rgb.as_chunks_mut::<3>().0 {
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
    fn a_black_key_sits_between_white_keys() {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(240.0, 100.0));
        let keys = layout_piano(rect, 61, 61);
        let c = keys
            .iter()
            .find(|key| key.midi == 60 && !key.black)
            .expect("C");
        let sharp = keys
            .iter()
            .find(|key| key.midi == 61 && key.black)
            .expect("C#");
        let d = keys
            .iter()
            .find(|key| key.midi == 62 && !key.black)
            .expect("D");
        assert!(sharp.rect.height() < c.rect.height() * 0.75);
        assert!(sharp.rect.width() < c.rect.width());
        assert!(sharp.rect.center().x > c.rect.left() && sharp.rect.center().x < d.rect.right());
        assert_eq!(midi_on_piano(&keys, sharp.rect.center()), Some(61));
        let below = egui::pos2(sharp.rect.left() + 2.0, c.rect.bottom() - 4.0);
        assert!(below.y > sharp.rect.bottom());
        assert!(c.rect.contains(below));
        assert_eq!(midi_on_piano(&keys, below), Some(60));
    }

    #[test]
    fn white_keys_have_a_gap_between_e_and_f() {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 4.0), egui::vec2(7.0 * 40.0, 100.0));
        let keys = layout_piano(rect, 60, 71);
        assert_eq!(keys.iter().filter(|key| !key.black).count(), 7);
        assert_eq!(keys.iter().filter(|key| key.black).count(), 5);
        let e = keys.iter().find(|key| key.midi == 64).expect("E");
        let f = keys.iter().find(|key| key.midi == 65).expect("F");
        let between = keys.iter().any(|key| {
            key.black
                && key.rect.center().x > e.rect.center().x
                && key.rect.center().x < f.rect.center().x
        });
        assert!(!between);
        assert!(white_caption(60, 40.0).as_deref() == Some("C5"));
        assert!(white_caption(61, 40.0).is_none());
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
