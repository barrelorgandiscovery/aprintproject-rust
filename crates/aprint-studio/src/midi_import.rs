//! MIDI import: choose a file and an instrument, then see which notes miss the scale.
//!
//! Transposition, octave folding, and doubling are chosen here. Import writes a
//! new book. The MIDI file is not changed.

use std::path::Path;

use aprint_formats::{
    bass_group_name, double_targets, fit_midi, rank_transpositions, scale_coverage, scan_midi,
    MidiFit, MidiImportOptions, MidiScan, MissKind, ScaleCoverage, TransposeFit,
};
use aprint_kernel::{Scale, TrackDef};
use aprint_repository::InstalledInstrument;
use eframe::egui;

use crate::editor_ui;
use crate::theme;

/// How far the suggestion list looks, in semitones.
const RANK_SPAN: i32 = 24;

const PAPER: egui::Color32 = egui::Color32::from_rgb(250, 244, 230);
const LANE: egui::Color32 = egui::Color32::from_rgb(236, 230, 218);
const LANE_BASS: egui::Color32 = egui::Color32::from_rgb(220, 216, 206);
const HOLE: egui::Color32 = egui::Color32::from_rgb(28, 28, 28);
const MISS: egui::Color32 = egui::Color32::from_rgb(140, 32, 24);
const GRID: egui::Color32 = egui::Color32::from_rgb(154, 142, 122);
const CELL: egui::Color32 = egui::Color32::from_rgb(236, 232, 224);
const CELL_EMPTY: egui::Color32 = egui::Color32::from_rgb(255, 236, 232);

/// What the import window did this frame.
pub enum MidiImportOutcome {
    ChooseFile,
    Import {
        name: String,
        bytes: Vec<u8>,
        scale: Box<Scale>,
        instrument: Option<String>,
        options: MidiImportOptions,
    },
    OpenModel {
        name: String,
        bytes: Vec<u8>,
        scale: Box<Scale>,
        instrument: Option<String>,
        options: MidiImportOptions,
    },
    Cancel,
}

/// The form for one MIDI import. Absent from the studio until File → Import MIDI.
pub struct MidiImportDraft {
    name: String,
    bytes: Option<Vec<u8>>,
    scan: Option<MidiScan>,
    parse_error: Option<String>,
    instrument: Option<String>,
    scale: Option<Scale>,
    fallback_name: Option<String>,
    fallback_scale: Option<Scale>,
    /// True when the folder has no instrument, so the fallback scale may be used.
    use_fallback: bool,
    semitones: i32,
    fold_octaves: bool,
    double_groups: Vec<String>,
    ranked: Vec<TransposeFit>,
    ranked_key: Option<(String, usize, i32)>,
    fit: Option<MidiFit>,
    coverage: Option<ScaleCoverage>,
    view_key: Option<ViewKey>,
    targets: Vec<aprint_formats::DoubleTarget>,
}

#[derive(Clone, PartialEq, Eq)]
struct ViewKey {
    scale: String,
    notes: usize,
    semitones: i32,
    fold_octaves: bool,
    double_groups: Vec<String>,
}

impl MidiImportDraft {
    pub fn new() -> Self {
        Self {
            name: String::new(),
            bytes: None,
            scan: None,
            parse_error: None,
            instrument: None,
            scale: None,
            fallback_name: None,
            fallback_scale: None,
            use_fallback: false,
            semitones: 0,
            fold_octaves: false,
            double_groups: Vec::new(),
            ranked: Vec::new(),
            ranked_key: None,
            fit: None,
            coverage: None,
            view_key: None,
            targets: Vec::new(),
        }
    }

    /// Scale used when the folder has no instrument to pick.
    pub fn set_fallback(&mut self, name: impl Into<String>, scale: Scale) {
        if self.scale.is_none() {
            self.fallback_name = Some(name.into());
            self.targets = double_targets(&scale);
            self.fallback_scale = Some(scale);
        }
    }

    /// Copies that instrument's scale.
    pub fn choose(&mut self, name: &str, scale: Scale) {
        self.instrument = Some(name.to_string());
        self.targets = double_targets(&scale);
        self.scale = Some(scale);
        self.double_groups.clear();
        self.ranked_key = None;
        self.view_key = None;
    }

    pub fn needs_file(&self) -> bool {
        self.bytes.is_none()
    }

    /// Reads the chosen file. A file that is not MIDI stays in the window with its error.
    pub fn load_file(&mut self, name: String, bytes: Vec<u8>) {
        self.name = if name.is_empty() { "MIDI".into() } else { name };
        match scan_midi(&bytes) {
            Ok(scan) => {
                self.scan = Some(scan);
                self.parse_error = None;
            }
            Err(err) => {
                self.scan = None;
                self.parse_error = Some(err.to_string());
            }
        }
        self.bytes = Some(bytes);
        self.ranked_key = None;
        self.view_key = None;
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        instruments: &[InstalledInstrument],
        folder_open: bool,
        file_dialog: bool,
        allow_model: bool,
    ) -> Option<MidiImportOutcome> {
        self.use_fallback = instruments.is_empty();
        self.refresh_rank();
        self.refresh_view();
        let text = crate::i18n::t();
        let buttons = ui.spacing().interact_size.y + f32::from(theme::SPACE_MD);
        let scroll_h = (ui.available_height() - buttons).max(120.0);
        let mut outcome = None;
        egui::ScrollArea::vertical()
            .max_height(scroll_h)
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                editor_ui::section(
                    ui,
                    text.midi_import_file,
                    text.midi_import_file_hint,
                    |ui| {
                        if self.file_section(ui, file_dialog) {
                            outcome = Some(MidiImportOutcome::ChooseFile);
                        }
                    },
                );
                ui.add_space(f32::from(theme::SPACE_LG));
                editor_ui::section(
                    ui,
                    text.instruments,
                    text.midi_import_instrument_hint,
                    |ui| {
                        self.instrument_section(ui, instruments, folder_open);
                    },
                );
                ui.add_space(f32::from(theme::SPACE_LG));
                editor_ui::section(ui, text.midi_import_fit, text.midi_import_fit_hint, |ui| {
                    self.fit_section(ui);
                });
                ui.add_space(f32::from(theme::SPACE_LG));
                editor_ui::section(
                    ui,
                    text.midi_import_transpose,
                    text.midi_import_transpose_hint,
                    |ui| {
                        self.transpose_section(ui);
                    },
                );
                ui.add_space(f32::from(theme::SPACE_LG));
                editor_ui::section(
                    ui,
                    text.midi_import_double,
                    text.midi_import_double_hint,
                    |ui| {
                        self.double_section(ui);
                    },
                );
            });
        ui.add_space(f32::from(theme::SPACE_MD));
        ui.horizontal(|ui| {
            let ready = self.can_import();
            let import = editor_ui::primary_button(ui, ready, text.import);
            let import = if ready {
                import
            } else if self.bytes.is_none() || self.scan.is_none() {
                import.on_hover_text(text.choose_midi)
            } else {
                import.on_hover_text(text.midi_import_choose_scale)
            };
            if import.clicked() {
                if let Some(choice) = self.choice() {
                    outcome = Some(MidiImportOutcome::Import {
                        name: choice.name,
                        bytes: choice.bytes,
                        scale: choice.scale,
                        instrument: choice.instrument,
                        options: choice.options,
                    });
                }
            }
            if allow_model {
                let model = ui.add_enabled(ready, egui::Button::new(text.midi_import_open_model));
                let model = if ready {
                    model
                } else if self.bytes.is_none() || self.scan.is_none() {
                    model.on_disabled_hover_text(text.choose_midi)
                } else {
                    model.on_disabled_hover_text(text.midi_import_choose_scale)
                };
                if model.clicked() {
                    if let Some(choice) = self.choice() {
                        outcome = Some(MidiImportOutcome::OpenModel {
                            name: choice.name,
                            bytes: choice.bytes,
                            scale: choice.scale,
                            instrument: choice.instrument,
                            options: choice.options,
                        });
                    }
                }
            }
            if ui.button(text.cancel).clicked() {
                outcome = Some(MidiImportOutcome::Cancel);
            }
        });
        outcome
    }

    fn file_section(&mut self, ui: &mut egui::Ui, file_dialog: bool) -> bool {
        let text = crate::i18n::t();
        let choose = ui.add_enabled(!file_dialog, egui::Button::new(text.midi_choose_file));
        let choose = if file_dialog {
            choose.on_disabled_hover_text(text.file_window_open)
        } else {
            choose
        };
        let clicked = choose.clicked();
        if let Some(err) = &self.parse_error {
            ui.add_space(f32::from(theme::SPACE_SM));
            editor_ui::error_banner(
                ui,
                &crate::i18n::fill(text.could_not_import_midi, &[("err", err)]),
            );
        } else if let Some(scan) = &self.scan {
            ui.add_space(f32::from(theme::SPACE_SM));
            if scan.notes.is_empty() {
                ui.label(text.midi_import_no_notes);
            } else {
                ui.label(file_line(&self.name, scan));
            }
        } else {
            ui.add_space(f32::from(theme::SPACE_SM));
            ui.label(text.choose_midi);
        }
        clicked
    }

    fn instrument_section(
        &mut self,
        ui: &mut egui::Ui,
        instruments: &[InstalledInstrument],
        folder_open: bool,
    ) {
        let text = crate::i18n::t();
        if instruments.is_empty() {
            if !folder_open {
                ui.label(text.open_folder_first);
            } else {
                ui.label(text.no_instruments);
            }
            if let (Some(name), Some(scale)) = (&self.fallback_name, &self.fallback_scale) {
                ui.label(crate::i18n::fill(
                    text.midi_import_scale_fallback,
                    &[("name", name)],
                ));
                ui.label(range_line(scale));
            }
            return;
        }
        let selected = self.instrument.as_ref().and_then(|name| {
            instruments
                .iter()
                .position(|item| item.instrument.name == *name)
        });
        let current = selected
            .and_then(|index| {
                instruments
                    .get(index)
                    .map(|item| item.instrument.name.as_str())
            })
            .unwrap_or(text.choose_instrument);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
            ui.label(text.book_instrument);
            egui::ComboBox::from_id_salt("midi-import-instrument")
                .selected_text(current)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for item in instruments {
                        if ui
                            .selectable_label(
                                self.instrument.as_deref() == Some(item.instrument.name.as_str()),
                                &item.instrument.name,
                            )
                            .clicked()
                        {
                            self.choose(&item.instrument.name, item.instrument.scale.clone());
                        }
                    }
                });
        });
        if let Some(scale) = self.scale.as_ref() {
            ui.add_space(f32::from(theme::SPACE_SM));
            ui.label(range_line(scale));
        }
    }

    fn fit_section(&self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        if self.scan.is_none() {
            ui.label(text.midi_import_need_file);
            return;
        }
        let Some(scale) = self.active_scale() else {
            ui.label(text.midi_import_need_scale);
            return;
        };
        let Some(fit) = self.fit.as_ref() else {
            ui.label(text.midi_import_need_scale);
            return;
        };
        ui.label(crate::i18n::fill(
            text.midi_import_fit_line,
            &[
                ("matched", &fit.matched.to_string()),
                ("unmatched", &fit.unmatched.to_string()),
            ],
        ));
        if fit.bass_notes > 0 && bass_group_name(scale).is_some() {
            ui.label(crate::i18n::fill(
                text.midi_import_bass_line,
                &[
                    ("bass", &fit.bass_on_bass.to_string()),
                    ("total", &fit.bass_notes.to_string()),
                ],
            ));
        }
        if fit.holes > fit.matched {
            ui.label(crate::i18n::fill(
                text.midi_import_holes_line,
                &[("holes", &fit.holes.to_string())],
            ));
        }
        ui.add_space(f32::from(theme::SPACE_SM));
        if let Some(coverage) = self.coverage.as_ref() {
            paint_coverage(ui, coverage);
        }
        ui.add_space(f32::from(theme::SPACE_SM));
        paint_roll(ui, scale, fit);
        if fit.unmatched == 0 {
            ui.add_space(f32::from(theme::SPACE_SM));
            ui.label(text.midi_import_all_matched);
            return;
        }
        ui.add_space(f32::from(theme::SPACE_SM));
        egui::CollapsingHeader::new(text.midi_import_miss_list)
            .default_open(fit.pitches.len() <= 8)
            .show(ui, |ui| {
                for pitch in &fit.pitches {
                    ui.label(unmatched_line(
                        pitch.midi,
                        pitch.channel,
                        pitch.count,
                        pitch.kind,
                    ));
                }
            });
    }

    fn transpose_section(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
            ui.label(text.transposition_semitones);
            ui.add(
                egui::DragValue::new(&mut self.semitones)
                    .range(-24..=24)
                    .suffix(text.midi_import_semitone_unit),
            );
        });
        ui.checkbox(&mut self.fold_octaves, text.midi_fold_octaves);
        let Some(best) = self.ranked.first().copied() else {
            return;
        };
        ui.add_space(f32::from(theme::SPACE_SM));
        ui.label(crate::i18n::fill(
            text.midi_import_best,
            &[
                ("semitones", &best.semitones.to_string()),
                ("matched", &best.matched.to_string()),
            ],
        ));
        if best.semitones != self.semitones && ui.button(text.midi_import_use_best).clicked() {
            self.semitones = best.semitones;
        }
        if let Some(bass) = self.best_bass() {
            if bass.bass_notes > 0 {
                ui.label(crate::i18n::fill(
                    text.midi_import_best_bass,
                    &[
                        ("semitones", &bass.semitones.to_string()),
                        ("bass", &bass.bass_on_bass.to_string()),
                        ("matched", &bass.matched.to_string()),
                    ],
                ));
                if bass.semitones != self.semitones
                    && ui.button(text.midi_import_use_bass).clicked()
                {
                    self.semitones = bass.semitones;
                }
            }
        }
        let current = self
            .ranked
            .iter()
            .find(|row| row.semitones == self.semitones)
            .copied();
        if let Some(row) = current {
            if row.folded_matched > row.matched {
                let extra = row.folded_matched - row.matched;
                ui.label(crate::i18n::fill(
                    text.midi_import_fold_gain,
                    &[("count", &extra.to_string())],
                ));
                if !self.fold_octaves && ui.button(text.midi_import_apply_fold).clicked() {
                    self.fold_octaves = true;
                }
            }
        }
        ui.add_space(f32::from(theme::SPACE_SM));
        editor_ui::hint_line(ui, text.midi_import_shift_strip);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
            let mut order: Vec<usize> = (0..self.ranked.len()).collect();
            order.sort_by_key(|index| self.ranked[*index].semitones);
            for index in order {
                let row = self.ranked[index];
                let label = shift_label(row);
                if ui
                    .selectable_label(self.semitones == row.semitones, label)
                    .clicked()
                {
                    self.semitones = row.semitones;
                }
            }
        });
    }

    fn double_section(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        if self.active_scale().is_none() {
            ui.label(text.midi_import_need_scale);
            return;
        }
        if self.targets.is_empty() {
            ui.label(text.midi_import_no_double);
            return;
        }
        let targets = self.targets.clone();
        for target in targets {
            let mut on = self
                .double_groups
                .iter()
                .any(|group| group == &target.group);
            let label = crate::i18n::fill(
                text.midi_import_double_group,
                &[
                    ("group", &target.group),
                    ("count", &target.shared.to_string()),
                ],
            );
            if ui.checkbox(&mut on, label).changed() {
                if on {
                    if !self
                        .double_groups
                        .iter()
                        .any(|group| group == &target.group)
                    {
                        self.double_groups.push(target.group);
                    }
                } else {
                    self.double_groups.retain(|group| group != &target.group);
                }
            }
        }
    }

    fn refresh_rank(&mut self) {
        let Some(scan) = self.scan.as_ref() else {
            self.ranked.clear();
            self.ranked_key = None;
            return;
        };
        let Some(scale) = self.active_scale() else {
            self.ranked.clear();
            self.ranked_key = None;
            return;
        };
        let key = (
            scale.name().to_string(),
            scan.notes.len(),
            scan.lowest.unwrap_or(0) as i32,
        );
        if self.ranked_key.as_ref() == Some(&key) && !self.ranked.is_empty() {
            return;
        }
        self.ranked = rank_transpositions(&scan.notes, scale, RANK_SPAN);
        self.ranked_key = Some(key);
    }

    fn refresh_view(&mut self) {
        let Some(scan) = self.scan.as_ref() else {
            self.fit = None;
            self.coverage = None;
            self.view_key = None;
            return;
        };
        let Some(scale) = self.active_scale().cloned() else {
            self.fit = None;
            self.coverage = None;
            self.view_key = None;
            return;
        };
        let key = ViewKey {
            scale: scale.name().to_string(),
            notes: scan.notes.len(),
            semitones: self.semitones,
            fold_octaves: self.fold_octaves,
            double_groups: self.double_groups.clone(),
        };
        if self.view_key.as_ref() == Some(&key) && self.fit.is_some() {
            return;
        }
        let fit = fit_midi(&scan.notes, &scale, self.options());
        let coverage = scale_coverage(&scan.notes, &scale, self.semitones);
        self.fit = Some(fit);
        self.coverage = Some(coverage);
        self.view_key = Some(key);
    }

    fn best_bass(&self) -> Option<TransposeFit> {
        self.ranked.iter().copied().max_by(|a, b| {
            a.bass_on_bass
                .cmp(&b.bass_on_bass)
                .then(a.matched.cmp(&b.matched))
                .then(b.semitones.abs().cmp(&a.semitones.abs()))
        })
    }

    fn options(&self) -> MidiImportOptions {
        MidiImportOptions {
            semitones: self.semitones,
            fold_octaves: self.fold_octaves,
            double_groups: self.double_groups.clone(),
        }
    }

    fn choice(&self) -> Option<ImportChoice> {
        Some(ImportChoice {
            name: self.name.clone(),
            bytes: self.bytes.clone()?,
            scale: Box::new(self.active_scale()?.clone()),
            instrument: self.instrument.clone(),
            options: self.options(),
        })
    }

    fn active_scale(&self) -> Option<&Scale> {
        self.scale.as_ref().or({
            if self.use_fallback {
                self.fallback_scale.as_ref()
            } else {
                None
            }
        })
    }

    fn can_import(&self) -> bool {
        self.scan.is_some() && self.active_scale().is_some()
    }
}

struct ImportChoice {
    name: String,
    bytes: Vec<u8>,
    scale: Box<Scale>,
    instrument: Option<String>,
    options: MidiImportOptions,
}

fn file_line(name: &str, scan: &MidiScan) -> String {
    let from = scan
        .lowest
        .map(editor_ui::note_text)
        .unwrap_or_else(|| "—".into());
    let to = scan
        .highest
        .map(editor_ui::note_text)
        .unwrap_or_else(|| "—".into());
    let mut line = crate::i18n::fill(
        crate::i18n::t().midi_import_file_line,
        &[
            ("name", name),
            ("notes", &scan.notes.len().to_string()),
            ("from", &from),
            ("to", &to),
            (
                "duration",
                &crate::view::format_minutes_seconds(scan.duration.0),
            ),
        ],
    );
    if !scan.channels.is_empty() {
        line.push_str(" · ");
        line.push_str(&crate::i18n::fill(
            crate::i18n::t().midi_import_channels,
            &[("count", &scan.channels.len().to_string())],
        ));
    }
    if let Some((sharps, minor)) = scan.key_signature {
        line.push_str(" · ");
        line.push_str(&key_signature_text(sharps, minor));
    }
    line
}

fn key_signature_text(sharps: i8, minor: bool) -> String {
    let text = crate::i18n::t();
    let mode = if minor {
        text.midi_import_minor
    } else {
        text.midi_import_major
    };
    crate::i18n::fill(
        text.midi_import_key_signature,
        &[("alter", &sharps.to_string()), ("mode", mode)],
    )
}

fn range_line(scale: &Scale) -> String {
    let profile = scale.profile();
    match (profile.lowest_note, profile.highest_note) {
        (Some(low), Some(high)) => crate::i18n::fill(
            crate::i18n::t().instrument_jeu_range,
            &[
                ("from", aprint_kernel::midi_label(i32::from(low)).as_str()),
                ("to", aprint_kernel::midi_label(i32::from(high)).as_str()),
                ("notes", &profile.note_count.to_string()),
            ],
        ),
        _ => crate::i18n::t().instrument_no_notes.to_string(),
    }
}

fn unmatched_line(midi: u8, channel: u8, count: usize, kind: MissKind) -> String {
    let text = crate::i18n::t();
    let reason = match kind {
        MissKind::OutsideMidi => text.midi_miss_outside,
        MissKind::Percussion => text.midi_miss_percussion,
        MissKind::OutOfRange => text.midi_miss_range,
        MissKind::NotOnScale => text.midi_miss_scale,
    };
    crate::i18n::fill(
        text.midi_import_unmatched_pitch,
        &[
            ("note", &editor_ui::note_text(midi)),
            ("channel", &(channel + 1).to_string()),
            ("count", &count.to_string()),
            ("reason", reason),
        ],
    )
}

fn shift_label(row: TransposeFit) -> String {
    if row.bass_notes > 0 {
        if row.semitones > 0 {
            format!(
                "+{} · {} · {}",
                row.semitones, row.matched, row.bass_on_bass
            )
        } else {
            format!("{} · {} · {}", row.semitones, row.matched, row.bass_on_bass)
        }
    } else if row.semitones > 0 {
        format!("+{} · {}", row.semitones, row.matched)
    } else {
        format!("{} · {}", row.semitones, row.matched)
    }
}

fn paint_coverage(ui: &mut egui::Ui, coverage: &ScaleCoverage) {
    let names = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let rows = coverage.groups.len().max(1) + 1;
    let height = 18.0 * rows as f32 + 8.0;
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, PAPER);
    let label_w = 108.0;
    let cell_w = ((rect.width() - label_w) / 12.0).max(12.0);
    for (index, name) in names.iter().enumerate() {
        let x = rect.left() + label_w + cell_w * index as f32;
        painter.text(
            egui::pos2(x + 2.0, rect.top() + 2.0),
            egui::Align2::LEFT_TOP,
            *name,
            egui::FontId::proportional(11.0),
            HOLE,
        );
    }
    let draw_row = |row: usize, title: &str, classes: [u8; 12], demand: bool| {
        let y = rect.top() + 18.0 * (row as f32 + 1.0);
        painter.text(
            egui::pos2(rect.left() + 4.0, y + 2.0),
            egui::Align2::LEFT_TOP,
            title,
            egui::FontId::proportional(11.0),
            HOLE,
        );
        for (class, tracks) in classes.iter().enumerate() {
            let x = rect.left() + label_w + cell_w * class as f32;
            let cell = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(cell_w - 2.0, 16.0));
            let fill = if *tracks == 0 { CELL_EMPTY } else { CELL };
            painter.rect_filled(cell, 0.0, fill);
            painter.rect_stroke(
                cell,
                0.0,
                egui::Stroke::new(1.0, GRID),
                egui::StrokeKind::Inside,
            );
            let mark = if demand {
                coverage.demand[class].to_string()
            } else if *tracks == 0 {
                String::new()
            } else {
                tracks.to_string()
            };
            if !mark.is_empty() {
                painter.text(
                    cell.center(),
                    egui::Align2::CENTER_CENTER,
                    mark,
                    egui::FontId::proportional(10.0),
                    HOLE,
                );
            }
        }
    };
    for (index, group) in coverage.groups.iter().enumerate() {
        draw_row(index, &group.name, group.class_tracks, false);
    }
    let demand_classes = coverage.demand.map(|count| u8::from(count > 0));
    draw_row(
        coverage.groups.len(),
        crate::i18n::t().midi_import_file_demand,
        demand_classes,
        true,
    );
}

fn paint_roll(ui: &mut egui::Ui, scale: &Scale, fit: &MidiFit) {
    let lanes = roll_lanes(scale);
    if lanes.is_empty() || fit.places.is_empty() {
        return;
    }
    let height = 14.0 * lanes.len() as f32 + 8.0;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height.max(48.0)),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, PAPER);
    let duration = fit.duration.0.max(1) as f32;
    let lane_h = (rect.height() - 4.0) / lanes.len() as f32;
    for (index, lane) in lanes.iter().enumerate() {
        let y = rect.top() + 2.0 + lane_h * index as f32;
        let band = egui::Rect::from_min_size(
            egui::pos2(rect.left(), y),
            egui::vec2(rect.width(), lane_h - 1.0),
        );
        painter.rect_filled(band, 0.0, if lane.bass { LANE_BASS } else { LANE });
        painter.text(
            egui::pos2(band.left() + 4.0, band.center().y),
            egui::Align2::LEFT_CENTER,
            &lane.name,
            egui::FontId::proportional(10.0),
            HOLE,
        );
    }
    let hover_pos = response.hovered().then(|| response.hover_pos()).flatten();
    let mut hover = None;
    for place in &fit.places {
        let x = rect.left() + 72.0 + (rect.width() - 76.0) * (place.start.0 as f32 / duration);
        let w = ((rect.width() - 76.0) * (place.length.0.max(1) as f32 / duration)).max(2.0);
        if place.miss.is_some() {
            let y = rect.top() + 2.0;
            let note = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, 4.0));
            painter.rect_filled(note, 0.0, MISS);
            if hover_pos.is_some_and(|pos| note.contains(pos)) {
                hover = Some(place);
            }
            continue;
        }
        for track in &place.tracks {
            let Some(lane_index) = lanes.iter().position(|lane| lane.tracks.contains(&track.0))
            else {
                continue;
            };
            let y = rect.top() + 2.0 + lane_h * lane_index as f32 + 2.0;
            let note =
                egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, (lane_h - 4.0).max(3.0)));
            painter.rect_filled(note, 0.0, HOLE);
            if hover_pos.is_some_and(|pos| note.contains(pos)) {
                hover = Some(place);
            }
        }
    }
    if let Some(place) = hover {
        let text = if let Some(kind) = place.miss {
            unmatched_line(place.midi, place.channel, 1, kind)
        } else {
            format!(
                "{} → {}",
                editor_ui::note_text(place.key),
                editor_ui::note_text(place.midi)
            )
        };
        let _ = response.on_hover_text(text);
    }
}

struct RollLane {
    name: String,
    bass: bool,
    tracks: Vec<u16>,
}

fn roll_lanes(scale: &Scale) -> Vec<RollLane> {
    let bass = bass_group_name(scale);
    let mut lanes: Vec<RollLane> = Vec::new();
    for (index, track) in scale.tracks().iter().enumerate() {
        let Ok(track_index) = u16::try_from(index) else {
            continue;
        };
        match track {
            TrackDef::Note {
                pipe_stop_group, ..
            } => {
                let name = pipe_stop_group
                    .as_deref()
                    .filter(|name| !name.is_empty())
                    .unwrap_or(scale.name());
                if let Some(lane) = lanes.iter_mut().find(|lane| lane.name == name) {
                    lane.tracks.push(track_index);
                } else {
                    lanes.push(RollLane {
                        name: name.to_string(),
                        bass: bass.as_deref() == Some(name),
                        tracks: vec![track_index],
                    });
                }
            }
            TrackDef::Percussion { .. } => {
                if let Some(lane) = lanes.iter_mut().find(|lane| lane.name == "Percussion") {
                    lane.tracks.push(track_index);
                } else {
                    lanes.push(RollLane {
                        name: "Percussion".into(),
                        bass: false,
                        tracks: vec![track_index],
                    });
                }
            }
            _ => {}
        }
    }
    lanes
}

/// File stem used as the book title. An empty name stays `MIDI`.
pub fn book_title(name: &str) -> String {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::trim)
        .filter(|stem| !stem.is_empty());
    stem.unwrap_or("MIDI").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::{Mm, ScaleBuilder, TrackDef};

    fn scale() -> Scale {
        ScaleBuilder::new("Jazz")
            .width(Mm(120.0))
            .first_track_axis(Mm(6.0))
            .track_width(Mm(2.5))
            .intertrack(Mm(3.0))
            .speed_mm_s(45.5)
            .tracks(vec![TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            }])
            .build()
            .expect("scale")
    }

    #[test]
    fn a_file_stem_becomes_the_book_title() {
        assert_eq!(book_title("parade.mid"), "parade");
        assert_eq!(book_title(""), "MIDI");
        assert_eq!(book_title("MIDI"), "MIDI");
    }

    #[test]
    fn import_waits_for_a_file_and_a_scale() {
        let mut draft = MidiImportDraft::new();
        assert!(!draft.can_import());
        draft.set_fallback("Jazz", scale());
        draft.use_fallback = true;
        assert!(!draft.can_import());
        draft.choose("Jazz", scale());
        assert!(!draft.can_import());
    }

    #[test]
    fn a_chosen_instrument_replaces_the_fallback_scale() {
        let mut draft = MidiImportDraft::new();
        draft.set_fallback("Fallback", scale());
        draft.use_fallback = true;
        assert_eq!(draft.active_scale().map(Scale::name), Some("Jazz"));
        let other = ScaleBuilder::new("Limonaire")
            .width(Mm(200.0))
            .first_track_axis(Mm(8.0))
            .track_width(Mm(3.0))
            .intertrack(Mm(3.5))
            .speed_mm_s(70.0)
            .tracks(vec![TrackDef::Note {
                midi: 64,
                pipe_stop_group: None,
            }])
            .build()
            .expect("scale");
        draft.choose("Limonaire", other);
        assert_eq!(draft.active_scale().map(Scale::name), Some("Limonaire"));
        draft.set_fallback("Other", scale());
        assert_eq!(draft.active_scale().map(Scale::name), Some("Limonaire"));
    }

    #[test]
    fn the_import_window_draws_the_sample_file_on_a_scale() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/models/52-limonaire-example.mid");
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        let mut draft = MidiImportDraft::new();
        draft.set_fallback("Jazz", scale());
        draft.load_file(path.display().to_string(), bytes);
        draft.use_fallback = true;
        draft.refresh_rank();
        draft.refresh_view();
        let fit = draft.fit.as_ref().expect("fit");
        assert_eq!(fit.note_count, 5);
        assert!(draft.can_import());

        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1100.0, 800.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let _ = draft.ui(ui, &[], false, false, false);
        });
        output.textures_delta.clear();
        assert!(draft.fit.as_ref().is_some_and(|fit| fit.note_count == 5));
    }
}
