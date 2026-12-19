//! Visual choice of an instrument, from the format and the capabilities of its scale.
//!
//! A card shows the name, the picture when the bundle has one, the paper, the
//! tracks, and what the instrument can play. A narrower panel keeps a list and
//! shows the same facts under the choice. The scale editor stays the place that
//! changes those facts.

use aprint_kernel::{RegisterCommand, Scale, ScaleProfile, TrackDef, TrackIndex};
use eframe::egui;

use crate::editor_ui;
use crate::theme;

/// Width of one instrument card, used to decide how many columns fit.
pub const CARD_WIDTH: f32 = 280.0;

/// One instrument or scale a person can pick.
#[derive(Clone, Copy)]
pub struct Offer<'a> {
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub scale: &'a Scale,
    /// Decoded picture from the bundle, when it has one.
    pub picture: Option<&'a egui::TextureHandle>,
}

/// Longest side of a picture decoded for a card or a definition.
const PICTURE_MAX: u32 = 300;
/// Height of the picture on a card.
const CARD_PICTURE: f32 = 88.0;
/// Height of the picture on the definition.
const DEFINITION_PICTURE: f32 = 160.0;

/// Filter, then one card per matching offer. Returns the index in `offers`.
pub fn picker(
    ui: &mut egui::Ui,
    offers: &[Offer<'_>],
    filter: &mut String,
    selected: Option<&str>,
    folder_open: bool,
) -> Option<usize> {
    let text = crate::i18n::t();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
        ui.label(text.filter);
        ui.text_edit_singleline(filter);
    });
    if !folder_open {
        ui.label(text.open_folder_first);
        return None;
    }
    if offers.is_empty() {
        ui.label(text.no_instruments);
        return None;
    }
    let shown = matching(offers, filter);
    if shown.is_empty() {
        ui.label(text.no_instruments);
        return None;
    }
    let mut picked = None;
    let span_mm = shown
        .iter()
        .map(|&index| offers[index].scale.width().0)
        .fold(0.0_f64, f64::max);
    editor_ui::columns_for(ui, CARD_WIDTH, shown.len(), |ui, slot| {
        let index = shown[slot];
        let offer = offers[index];
        let is_selected = selected == Some(offer.name);
        if card(ui, offer, is_selected, span_mm).clicked() {
            picked = Some(index);
        }
        ui.add_space(f32::from(theme::SPACE_SM));
    });
    picked
}

/// A list of names, then the definition of the current choice.
pub fn choice(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    offers: &[Offer<'_>],
    selected: Option<usize>,
) -> Option<usize> {
    let text = crate::i18n::t();
    if offers.is_empty() {
        ui.label(text.no_instruments);
        return None;
    }
    let current = selected
        .and_then(|index| offers.get(index).map(|offer| offer.name))
        .unwrap_or(text.choose_instrument);
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
        ui.label(label);
        egui::ComboBox::from_id_salt(id)
            .selected_text(current)
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for (index, offer) in offers.iter().enumerate() {
                    if ui
                        .selectable_label(selected == Some(index), offer.name)
                        .clicked()
                    {
                        picked = Some(index);
                    }
                }
            });
    });
    if let Some(index) = selected.and_then(|index| offers.get(index).map(|_| index)) {
        ui.add_space(f32::from(theme::SPACE_SM));
        if let Some(picture) = offers[index].picture {
            show_picture(ui, picture, DEFINITION_PICTURE);
            ui.add_space(f32::from(theme::SPACE_SM));
        }
        facts(ui, offers[index].scale, true);
    }
    picked
}

/// The format and the capabilities of `scale`. `full` adds the paper measures.
pub fn facts(ui: &mut egui::Ui, scale: &Scale, full: bool) {
    let text = crate::i18n::t();
    let profile = scale.profile();
    paper_strip(ui, scale, scale.width().0);
    ui.add_space(f32::from(theme::SPACE_SM));
    ui.label(format_line(scale, profile.track_count));
    if full {
        ui.label(paper_line(scale));
        ui.label(crate::i18n::fill(
            text.instrument_speed_line,
            &[("speed", &speed_text(scale.speed_mm_s()))],
        ));
        ui.label(tracks_line(&profile));
    }
    capability_plate(ui, &profile, full);
    ui.label(limits_line(&profile));
}

/// Read-only definition copied onto a new book.
pub fn definition(
    ui: &mut egui::Ui,
    name: &str,
    description: Option<&str>,
    scale: &Scale,
    picture: Option<&egui::TextureHandle>,
) {
    let text = crate::i18n::t();
    editor_ui::section(
        ui,
        text.instrument_definition,
        text.instrument_definition_hint,
        |ui| {
            ui.strong(name);
            if scale.name() != name {
                ui.label(crate::i18n::fill(
                    text.instrument_scale_name,
                    &[("name", scale.name())],
                ));
            }
            if let Some(picture) = picture {
                ui.add_space(f32::from(theme::SPACE_SM));
                show_picture(ui, picture, DEFINITION_PICTURE);
            }
            if let Some(description) = description.filter(|value| !value.is_empty()) {
                editor_ui::hint_line(ui, description);
            }
            ui.add_space(f32::from(theme::SPACE_SM));
            facts(ui, scale, true);
        },
    );
}

/// Decode a JPEG and keep it as a texture. A picture that cannot be read is left out.
pub fn load_picture(ctx: &egui::Context, key: &str, bytes: &[u8]) -> Option<egui::TextureHandle> {
    let thumb = thumbnail_rgba(bytes).ok()?;
    let color =
        egui::ColorImage::from_rgba_unmultiplied([thumb.0 as usize, thumb.1 as usize], &thumb.2);
    Some(ctx.load_texture(key, color, egui::TextureOptions::LINEAR))
}

fn card(ui: &mut egui::Ui, offer: Offer<'_>, selected: bool, span_mm: f64) -> egui::Response {
    let fill = if selected {
        ui.visuals().selection.bg_fill
    } else {
        theme::WINDOW
    };
    let stroke = if selected {
        egui::Stroke::new(1.0_f32, theme::ACCENT)
    } else {
        egui::Stroke::new(1.0_f32, theme::STROKE)
    };
    let inner = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .inner_margin(theme::SPACE_MD)
        .corner_radius(4)
        .show(ui, |ui| {
            let width = ui.available_width();
            if width.is_finite() {
                ui.set_min_width(width);
            }
            ui.strong(offer.name);
            if let Some(picture) = offer.picture {
                ui.add_space(f32::from(theme::SPACE_SM));
                show_picture(ui, picture, CARD_PICTURE);
            }
            ui.add_space(f32::from(theme::SPACE_SM));
            paper_strip(ui, offer.scale, span_mm);
            ui.add_space(f32::from(theme::SPACE_SM));
            facts_brief(ui, offer.scale);
            if let Some(description) = offer.description.filter(|value| !value.is_empty()) {
                editor_ui::hint_line(ui, description);
            }
        });
    inner.response.interact(egui::Sense::click())
}

fn facts_brief(ui: &mut egui::Ui, scale: &Scale) {
    let profile = scale.profile();
    ui.label(format_line(scale, profile.track_count));
    capability_plate(ui, &profile, false);
    ui.label(limits_line(&profile));
}

/// Notes, pipe stops, and percussion, in that order. `full` adds the stops
/// and the register commands.
fn capability_plate(ui: &mut egui::Ui, profile: &ScaleProfile, full: bool) {
    let text = crate::i18n::t();
    ui.add_space(f32::from(theme::SPACE_SM));
    ui.label(text.instrument_notes_heading);
    if full {
        editor_ui::hint_line(ui, text.instrument_notes_hint);
    }
    notes_bars(ui, profile);
    if !profile.groups.is_empty() {
        ui.add_space(f32::from(theme::SPACE_SM));
        ui.label(text.instrument_jeux_heading);
        if full {
            editor_ui::hint_line(ui, text.instrument_jeux_hint);
            jeux_stops(ui, profile);
        } else {
            ui.label(groups_line(profile));
        }
    }
    ui.add_space(f32::from(theme::SPACE_SM));
    ui.label(text.instrument_percussion_heading);
    if profile.percussion.is_empty() {
        ui.label(text.instrument_no_percussion);
    } else {
        if full {
            editor_ui::hint_line(ui, text.instrument_percussion_hint);
        }
        percussion_marks(ui, profile);
    }
}

fn notes_bars(ui: &mut egui::Ui, profile: &ScaleProfile) {
    let text = crate::i18n::t();
    if profile.lowest_note.is_none() {
        ui.label(text.instrument_no_notes);
        return;
    }
    if profile.groups.is_empty() {
        if let (Some(low), Some(high)) = (profile.lowest_note, profile.highest_note) {
            range_row(
                ui,
                text.instrument_notes_heading,
                low,
                high,
                profile.note_count,
                NOTE,
            );
        }
        return;
    }
    for group in &profile.groups {
        match (group.lowest_note, group.highest_note) {
            (Some(low), Some(high)) => {
                range_row(
                    ui,
                    &group.name,
                    low,
                    high,
                    group.note_count,
                    group_ink(&group.name),
                );
            }
            _ => {
                ui.label(crate::i18n::fill(
                    text.instrument_groups_line,
                    &[("names", &group.name)],
                ));
            }
        }
    }
}

fn range_row(ui: &mut egui::Ui, name: &str, low: u8, high: u8, notes: usize, ink: egui::Color32) {
    let text = crate::i18n::t();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
        ui.label(name);
        ui.label(crate::i18n::fill(
            text.instrument_jeu_range,
            &[
                ("from", aprint_kernel::midi_label(i32::from(low)).as_str()),
                ("to", aprint_kernel::midi_label(i32::from(high)).as_str()),
                ("notes", &notes.to_string()),
            ],
        ));
    });
    let height = 12.0;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(48.0), height),
        egui::Sense::hover(),
    );
    response.on_hover_text(crate::i18n::fill(
        text.instrument_notes_hover,
        &[
            ("name", name),
            ("from", &editor_ui::note_text(low)),
            ("to", &editor_ui::note_text(high)),
            ("notes", &notes.to_string()),
        ],
    ));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, 2.0, DESK);
        let (left, right) = pitch_span(low, high);
        let bar = egui::Rect::from_min_max(
            egui::pos2(rect.left() + left * rect.width(), rect.top()),
            egui::pos2(rect.left() + right * rect.width(), rect.bottom()),
        );
        painter.rect_filled(bar, 2.0, ink);
    }
}

fn jeux_stops(ui: &mut egui::Ui, profile: &ScaleProfile) {
    let text = crate::i18n::t();
    for group in &profile.groups {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
            ui.label(&group.name);
            if group.stops.is_empty() {
                ui.label(text.instrument_jeu_no_stops);
            } else {
                for stop in &group.stops {
                    if stop.register_controlled {
                        ui.label(crate::i18n::fill(
                            text.instrument_stop_carton,
                            &[("name", &stop.name)],
                        ));
                    } else {
                        ui.label(&stop.name);
                    }
                }
            }
        });
    }
    if profile.register_commands.is_empty() {
        ui.label(text.instrument_no_register_tracks);
    } else {
        let names = profile
            .register_commands
            .iter()
            .map(command_text)
            .collect::<Vec<_>>()
            .join(" · ");
        ui.label(crate::i18n::fill(
            text.instrument_register_commands,
            &[("names", &names)],
        ));
    }
}

fn command_text(command: &RegisterCommand) -> String {
    let text = crate::i18n::t();
    match command {
        RegisterCommand::Start { group, stop } => crate::i18n::fill(
            text.instrument_register_on,
            &[("group", group), ("stop", stop)],
        ),
        RegisterCommand::Reset { group } => {
            let group = if group == "ALL" {
                text.instrument_register_all
            } else {
                group.as_str()
            };
            crate::i18n::fill(text.instrument_register_off, &[("group", group)])
        }
    }
}

fn percussion_marks(ui: &mut egui::Ui, profile: &ScaleProfile) {
    let text = crate::i18n::t();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_SM);
        for voice in &profile.percussion {
            let count = if voice.track_count == 1 {
                text.instrument_perc_one.to_string()
            } else {
                crate::i18n::fill(
                    text.instrument_perc_tracks,
                    &[("count", &voice.track_count.to_string())],
                )
            };
            ui.label(format!("{} · {count}", editor_ui::note_text(voice.midi)));
        }
    });
}

/// Lowest and highest MIDI shown on a note bar. C2 to C8 covers the sample scales.
const PITCH_MIN: u8 = 24;
const PITCH_MAX: u8 = 96;

/// Start and end of a note bar, as a share of the pitch axis.
fn pitch_span(low: u8, high: u8) -> (f32, f32) {
    let span = f32::from(PITCH_MAX - PITCH_MIN);
    let start = (f32::from(low.saturating_sub(PITCH_MIN)) / span).clamp(0.0, 1.0);
    let end = (f32::from(high.saturating_sub(PITCH_MIN)) / span).clamp(0.0, 1.0);
    let end = end.max(start + 0.02).min(1.0);
    (start, end)
}

/// Paper of the carton, seen across its width. `span_mm` is the widest carton
/// in the same list, so a narrower carton draws a shorter strip.
fn paper_strip(ui: &mut egui::Ui, scale: &Scale, span_mm: f64) {
    let text = crate::i18n::t();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
        ui.label(text.paper);
        ui.label(crate::i18n::fill(
            text.instrument_paper_width,
            &[("width", &mm_text(scale.width().0))],
        ));
        ui.label(text.instrument_track0);
    });
    let height = 36.0;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(48.0), height),
        egui::Sense::hover(),
    );
    response.on_hover_text(text.instrument_paper_hover);
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, DESK);
    let width = scale.width().0;
    if !(width.is_finite() && width > 0.0) {
        return;
    }
    let paper_w = (rect.width() * paper_fraction(width, span_mm)).max(8.0);
    let paper = egui::Rect::from_min_size(rect.min, egui::vec2(paper_w, rect.height()));
    painter.rect_filled(paper, 2.0, PAPER);
    painter.rect_stroke(
        paper,
        2.0,
        egui::Stroke::new(1.0_f32, theme::STROKE),
        egui::StrokeKind::Inside,
    );
    let inverted = scale.preferred_viewed_inverted();
    let inset = 3.0;
    let top = paper.top() + inset;
    let bottom = paper.bottom() - inset;
    for (index, track) in scale.tracks().iter().enumerate() {
        let Ok(index) = u16::try_from(index) else {
            break;
        };
        let axis = scale.track_axis(TrackIndex(index)).0;
        let across = if inverted { width - axis } else { axis };
        let x = paper.left() + (across / width) as f32 * paper.width();
        let band_mm = scale
            .track_width()
            .0
            .min(scale.intertrack().0 * 0.72)
            .max(0.4);
        let half = ((band_mm / width) as f32 * paper.width() * 0.5).max(1.0);
        let band = egui::Rect::from_min_max(
            egui::pos2((x - half).max(paper.left() + 1.0), top),
            egui::pos2((x + half).min(paper.right() - 1.0), bottom),
        );
        if band.width() >= 0.5 {
            painter.rect_filled(band, 0.0, track_ink(track));
        }
    }
    let zero_x = if inverted {
        paper.right() - 1.0
    } else {
        paper.left() + 1.0
    };
    painter.line_segment(
        [
            egui::pos2(zero_x, paper.top()),
            egui::pos2(zero_x, paper.bottom()),
        ],
        egui::Stroke::new(2.0_f32, TRACK0),
    );
    let zero_align = if inverted {
        egui::Align2::RIGHT_CENTER
    } else {
        egui::Align2::LEFT_CENTER
    };
    painter.text(
        egui::pos2(zero_x, paper.center().y),
        zero_align,
        "0",
        egui::FontId::proportional(11.0),
        TRACK0,
    );
}

/// Share of the drawing used by a carton of `width_mm`, against `span_mm`.
fn paper_fraction(width_mm: f64, span_mm: f64) -> f32 {
    if !(width_mm.is_finite() && width_mm > 0.0 && span_mm.is_finite() && span_mm > 0.0) {
        return 1.0;
    }
    ((width_mm / span_mm) as f32).clamp(0.12, 1.0)
}

fn track_ink(track: &TrackDef) -> egui::Color32 {
    match track {
        TrackDef::Note {
            pipe_stop_group: Some(name),
            ..
        } => group_ink(name),
        TrackDef::Note { .. } => NOTE,
        TrackDef::Percussion { .. } => PERCUSSION,
        TrackDef::RegisterStart { .. } => REGISTER_ON,
        TrackDef::RegisterReset { .. } => REGISTER_OFF,
        TrackDef::Silent => SILENT,
    }
}

fn group_ink(name: &str) -> egui::Color32 {
    match name {
        "ACCOMPAGNEMENT" => ACCOMPANIMENT,
        "CHANT" => MELODY,
        "CHANT3" => MELODY3,
        "CONTRECHAMP" => COUNTER,
        "BASSE" => BASS,
        _ => NOTE,
    }
}

/// Desk behind a carton that is narrower than the widest one in the list.
const DESK: egui::Color32 = egui::Color32::from_rgb(214, 210, 202);
/// Paper of the carton.
const PAPER: egui::Color32 = egui::Color32::from_rgb(250, 248, 244);
/// Track 0, the same brown as the reference edge on the book.
const TRACK0: egui::Color32 = egui::Color32::from_rgb(112, 48, 28);
const NOTE: egui::Color32 = egui::Color32::from_rgb(90, 90, 90);
const PERCUSSION: egui::Color32 = egui::Color32::from_rgb(120, 84, 48);
const REGISTER_ON: egui::Color32 = egui::Color32::from_rgb(210, 120, 30);
const REGISTER_OFF: egui::Color32 = egui::Color32::from_rgb(190, 90, 130);
const SILENT: egui::Color32 = egui::Color32::from_rgb(196, 190, 180);
const ACCOMPANIMENT: egui::Color32 = egui::Color32::from_rgb(46, 125, 70);
const MELODY: egui::Color32 = egui::Color32::from_rgb(176, 48, 40);
const MELODY3: egui::Color32 = egui::Color32::from_rgb(20, 150, 170);
const COUNTER: egui::Color32 = egui::Color32::from_rgb(40, 80, 170);
const BASS: egui::Color32 = egui::Color32::from_rgb(70, 70, 70);

fn show_picture(ui: &mut egui::Ui, texture: &egui::TextureHandle, max_height: f32) {
    let text = crate::i18n::t();
    ui.add(
        egui::Image::from_texture(texture)
            .max_width(ui.available_width())
            .max_height(max_height)
            .fit_to_original_size(1.0)
            .alt_text(text.picture_alt),
    );
}

/// Decode a JPEG and fit it inside [`PICTURE_MAX`], keeping the aspect ratio.
fn thumbnail_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), ()> {
    let image = image::load_from_memory(bytes).map_err(|_| ())?;
    let (width, height) = (image.width(), image.height());
    if width == 0 || height == 0 {
        return Err(());
    }
    let image = if width > PICTURE_MAX || height > PICTURE_MAX {
        let (width, height) = fit_edge(width, height, PICTURE_MAX);
        image.resize_exact(width, height, image::imageops::FilterType::Triangle)
    } else {
        image
    };
    let rgba = image.to_rgba8();
    Ok((rgba.width(), rgba.height(), rgba.into_raw()))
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

fn matching(offers: &[Offer<'_>], filter: &str) -> Vec<usize> {
    let query = filter.trim().to_lowercase();
    offers
        .iter()
        .enumerate()
        .filter(|(_, offer)| query.is_empty() || offer.name.to_lowercase().contains(&query))
        .map(|(index, _)| index)
        .collect()
}

fn format_line(scale: &Scale, tracks: usize) -> String {
    crate::i18n::fill(
        crate::i18n::t().instrument_format,
        &[
            ("width", &mm_text(scale.width().0)),
            ("tracks", &tracks.to_string()),
            ("speed", &speed_text(scale.speed_mm_s())),
        ],
    )
}

fn paper_line(scale: &Scale) -> String {
    crate::i18n::fill(
        crate::i18n::t().instrument_paper,
        &[
            ("width", &mm_text(scale.width().0)),
            ("axis", &mm_text(scale.first_track_axis().0)),
            ("gap", &mm_text(scale.intertrack().0)),
            ("hole", &mm_text(scale.track_width().0)),
        ],
    )
}

fn tracks_line(profile: &aprint_kernel::ScaleProfile) -> String {
    crate::i18n::fill(
        crate::i18n::t().instrument_tracks_line,
        &[
            ("notes", &profile.note_count.to_string()),
            ("percussion", &profile.percussion_count.to_string()),
            ("registers", &profile.register_count.to_string()),
            ("silent", &profile.silent_count.to_string()),
        ],
    )
}

fn groups_line(profile: &aprint_kernel::ScaleProfile) -> String {
    if profile.group_names.is_empty() {
        crate::i18n::t().instrument_no_groups.to_string()
    } else {
        crate::i18n::fill(
            crate::i18n::t().instrument_groups_line,
            &[("names", &profile.group_names.join(", "))],
        )
    }
}

fn limits_line(profile: &aprint_kernel::ScaleProfile) -> String {
    let text = crate::i18n::t();
    match (profile.min_hole, profile.min_gap) {
        (Some(hole), Some(gap)) => crate::i18n::fill(
            text.instrument_limits,
            &[("hole", &mm_text(hole.0)), ("gap", &mm_text(gap.0))],
        ),
        (Some(hole), None) => {
            crate::i18n::fill(text.instrument_limit_hole, &[("hole", &mm_text(hole.0))])
        }
        (None, Some(gap)) => {
            crate::i18n::fill(text.instrument_limit_gap, &[("gap", &mm_text(gap.0))])
        }
        (None, None) => text.instrument_no_limits.to_string(),
    }
}

fn mm_text(mm: f64) -> String {
    if (mm - mm.round()).abs() < 0.05 {
        format!("{}", mm.round() as i64)
    } else {
        format!("{mm:.1}")
    }
}

fn speed_text(speed: f64) -> String {
    if (speed - speed.round()).abs() < 0.05 {
        format!("{}", speed.round() as i64)
    } else {
        format!("{speed:.1}")
    }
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
            .tracks(vec![
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: None,
                },
                TrackDef::Note {
                    midi: 64,
                    pipe_stop_group: None,
                },
            ])
            .build()
            .expect("scale")
    }

    #[test]
    fn a_whole_millimetre_drops_the_decimal() {
        assert_eq!(mm_text(200.0), "200");
        assert_eq!(mm_text(8.5), "8.5");
        assert_eq!(speed_text(70.0), "70");
        assert_eq!(speed_text(45.5), "45.5");
    }

    #[test]
    fn the_filter_keeps_the_matching_offer() {
        let jazz = scale();
        let other = ScaleBuilder::new("Limonaire")
            .width(Mm(200.0))
            .first_track_axis(Mm(8.0))
            .track_width(Mm(3.0))
            .intertrack(Mm(3.5))
            .speed_mm_s(70.0)
            .tracks(vec![TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            }])
            .build()
            .expect("scale");
        let offers = [
            Offer {
                name: "Jazz",
                description: None,
                scale: &jazz,
                picture: None,
            },
            Offer {
                name: "Limonaire",
                description: None,
                scale: &other,
                picture: None,
            },
        ];
        assert_eq!(matching(&offers, "  jazz "), vec![0]);
        assert_eq!(matching(&offers, ""), vec![0, 1]);
        assert!(matching(&offers, "missing").is_empty());
    }

    #[test]
    fn a_narrower_carton_draws_a_shorter_strip() {
        assert!((paper_fraction(70.0, 367.0) - 70.0 / 367.0).abs() < 0.001);
        assert_eq!(paper_fraction(367.0, 367.0), 1.0);
        assert_eq!(paper_fraction(20.0, 367.0), 0.12);
        assert_eq!(paper_fraction(0.0, 200.0), 1.0);
    }

    #[test]
    fn a_higher_note_draws_farther_along_the_bar() {
        let (low_start, low_end) = pitch_span(48, 55);
        let (high_start, high_end) = pitch_span(67, 84);
        assert!(low_start < high_start);
        assert!(low_end < high_end);
        assert!(high_end <= 1.0);
        let (same_start, same_end) = pitch_span(60, 60);
        assert!(same_end > same_start);
    }
}
