//! Scale editor component.
//!
//! The same panel edits a standalone `.gamme` and the scale stored in an
//! instrument bundle. It rebuilds an immutable [`Scale`] after each change.
//! The right-to-left flag is kept and has no control here.

use aprint_kernel::{Constraint, Mm, PipeStop, PipeStopGroup, Scale, ScaleError, TrackDef};
use eframe::egui;

use crate::editor_ui;

const MAX_TRACKS: usize = 300;

/// Editable view of one [`Scale`].
#[derive(Debug)]
pub struct ScaleEditor {
    name: String,
    name_focus: bool,
    informations: String,
    informations_focus: bool,
    contact: String,
    contact_focus: bool,
    rendering: String,
    rendering_focus: bool,
    selected: Option<usize>,
    run_from: u8,
    run_count: u16,
    run_group: String,
    new_group: String,
    new_property: String,
    error: String,
    notice: String,
    view: crate::scale_view::ScaleView,
    tab: ScaleTab,
}

/// One aspect of the scale. The strip keeps the page short.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScaleTab {
    Scale,
    Paper,
    Checks,
    Stops,
    Tracks,
}

impl Default for ScaleEditor {
    fn default() -> Self {
        Self {
            name: String::new(),
            name_focus: false,
            informations: String::new(),
            informations_focus: false,
            contact: String::new(),
            contact_focus: false,
            rendering: String::new(),
            rendering_focus: false,
            selected: None,
            run_from: 60,
            run_count: 8,
            run_group: String::new(),
            new_group: String::new(),
            new_property: String::new(),
            error: String::new(),
            notice: String::new(),
            view: crate::scale_view::ScaleView::new(),
            tab: ScaleTab::Scale,
        }
    }
}

impl ScaleEditor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Drop text-field focus so the next frame copies the current scale.
    pub fn refresh(&mut self) {
        self.name_focus = false;
        self.informations_focus = false;
        self.contact_focus = false;
        self.rendering_focus = false;
    }

    /// Draws the editor. Returns whether `scale` changed.
    pub fn ui(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        self.layout(ui, scale, |_| {})
    }

    /// Draws the editor. `preface` is the top of the Scale tab (the scale file actions).
    pub fn ui_with_preface(
        &mut self,
        ui: &mut egui::Ui,
        scale: &mut Scale,
        preface: impl FnOnce(&mut egui::Ui),
    ) -> bool {
        self.layout(ui, scale, preface)
    }

    fn layout(
        &mut self,
        ui: &mut egui::Ui,
        scale: &mut Scale,
        preface: impl FnOnce(&mut egui::Ui),
    ) -> bool {
        let mut changed = false;
        ui.push_id("aprint-scale-editor", |ui| {
            if !self.error.is_empty() {
                editor_ui::error_banner(ui, &self.error);
            } else if !self.notice.is_empty() {
                ui.label(&self.notice);
                ui.add_space(f32::from(crate::theme::SPACE_SM));
            }
            self.tab_bar(ui);
            ui.add_space(f32::from(crate::theme::SPACE_LG));
            match self.tab {
                ScaleTab::Scale => {
                    preface(ui);
                    changed |= self.scale_block(ui, scale);
                    ui.add_space(f32::from(crate::theme::SPACE_LG));
                    changed |= self.details_block(ui, scale);
                }
                ScaleTab::Paper => {
                    changed |= self.paper_block(ui, scale);
                }
                ScaleTab::Checks => {
                    changed |= self.checks_block(ui, scale);
                }
                ScaleTab::Stops => {
                    changed |= self.stops_block(ui, scale);
                }
                ScaleTab::Tracks => {
                    self.drawing_block(ui, scale);
                    ui.add_space(f32::from(crate::theme::SPACE_LG));
                    changed |= self.tracks_block(ui, scale);
                }
            }
        });
        changed
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        editor_ui::tab_bar(ui, |tabs| {
            for (tab, icon, label) in [
                (
                    ScaleTab::Scale,
                    crate::icons::MUSICAL_SCALE,
                    text.scale_section,
                ),
                (ScaleTab::Paper, crate::icons::PAPER, text.paper),
                (
                    ScaleTab::Checks,
                    crate::icons::HOLE_CHECKS,
                    text.scale_tab_checks,
                ),
                (ScaleTab::Stops, crate::icons::PIPE_STOPS, text.pipe_stops),
                (ScaleTab::Tracks, crate::icons::TRACKS, text.tracks),
            ] {
                if tabs.tab(self.tab == tab, icon, label).clicked() {
                    self.tab = tab;
                }
            }
        });
    }

    fn scale_block(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        let text = crate::i18n::t();
        editor_ui::section(ui, text.scale_section, text.scale_hint, |ui| {
            if self.identity_ui(ui, scale) {
                changed = true;
                self.notice.clear();
            }
        });
        changed
    }

    fn paper_block(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        let text = crate::i18n::t();
        editor_ui::section(ui, text.paper, text.paper_hint, |ui| {
            if self.geometry_ui(ui, scale) {
                changed = true;
                self.notice.clear();
            }
        });
        changed
    }

    fn checks_block(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        let text = crate::i18n::t();
        editor_ui::section(ui, text.hole_checks, text.hole_checks_hint, |ui| {
            if self.constraints_ui(ui, scale) {
                changed = true;
                self.notice.clear();
            }
        });
        changed
    }

    fn stops_block(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        let text = crate::i18n::t();
        editor_ui::section(ui, text.pipe_stops, text.pipe_stops_hint, |ui| {
            if self.stops_ui(ui, scale) {
                changed = true;
                self.notice.clear();
            }
        });
        changed
    }

    fn drawing_block(&mut self, ui: &mut egui::Ui, scale: &Scale) {
        let text = crate::i18n::t();
        editor_ui::section(ui, text.scale_drawing, text.scale_drawing_hint, |ui| {
            let hit = self
                .view
                .show(ui, scale, self.selected, "scale-editor-drawing");
            if let Some(index) = hit.clicked {
                self.selected = Some(index);
                self.tab = ScaleTab::Tracks;
            }
        });
    }

    fn tracks_block(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        let text = crate::i18n::t();
        editor_ui::section(ui, text.tracks, text.tracks_hint, |ui| {
            if self.tracks_ui(ui, scale) {
                changed = true;
            }
        });
        changed
    }

    fn details_block(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let changed = self.details_ui(ui, scale);
        if changed {
            self.notice.clear();
        }
        changed
    }

    fn identity_ui(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        let text = crate::i18n::t();
        ui.horizontal(|ui| {
            ui.label(text.name);
            let edited = synced_line(&mut self.name_focus, &mut self.name, scale.name(), ui);
            if edited {
                let name = self.name.clone();
                changed |= commit(scale, &mut self.error, |builder| builder.name(name));
            }
        });
        if !self.name_focus
            && self.name == scale.name()
            && self.error.starts_with(crate::i18n::t().scale_needs_name)
        {
            self.error.clear();
        }
        ui.label(text.notes);
        if synced_multiline(
            &mut self.informations_focus,
            &mut self.informations,
            scale.informations(),
            ui,
        ) {
            let informations = self.informations.clone();
            changed |= commit(scale, &mut self.error, |builder| {
                builder.informations(informations)
            });
        }
        editor_ui::hint_line(
            ui,
            &crate::i18n::fill(
                text.track_count_hint,
                &[("n", &scale.tracks().len().to_string())],
            ),
        );
        changed
    }

    fn details_ui(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        let text = crate::i18n::t();
        egui::CollapsingHeader::new(text.more_about)
            .id_salt("scale-more")
            .default_open(false)
            .show(ui, |ui| {
                editor_ui::hint_line(ui, text.more_about_hint);
                ui.add_space(f32::from(crate::theme::SPACE_XS));
                ui.horizontal(|ui| {
                    ui.label(text.contact).on_hover_text(text.contact_hover);
                    if synced_line(
                        &mut self.contact_focus,
                        &mut self.contact,
                        scale.contact().unwrap_or(""),
                        ui,
                    ) {
                        let contact = blank_to_none(self.contact.clone());
                        changed |=
                            commit(scale, &mut self.error, |builder| builder.contact(contact));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(text.state).on_hover_text(text.state_hover);
                    let current = scale.state().unwrap_or("").to_string();
                    let mut chosen = current.clone();
                    egui::ComboBox::from_id_salt("scale-state")
                        .selected_text(editor_ui::state_label(&chosen))
                        .show_ui(ui, |ui| {
                            for state in state_choices(&current) {
                                ui.selectable_value(
                                    &mut chosen,
                                    state.clone(),
                                    editor_ui::state_label(&state),
                                );
                            }
                        });
                    if chosen != current {
                        let state = blank_to_none(chosen);
                        changed |= commit(scale, &mut self.error, |builder| builder.state(state));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(text.rendering).on_hover_text(text.rendering_hover);
                    if synced_line(
                        &mut self.rendering_focus,
                        &mut self.rendering,
                        scale.rendering().unwrap_or(""),
                        ui,
                    ) {
                        let rendering = blank_to_none(self.rendering.clone());
                        changed |= commit(scale, &mut self.error, |builder| {
                            builder.rendering(rendering)
                        });
                    }
                });
                let mut inverted = scale.preferred_viewed_inverted();
                if ui
                    .checkbox(&mut inverted, text.inverted_view)
                    .on_hover_text(text.inverted_hover)
                    .changed()
                {
                    changed |= commit(scale, &mut self.error, |builder| {
                        builder.preferred_viewed_inverted(inverted)
                    });
                }
                ui.add_space(6.0);
                changed |= self.properties_ui(ui, scale);
            });
        changed
    }

    fn geometry_ui(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        egui::Grid::new("scale-geometry")
            .num_columns(2)
            .striped(false)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                let text = crate::i18n::t();
                changed |= mm_row(
                    ui,
                    text.field_width,
                    text.hint_width,
                    scale.width().0,
                    scale,
                    &mut self.error,
                    |builder, mm| builder.width(mm),
                );
                ui.end_row();
                changed |= mm_row(
                    ui,
                    text.field_first_track,
                    text.hint_first_track,
                    scale.first_track_axis().0,
                    scale,
                    &mut self.error,
                    |builder, mm| builder.first_track_axis(mm),
                );
                ui.end_row();
                changed |= mm_row(
                    ui,
                    text.field_between,
                    text.hint_between,
                    scale.intertrack().0,
                    scale,
                    &mut self.error,
                    |builder, mm| builder.intertrack(mm),
                );
                ui.end_row();
                changed |= mm_row(
                    ui,
                    text.field_perforation,
                    text.hint_perforation,
                    scale.track_width().0,
                    scale,
                    &mut self.error,
                    |builder, mm| builder.track_width(mm),
                );
                ui.end_row();
                ui.label(text.speed).on_hover_text(text.hint_speed);
                let mut speed = scale.speed_mm_s();
                if ui
                    .add(
                        egui::DragValue::new(&mut speed)
                            .speed(0.1)
                            .range(0.01..=2_000.0)
                            .suffix(" mm/s"),
                    )
                    .changed()
                {
                    changed |= commit(scale, &mut self.error, |builder| builder.speed_mm_s(speed));
                }
                ui.end_row();
            });
        changed
    }

    fn constraints_ui(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        let text = crate::i18n::t();
        changed |= constraint_row(
            ui,
            text.minimum_hole_length,
            text.minimum_hole_hint,
            constraint_mm(scale, true),
            scale,
            &mut self.error,
            true,
        );
        changed |= constraint_row(
            ui,
            text.minimum_gap_label,
            text.minimum_gap_hint,
            constraint_mm(scale, false),
            scale,
            &mut self.error,
            false,
        );
        changed
    }

    fn stops_ui(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        let text = crate::i18n::t();
        let mut groups = scale.pipe_stops().to_vec();
        let mut remove_group = None;
        if groups.is_empty() {
            editor_ui::hint_line(ui, text.no_groups);
        }
        let count = groups.len();
        editor_ui::columns_for(ui, 360.0, count, |ui, group_index| {
            ui.push_id(group_index, |ui| {
                editor_ui::fill_frame(ui, |ui| {
                    let group = &mut groups[group_index];
                    ui.horizontal(|ui| {
                        ui.label(text.group_name);
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut group.name)
                                    .desired_width(ui.available_width()),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    });
                    if group.stops.is_empty() {
                        editor_ui::hint_line(ui, text.no_stops);
                    }
                    let mut remove_stop = None;
                    for (stop_index, stop) in group.stops.iter_mut().enumerate() {
                        ui.push_id(("stop", stop_index), |ui| {
                            ui.horizontal(|ui| {
                                ui.label(text.stop_label);
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut stop.name)
                                            .desired_width(ui.available_width().clamp(80.0, 240.0)),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                if ui
                                    .checkbox(&mut stop.register_controlled, text.register)
                                    .on_hover_text(text.register_hover)
                                    .changed()
                                {
                                    changed = true;
                                }
                                if editor_ui::danger_button(ui, text.remove_stop)
                                    .on_hover_text(text.remove_stop_hover)
                                    .clicked()
                                {
                                    remove_stop = Some(stop_index);
                                }
                            });
                        });
                        ui.add_space(f32::from(crate::theme::SPACE_XS));
                    }
                    if let Some(stop_index) = remove_stop {
                        group.stops.remove(stop_index);
                        changed = true;
                    }
                    if ui
                        .button(text.add_stop)
                        .on_hover_text(text.add_stop_hover)
                        .clicked()
                    {
                        group.stops.push(PipeStop {
                            name: "STOP".into(),
                            register_controlled: true,
                        });
                        changed = true;
                    }
                    if editor_ui::danger_button(ui, text.remove_group)
                        .on_hover_text(text.remove_group_hover)
                        .clicked()
                    {
                        remove_group = Some(group_index);
                    }
                });
            });
            ui.add_space(f32::from(crate::theme::SPACE_SM));
        });
        if let Some(group_index) = remove_group {
            groups.remove(group_index);
            changed = true;
        }
        ui.horizontal(|ui| {
            ui.label(text.new_group);
            ui.text_edit_singleline(&mut self.new_group);
            let ready = !self.new_group.trim().is_empty();
            if ui
                .add_enabled(ready, egui::Button::new(text.add_pipe_group))
                .on_hover_text(if ready {
                    text.add_pipe_group_hover
                } else {
                    text.type_group_first
                })
                .clicked()
            {
                groups.push(PipeStopGroup {
                    name: self.new_group.trim().to_string(),
                    stops: Vec::new(),
                });
                self.new_group.clear();
                changed = true;
            }
        });
        if changed {
            return commit(scale, &mut self.error, |builder| builder.pipe_stops(groups));
        }
        false
    }

    fn tracks_ui(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        let text = crate::i18n::t();
        let mut from_run = false;
        let track_count = scale.tracks().len();
        let can_insert = track_count < MAX_TRACKS;
        let can_remove = self.selected.is_some() && track_count > 1;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(can_insert, egui::Button::new(text.insert_track))
                .on_hover_text(if can_insert {
                    text.insert_track_hover
                } else {
                    text.track_limit
                })
                .clicked()
            {
                changed |= self.insert_track(scale, TrackDef::Silent);
            }
            if ui
                .add_enabled(can_remove, egui::Button::new(text.remove_track))
                .on_hover_text(if self.selected.is_none() {
                    text.select_track_first
                } else if track_count <= 1 {
                    text.keep_one_track
                } else {
                    text.remove_track_hover
                })
                .clicked()
            {
                changed |= self.remove_selected(scale);
            }
        });
        let wide = ui.available_width() > 680.0;
        if wide {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_min_width(220.0);
                    ui.set_max_width(340.0);
                    self.track_list(ui, scale);
                });
                ui.vertical(|ui| {
                    changed |= self.track_editor(ui, scale);
                });
            });
        } else {
            self.track_list(ui, scale);
            changed |= self.track_editor(ui, scale);
        }
        ui.add_space(f32::from(crate::theme::SPACE_LG));
        editor_ui::fill_frame(ui, |ui| {
            ui.strong(text.add_several);
            editor_ui::hint_line(ui, text.add_several_hint);
            ui.add_space(f32::from(crate::theme::SPACE_XS));
            ui.horizontal(|ui| {
                ui.label(text.from_note);
                ui.add(egui::DragValue::new(&mut self.run_from).range(0..=127));
                ui.label(editor_ui::note_text(self.run_from));
                ui.label(text.count);
                ui.add(egui::DragValue::new(&mut self.run_count).range(1..=128));
            });
            let groups = group_names(scale);
            let room = MAX_TRACKS.saturating_sub(scale.tracks().len());
            ui.horizontal(|ui| {
                ui.label(text.pipe_stop);
                egui::ComboBox::from_id_salt("note-run-group")
                    .selected_text(if self.run_group.is_empty() {
                        text.none_choice
                    } else {
                        self.run_group.as_str()
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.run_group, String::new(), text.none_choice);
                        for name in &groups {
                            ui.selectable_value(&mut self.run_group, name.clone(), name);
                        }
                    });
                if ui
                    .add_enabled(room > 0, egui::Button::new(text.insert_notes))
                    .on_hover_text(if room > 0 {
                        text.insert_notes_hover
                    } else {
                        text.track_limit
                    })
                    .clicked()
                {
                    from_run = self.insert_note_run(scale);
                    changed |= from_run;
                }
            });
        });
        if changed && !from_run {
            self.notice.clear();
        }
        changed
    }

    fn track_list(&mut self, ui: &mut egui::Ui, scale: &Scale) {
        let mut pick = None;
        egui::ScrollArea::vertical()
            .id_salt("scale-tracks")
            .max_height(240.0)
            .show(ui, |ui| {
                for (index, track) in scale.tracks().iter().enumerate() {
                    let selected = self.selected == Some(index);
                    let detail = track_detail(track);
                    let label = if detail.is_empty() {
                        format!("{index:>3}  {}", track_kind(track))
                    } else {
                        format!("{index:>3}  {}  {detail}", track_kind(track))
                    };
                    if ui
                        .selectable_label(selected, egui::RichText::new(label).monospace())
                        .clicked()
                    {
                        pick = Some(index);
                    }
                }
            });
        if let Some(index) = pick {
            self.selected = Some(index);
        }
        if self
            .selected
            .is_some_and(|index| index >= scale.tracks().len())
        {
            self.selected = None;
        }
    }

    fn track_editor(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        if let Some(index) = self.selected {
            if index < scale.tracks().len() {
                return self.track_form(ui, scale, index);
            }
        }
        editor_ui::hint_line(ui, crate::i18n::t().select_track_to_edit);
        false
    }

    fn track_form(&mut self, ui: &mut egui::Ui, scale: &mut Scale, index: usize) -> bool {
        let text = crate::i18n::t();
        let mut track = scale.tracks()[index].clone();
        let mut edited = false;
        let mut kind = kind_code(&track);
        ui.horizontal(|ui| {
            ui.strong(crate::i18n::fill(
                text.track_heading,
                &[("index", &index.to_string())],
            ));
            egui::ComboBox::from_id_salt("track-kind")
                .selected_text(kind_label(kind))
                .show_ui(ui, |ui| {
                    for code in 0..5 {
                        ui.selectable_value(&mut kind, code, kind_label(code));
                    }
                });
        });
        if kind != kind_code(&track) {
            track = track_of_kind(kind, &track);
            edited = true;
        }
        match &mut track {
            TrackDef::Silent => {
                editor_ui::hint_line(ui, text.track_silent);
            }
            TrackDef::Note {
                midi,
                pipe_stop_group,
            } => {
                edited |= midi_row(ui, midi);
                edited |= group_row(ui, scale, pipe_stop_group);
            }
            TrackDef::Percussion {
                midi,
                delay,
                length,
            } => {
                edited |= midi_row(ui, midi);
                edited |= optional_mm(ui, text.delay, text.delay_hint, delay);
                edited |= optional_mm(ui, text.length, text.length_hint, length);
            }
            TrackDef::RegisterStart {
                group,
                stop,
                length,
                delay,
            } => {
                editor_ui::hint_line(ui, text.turns_on);
                ui.horizontal(|ui| {
                    ui.label(text.group_label);
                    edited |= ui.text_edit_singleline(group).changed();
                    ui.label(text.stop_label);
                    edited |= ui.text_edit_singleline(stop).changed();
                });
                edited |= optional_mm(ui, text.length, text.length_hint, length);
                edited |= optional_mm(ui, text.delay, text.delay_hint, delay);
            }
            TrackDef::RegisterReset {
                group,
                length,
                delay,
            } => {
                editor_ui::hint_line(ui, text.turns_off);
                ui.horizontal(|ui| {
                    ui.label(text.group_label);
                    edited |= ui.text_edit_singleline(group).changed();
                });
                edited |= optional_mm(ui, text.length, text.length_hint, length);
                edited |= optional_mm(ui, text.delay, text.delay_hint, delay);
            }
        }
        if edited {
            let mut tracks = scale.tracks().to_vec();
            tracks[index] = track;
            return commit(scale, &mut self.error, |builder| builder.tracks(tracks));
        }
        false
    }

    fn insert_track(&mut self, scale: &mut Scale, track: TrackDef) -> bool {
        if scale.tracks().len() >= MAX_TRACKS {
            self.error = crate::i18n::t().track_limit.into();
            return false;
        }
        let mut tracks = scale.tracks().to_vec();
        let at = self
            .selected
            .map(|index| index.saturating_add(1).min(tracks.len()))
            .unwrap_or(tracks.len());
        tracks.insert(at, track);
        let ok = commit(scale, &mut self.error, |builder| builder.tracks(tracks));
        if ok {
            self.selected = Some(at);
        }
        ok
    }

    fn remove_selected(&mut self, scale: &mut Scale) -> bool {
        let Some(index) = self.selected else {
            self.error = crate::i18n::t().select_track_first.into();
            return false;
        };
        if scale.tracks().len() <= 1 {
            self.error = crate::i18n::t().scale_needs_track.into();
            return false;
        }
        let mut tracks = scale.tracks().to_vec();
        if index >= tracks.len() {
            self.selected = None;
            return false;
        }
        tracks.remove(index);
        let next = if tracks.is_empty() {
            None
        } else {
            Some(index.min(tracks.len() - 1))
        };
        let ok = commit(scale, &mut self.error, |builder| builder.tracks(tracks));
        if ok {
            self.selected = next;
        }
        ok
    }

    fn insert_note_run(&mut self, scale: &mut Scale) -> bool {
        let room = MAX_TRACKS.saturating_sub(scale.tracks().len());
        if room == 0 {
            self.error = crate::i18n::t().track_limit.into();
            return false;
        }
        let count = usize::from(self.run_count).min(room);
        let mut tracks = scale.tracks().to_vec();
        let before = tracks.len();
        let group = blank_to_none(self.run_group.clone());
        for offset in 0..count {
            if self.run_from as usize + offset > 127 {
                break;
            }
            let midi = self
                .run_from
                .saturating_add(u8::try_from(offset).unwrap_or(0));
            tracks.push(TrackDef::Note {
                midi,
                pipe_stop_group: group.clone(),
            });
        }
        let added = tracks.len() - before;
        if added == 0 {
            let note = editor_ui::note_text(127);
            self.error = crate::i18n::fill(crate::i18n::t().notes_ceiling, &[("note", &note)]);
            return false;
        }
        let ok = commit(scale, &mut self.error, |builder| builder.tracks(tracks));
        if ok {
            let text = crate::i18n::t();
            let count = added.to_string();
            let note = editor_ui::note_text(self.run_from);
            self.notice = crate::i18n::fill(text.added_notes, &[("n", &count), ("note", &note)]);
            if added < usize::from(self.run_count) {
                let ceiling = editor_ui::note_text(127);
                self.notice.push_str(&crate::i18n::fill(
                    text.stopped_at_limit,
                    &[("note", &ceiling)],
                ));
            }
        }
        ok
    }

    fn properties_ui(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        let text = crate::i18n::t();
        ui.strong(text.extra_properties);
        editor_ui::hint_line(ui, text.extra_properties_hint);
        let mut properties = scale.properties().clone();
        let mut remove = None;
        for (key, value) in properties.iter_mut() {
            ui.horizontal(|ui| {
                ui.monospace(key);
                if ui.text_edit_singleline(value).changed() {
                    changed = true;
                }
                if ui.button(text.remove).clicked() {
                    remove = Some(key.clone());
                }
            });
        }
        if let Some(key) = remove {
            properties.remove(&key);
            changed = true;
        }
        ui.horizontal(|ui| {
            ui.label(text.new_property);
            ui.text_edit_singleline(&mut self.new_property);
            let ready = !self.new_property.trim().is_empty();
            if ui
                .add_enabled(ready, egui::Button::new(text.add_property))
                .on_hover_text(if ready {
                    text.add_property_hover
                } else {
                    text.type_property_first
                })
                .clicked()
            {
                properties
                    .entry(self.new_property.trim().to_string())
                    .or_default();
                self.new_property.clear();
                changed = true;
            }
        });
        if changed {
            return commit(scale, &mut self.error, |builder| {
                builder.properties(properties)
            });
        }
        false
    }
}

fn commit(
    scale: &mut Scale,
    error: &mut String,
    build: impl FnOnce(aprint_kernel::ScaleBuilder) -> aprint_kernel::ScaleBuilder,
) -> bool {
    match build(scale.to_builder()).build() {
        Ok(next) => {
            *scale = next;
            error.clear();
            true
        }
        Err(err) => {
            *error = match err {
                ScaleError::EmptyName => crate::i18n::t().scale_needs_name.into(),
                ScaleError::NonPositive { field } => crate::i18n::fill(
                    crate::i18n::t().must_be_positive,
                    &[("field", measure_label(field))],
                ),
                ScaleError::EmptyTracks => crate::i18n::t().scale_needs_track.into(),
            };
            false
        }
    }
}

fn measure_label(field: &str) -> &str {
    let text = crate::i18n::t();
    match field {
        "width" => text.field_width,
        "first track axis" => text.field_first_track,
        "track width" => text.field_perforation,
        "intertrack" => text.field_between,
        "speed" => text.speed,
        other => other,
    }
}

fn mm_row(
    ui: &mut egui::Ui,
    label: &str,
    hint: &str,
    current: f64,
    scale: &mut Scale,
    error: &mut String,
    apply: impl FnOnce(aprint_kernel::ScaleBuilder, Mm) -> aprint_kernel::ScaleBuilder,
) -> bool {
    ui.label(label).on_hover_text(hint);
    let mut value = current;
    if ui
        .add(
            egui::DragValue::new(&mut value)
                .speed(0.1)
                .range(0.01..=10_000.0)
                .suffix(" mm"),
        )
        .changed()
    {
        commit(scale, error, |builder| apply(builder, Mm(value)))
    } else {
        false
    }
}

fn constraint_mm(scale: &Scale, hole: bool) -> Option<f64> {
    scale
        .constraints()
        .iter()
        .find_map(|constraint| match constraint {
            Constraint::MinimumHoleLength(mm) if hole => Some(mm.0),
            Constraint::MinimumInterHoleLength(mm) if !hole => Some(mm.0),
            _ => None,
        })
}

fn constraint_row(
    ui: &mut egui::Ui,
    label: &str,
    hint: &str,
    current: Option<f64>,
    scale: &mut Scale,
    error: &mut String,
    hole: bool,
) -> bool {
    let mut on = current.is_some();
    let mut millimetres = current.unwrap_or(4.0);
    let mut edited = false;
    ui.horizontal(|ui| {
        edited |= ui.checkbox(&mut on, label).on_hover_text(hint).changed();
        if on {
            edited |= ui
                .add(
                    egui::DragValue::new(&mut millimetres)
                        .speed(0.1)
                        .range(0.0..=1_000.0)
                        .suffix(" mm"),
                )
                .changed();
        }
    });
    if !edited {
        return false;
    }
    let mut constraints: Vec<Constraint> = scale
        .constraints()
        .iter()
        .filter(|constraint| match constraint {
            Constraint::MinimumHoleLength(_) if hole => false,
            Constraint::MinimumInterHoleLength(_) if !hole => false,
            _ => true,
        })
        .cloned()
        .collect();
    if on {
        let mm = Mm(millimetres);
        constraints.push(if hole {
            Constraint::MinimumHoleLength(mm)
        } else {
            Constraint::MinimumInterHoleLength(mm)
        });
    }
    commit(scale, error, |builder| builder.constraints(constraints))
}

fn synced_line(focused: &mut bool, buffer: &mut String, current: &str, ui: &mut egui::Ui) -> bool {
    if !*focused && buffer != current {
        *buffer = current.to_string();
    }
    let response =
        ui.add(egui::TextEdit::singleline(buffer).desired_width(ui.available_width().max(80.0)));
    *focused = response.has_focus();
    response.changed()
}

fn synced_multiline(
    focused: &mut bool,
    buffer: &mut String,
    current: &str,
    ui: &mut egui::Ui,
) -> bool {
    if !*focused && buffer != current {
        *buffer = current.to_string();
    }
    let response = egui::TextEdit::multiline(buffer)
        .desired_rows(3)
        .desired_width(ui.available_width())
        .show(ui)
        .response;
    *focused = response.has_focus();
    response.changed()
}

fn blank_to_none(text: String) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

fn state_choices(current: &str) -> Vec<String> {
    let mut states = vec![
        String::new(),
        "INPROGRESS".to_string(),
        "COMPLETED".to_string(),
    ];
    if !current.is_empty() && !states.iter().any(|state| state == current) {
        states.push(current.to_string());
    }
    states
}

fn group_names(scale: &Scale) -> Vec<String> {
    scale
        .pipe_stops()
        .iter()
        .map(|group| group.name.clone())
        .filter(|name| !name.is_empty())
        .collect()
}

fn kind_code(track: &TrackDef) -> u8 {
    match track {
        TrackDef::Silent => 0,
        TrackDef::Note { .. } => 1,
        TrackDef::Percussion { .. } => 2,
        TrackDef::RegisterStart { .. } => 3,
        TrackDef::RegisterReset { .. } => 4,
    }
}

fn kind_label(kind: u8) -> &'static str {
    let text = crate::i18n::t();
    match kind {
        0 => text.kind_empty,
        1 => text.kind_note,
        2 => text.kind_percussion,
        3 => text.kind_register_on,
        _ => text.kind_register_off,
    }
}

fn track_kind(track: &TrackDef) -> &'static str {
    kind_label(kind_code(track))
}

fn track_detail(track: &TrackDef) -> String {
    match track {
        TrackDef::Note { midi, .. } | TrackDef::Percussion { midi, .. } => {
            editor_ui::note_text(*midi)
        }
        TrackDef::RegisterStart { group, stop, .. } => format!("{group} {stop}"),
        TrackDef::RegisterReset { group, .. } => group.clone(),
        TrackDef::Silent => String::new(),
    }
}

fn track_of_kind(kind: u8, previous: &TrackDef) -> TrackDef {
    let midi = match previous {
        TrackDef::Note { midi, .. } | TrackDef::Percussion { midi, .. } => *midi,
        _ => 60,
    };
    match kind {
        0 => TrackDef::Silent,
        1 => TrackDef::Note {
            midi,
            pipe_stop_group: None,
        },
        2 => TrackDef::Percussion {
            midi,
            delay: None,
            length: None,
        },
        3 => TrackDef::RegisterStart {
            group: String::new(),
            stop: String::new(),
            length: None,
            delay: None,
        },
        _ => TrackDef::RegisterReset {
            group: "ALL".into(),
            length: None,
            delay: None,
        },
    }
}

fn midi_row(ui: &mut egui::Ui, midi: &mut u8) -> bool {
    let mut value = *midi;
    let changed = ui
        .horizontal(|ui| {
            ui.label(crate::i18n::t().note_label);
            let drag = ui.add(egui::DragValue::new(&mut value).range(0..=127));
            ui.label(editor_ui::note_text(value));
            drag
        })
        .inner
        .changed();
    if changed {
        *midi = value;
    }
    changed
}

fn group_row(ui: &mut egui::Ui, scale: &Scale, group: &mut Option<String>) -> bool {
    let mut names = group_names(scale);
    if let Some(current) = group.as_ref() {
        if !current.is_empty() && !names.iter().any(|name| name == current) {
            names.push(current.clone());
        }
    }
    let mut chosen = group.clone().unwrap_or_default();
    let before = chosen.clone();
    ui.horizontal(|ui| {
        let text = crate::i18n::t();
        ui.label(text.pipe_stop);
        egui::ComboBox::from_id_salt("track-group")
            .selected_text(if chosen.is_empty() {
                text.none_choice
            } else {
                chosen.as_str()
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, String::new(), text.none_choice);
                for name in &names {
                    ui.selectable_value(&mut chosen, name.clone(), name);
                }
            });
    });
    if chosen != before {
        *group = blank_to_none(chosen);
        true
    } else {
        false
    }
}

fn optional_mm(ui: &mut egui::Ui, label: &str, hint: &str, value: &mut Option<Mm>) -> bool {
    let mut on = value.is_some();
    let mut millimetres = value.map(|mm| mm.0).unwrap_or(0.0);
    let mut edited = false;
    ui.horizontal(|ui| {
        edited |= ui.checkbox(&mut on, label).on_hover_text(hint).changed();
        if on {
            edited |= ui
                .add(
                    egui::DragValue::new(&mut millimetres)
                        .speed(0.1)
                        .range(0.0..=10_000.0)
                        .suffix(" mm"),
                )
                .changed();
        }
    });
    if edited {
        *value = on.then_some(Mm(millimetres));
    }
    edited
}
