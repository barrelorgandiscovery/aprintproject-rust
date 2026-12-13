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

    /// Draws the editor. `preface` is the top of the left column (the scale file actions).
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
            let wide = ui.available_width() >= crate::theme::WIDE;
            if wide {
                let gap = f32::from(crate::theme::SPACE_LG);
                let inner = ui.spacing().item_spacing;
                ui.spacing_mut().item_spacing.x = gap;
                ui.columns(2, |cols| {
                    cols[0].spacing_mut().item_spacing = inner;
                    cols[1].spacing_mut().item_spacing = inner;
                    preface(&mut cols[0]);
                    changed |= self.scale_block(&mut cols[0], scale);
                    cols[0].add_space(gap);
                    changed |= self.details_block(&mut cols[0], scale);
                    changed |= self.paper_block(&mut cols[1], scale);
                    cols[1].add_space(gap);
                    changed |= self.checks_block(&mut cols[1], scale);
                });
                ui.spacing_mut().item_spacing.x = inner.x;
            } else {
                preface(ui);
                changed |= self.scale_block(ui, scale);
                ui.add_space(f32::from(crate::theme::SPACE_LG));
                changed |= self.paper_block(ui, scale);
                ui.add_space(f32::from(crate::theme::SPACE_LG));
                changed |= self.checks_block(ui, scale);
            }
            ui.add_space(f32::from(crate::theme::SPACE_LG));
            changed |= self.stops_block(ui, scale);
            ui.add_space(f32::from(crate::theme::SPACE_LG));
            changed |= self.tracks_block(ui, scale);
            if !wide {
                ui.add_space(f32::from(crate::theme::SPACE_LG));
                changed |= self.details_block(ui, scale);
            }
        });
        changed
    }

    fn scale_block(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        editor_ui::section(
            ui,
            "Scale",
            "The name is written into the gamme file.",
            |ui| {
                if self.identity_ui(ui, scale) {
                    changed = true;
                    self.notice.clear();
                }
            },
        );
        changed
    }

    fn paper_block(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        editor_ui::section(
            ui,
            "Paper",
            "Positions are millimetres. Speed is millimetres per second.",
            |ui| {
                if self.geometry_ui(ui, scale) {
                    changed = true;
                    self.notice.clear();
                }
            },
        );
        changed
    }

    fn checks_block(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        editor_ui::section(
            ui,
            "Hole checks",
            "The book window reports holes that break these limits.",
            |ui| {
                if self.constraints_ui(ui, scale) {
                    changed = true;
                    self.notice.clear();
                }
            },
        );
        changed
    }

    fn stops_block(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        editor_ui::section(
            ui,
            "Pipe stops",
            "A note track can belong to a group. A register track turns a stop on or off.",
            |ui| {
                if self.stops_ui(ui, scale) {
                    changed = true;
                    self.notice.clear();
                }
            },
        );
        changed
    }

    fn tracks_block(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        editor_ui::section(
            ui,
            "Tracks",
            "Track 0 is the first row of the book.",
            |ui| {
                if self.tracks_ui(ui, scale) {
                    changed = true;
                }
            },
        );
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
        ui.horizontal(|ui| {
            ui.label("Name");
            let edited = synced_line(&mut self.name_focus, &mut self.name, scale.name(), ui);
            if edited {
                let name = self.name.clone();
                changed |= commit(scale, &mut self.error, |builder| builder.name(name));
            }
        });
        if !self.name_focus
            && self.name == scale.name()
            && self.error.starts_with("The scale needs a name")
        {
            self.error.clear();
        }
        ui.label("Notes");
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
            &format!(
                "{} tracks. Insert and remove them in Tracks below.",
                scale.tracks().len()
            ),
        );
        changed
    }

    fn details_ui(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        egui::CollapsingHeader::new("More about this scale")
            .id_salt("scale-more")
            .default_open(false)
            .show(ui, |ui| {
                editor_ui::hint_line(
                    ui,
                    "Contact, progress, and extra properties. The book window does not need these.",
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Contact")
                        .on_hover_text("Who to reach about this scale.");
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
                    ui.label("State")
                        .on_hover_text("How far this scale has been prepared.");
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
                    ui.label("Rendering")
                        .on_hover_text("Name of a rendering stored with the scale.");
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
                    .checkbox(&mut inverted, "Inverted view")
                    .on_hover_text("Track 0 is drawn at the other edge of the screen.")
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
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                changed |= mm_row(
                    ui,
                    "Width",
                    "Width of the paper strip.",
                    scale.width().0,
                    scale,
                    &mut self.error,
                    |builder, mm| builder.width(mm),
                );
                ui.end_row();
                changed |= mm_row(
                    ui,
                    "First track",
                    "Distance from the left edge of the paper to track 0.",
                    scale.first_track_axis().0,
                    scale,
                    &mut self.error,
                    |builder, mm| builder.first_track_axis(mm),
                );
                ui.end_row();
                changed |= mm_row(
                    ui,
                    "Between tracks",
                    "Distance from one track axis to the next.",
                    scale.intertrack().0,
                    scale,
                    &mut self.error,
                    |builder, mm| builder.intertrack(mm),
                );
                ui.end_row();
                changed |= mm_row(
                    ui,
                    "Perforation",
                    "Width of a hole across the paper.",
                    scale.track_width().0,
                    scale,
                    &mut self.error,
                    |builder, mm| builder.track_width(mm),
                );
                ui.end_row();
                ui.label("Speed").on_hover_text("How fast the book moves.");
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
        changed |= constraint_row(
            ui,
            "Minimum hole length",
            "A shorter hole is reported in the book window.",
            constraint_mm(scale, true),
            scale,
            &mut self.error,
            true,
        );
        changed |= constraint_row(
            ui,
            "Minimum gap",
            "A smaller gap between two holes on the same track is reported in the book window.",
            constraint_mm(scale, false),
            scale,
            &mut self.error,
            false,
        );
        changed
    }

    fn stops_ui(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        let mut groups = scale.pipe_stops().to_vec();
        let mut remove_group = None;
        if groups.is_empty() {
            editor_ui::hint_line(ui, "No pipe-stop groups yet. Add one below.");
        }
        let count = groups.len();
        editor_ui::columns_for(ui, 360.0, count, |ui, group_index| {
            ui.push_id(group_index, |ui| {
                editor_ui::fill_frame(ui, |ui| {
                    let group = &mut groups[group_index];
                    ui.horizontal(|ui| {
                        ui.label("Group name");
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
                        editor_ui::hint_line(ui, "This group has no stops yet.");
                    }
                    let mut remove_stop = None;
                    for (stop_index, stop) in group.stops.iter_mut().enumerate() {
                        ui.push_id(("stop", stop_index), |ui| {
                            ui.horizontal(|ui| {
                                ui.label("Stop");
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
                                    .checkbox(&mut stop.register_controlled, "Register")
                                    .on_hover_text(
                                        "A register track can turn this stop on or off. It then has its own samples.",
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                if editor_ui::danger_button(ui, "Remove stop")
                                    .on_hover_text("Remove this stop from the group.")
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
                        .button("Add stop")
                        .on_hover_text("Add a stop to this group.")
                        .clicked()
                    {
                        group.stops.push(PipeStop {
                            name: "STOP".into(),
                            register_controlled: true,
                        });
                        changed = true;
                    }
                    if editor_ui::danger_button(ui, "Remove group")
                        .on_hover_text(
                            "Remove this group and its stops. Tracks that name it keep the name.",
                        )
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
            ui.label("New group");
            ui.text_edit_singleline(&mut self.new_group);
            let ready = !self.new_group.trim().is_empty();
            if ui
                .add_enabled(ready, egui::Button::new("Add pipe-stop group"))
                .on_hover_text(if ready {
                    "Add a pipe-stop group."
                } else {
                    "Type a group name first."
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
        let mut from_run = false;
        let track_count = scale.tracks().len();
        let can_insert = track_count < MAX_TRACKS;
        let can_remove = self.selected.is_some() && track_count > 1;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(can_insert, egui::Button::new("Insert empty track"))
                .on_hover_text(if can_insert {
                    "Insert an empty track after the selected one."
                } else {
                    "A scale has at most 300 tracks."
                })
                .clicked()
            {
                changed |= self.insert_track(scale, TrackDef::Silent);
            }
            if ui
                .add_enabled(can_remove, egui::Button::new("Remove track"))
                .on_hover_text(if self.selected.is_none() {
                    "Select a track first."
                } else if track_count <= 1 {
                    "A scale keeps at least one track."
                } else {
                    "Remove the selected track."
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
        ui.add_space(8.0);
        editor_ui::fill_frame(ui, |ui| {
            ui.strong("Add several notes");
            editor_ui::hint_line(
                ui,
                "Appends note tracks at the end of the scale, one per step from the starting note.",
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("From");
                ui.add(egui::DragValue::new(&mut self.run_from).range(0..=127));
                ui.label(editor_ui::note_text(self.run_from));
                ui.label("Count");
                ui.add(egui::DragValue::new(&mut self.run_count).range(1..=128));
            });
            let groups = group_names(scale);
            let room = MAX_TRACKS.saturating_sub(scale.tracks().len());
            ui.horizontal(|ui| {
                ui.label("Pipe stop");
                egui::ComboBox::from_id_salt("note-run-group")
                    .selected_text(if self.run_group.is_empty() {
                        "None"
                    } else {
                        self.run_group.as_str()
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.run_group, String::new(), "None");
                        for name in &groups {
                            ui.selectable_value(&mut self.run_group, name.clone(), name);
                        }
                    });
                if ui
                    .add_enabled(room > 0, egui::Button::new("Insert notes"))
                    .on_hover_text(if room > 0 {
                        "Add these notes after the last track."
                    } else {
                        "A scale has at most 300 tracks."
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
        editor_ui::hint_line(ui, "Select a track in the list to edit it.");
        false
    }

    fn track_form(&mut self, ui: &mut egui::Ui, scale: &mut Scale, index: usize) -> bool {
        let mut track = scale.tracks()[index].clone();
        let mut edited = false;
        let mut kind = kind_code(&track);
        ui.horizontal(|ui| {
            ui.strong(format!("Track {index}"));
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
                editor_ui::hint_line(ui, "This track has no holes.");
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
                edited |= optional_mm(
                    ui,
                    "Delay",
                    "Millimetres of paper before this hole takes effect.",
                    delay,
                );
                edited |= optional_mm(
                    ui,
                    "Length",
                    "How long the hole stays open, in millimetres.",
                    length,
                );
            }
            TrackDef::RegisterStart {
                group,
                stop,
                length,
                delay,
            } => {
                editor_ui::hint_line(ui, "Turns this stop on.");
                ui.horizontal(|ui| {
                    ui.label("Group");
                    edited |= ui.text_edit_singleline(group).changed();
                    ui.label("Stop");
                    edited |= ui.text_edit_singleline(stop).changed();
                });
                edited |= optional_mm(
                    ui,
                    "Length",
                    "How long the hole stays open, in millimetres.",
                    length,
                );
                edited |= optional_mm(
                    ui,
                    "Delay",
                    "Millimetres of paper before this hole takes effect.",
                    delay,
                );
            }
            TrackDef::RegisterReset {
                group,
                length,
                delay,
            } => {
                editor_ui::hint_line(ui, "Turns stops off. Group ALL turns every stop off.");
                ui.horizontal(|ui| {
                    ui.label("Group");
                    edited |= ui.text_edit_singleline(group).changed();
                });
                edited |= optional_mm(
                    ui,
                    "Length",
                    "How long the hole stays open, in millimetres.",
                    length,
                );
                edited |= optional_mm(
                    ui,
                    "Delay",
                    "Millimetres of paper before this hole takes effect.",
                    delay,
                );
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
            self.error = format!("A scale has at most {MAX_TRACKS} tracks.");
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
            self.error = "Select a track, then remove it.".into();
            return false;
        };
        if scale.tracks().len() <= 1 {
            self.error = "A scale needs at least one track.".into();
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
            self.error = format!("A scale has at most {MAX_TRACKS} tracks.");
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
            self.error = format!(
                "Notes only go up to {}. Choose a lower starting note.",
                editor_ui::note_text(127)
            );
            return false;
        }
        let ok = commit(scale, &mut self.error, |builder| builder.tracks(tracks));
        if ok {
            self.notice = format!(
                "Added {added} notes from {}.",
                editor_ui::note_text(self.run_from)
            );
            if added < usize::from(self.run_count) {
                self.notice.push_str(&format!(
                    " Stopped at 300 tracks or at {}.",
                    editor_ui::note_text(127)
                ));
            }
        }
        ok
    }

    fn properties_ui(&mut self, ui: &mut egui::Ui, scale: &mut Scale) -> bool {
        let mut changed = false;
        ui.strong("Extra properties");
        editor_ui::hint_line(ui, "Kept with the scale when you save.");
        let mut properties = scale.properties().clone();
        let mut remove = None;
        for (key, value) in properties.iter_mut() {
            ui.horizontal(|ui| {
                ui.monospace(key);
                if ui.text_edit_singleline(value).changed() {
                    changed = true;
                }
                if ui.button("Remove").clicked() {
                    remove = Some(key.clone());
                }
            });
        }
        if let Some(key) = remove {
            properties.remove(&key);
            changed = true;
        }
        ui.horizontal(|ui| {
            ui.label("New property");
            ui.text_edit_singleline(&mut self.new_property);
            let ready = !self.new_property.trim().is_empty();
            if ui
                .add_enabled(ready, egui::Button::new("Add property"))
                .on_hover_text(if ready {
                    "Add this property."
                } else {
                    "Type a property name first."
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
                ScaleError::EmptyName => {
                    "The scale needs a name. Type one to keep this change.".into()
                }
                ScaleError::NonPositive { field } => format!(
                    "{} must be greater than zero. The previous value is still in use.",
                    measure_label(field)
                ),
                ScaleError::EmptyTracks => "A scale needs at least one track.".into(),
            };
            false
        }
    }
}

fn measure_label(field: &str) -> &str {
    match field {
        "width" => "Width",
        "first track axis" => "First track",
        "track width" => "Perforation",
        "intertrack" => "Between tracks",
        "speed" => "Speed",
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
    match kind {
        0 => "Empty",
        1 => "Note",
        2 => "Percussion",
        3 => "Register on",
        _ => "Register off",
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
            ui.label("Note");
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
        ui.label("Pipe stop");
        egui::ComboBox::from_id_salt("track-group")
            .selected_text(if chosen.is_empty() {
                "None"
            } else {
                chosen.as_str()
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, String::new(), "None");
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
