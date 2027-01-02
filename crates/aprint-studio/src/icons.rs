//! One TrueType icon font for menu commands, toolbar controls, and tabs.
//!
//! Phosphor Regular (`assets/icons/Phosphor.ttf`, MIT) is loaded by
//! [`install`] from [`crate::theme::install`]. Outlines are rasterized at the
//! window's pixels per point, so a mark stays sharp when the scale changes.
//!
//! Each role is one glyph. The same role uses that glyph everywhere. A
//! different role uses a different glyph, including when the English word is
//! the same: [`MUSICAL_SCALE`] is the scale page, [`STRETCH`] is the time tool.

use eframe::egui;

/// Font family passed to [`egui::FontFamily::Name`].
pub const FAMILY: &str = "aprint-icons";

const FONT: &[u8] = include_bytes!("../assets/icons/Phosphor.ttf");

/// Phosphor draws the mark inside the em. Two points over the word matches the ink to the label.
const ICON_OVER_TEXT: f32 = 2.0;

/// An open book. Open book, and each book tab.
pub const BOOK: char = '\u{E0E6}';
/// Close the book on this tab.
pub const CLOSE: char = '\u{E4F6}';
/// A closed book. New book. Not [`BOOK`].
pub const NEW_BOOK: char = '\u{E0E2}';
/// A folder. Open the instrument folder.
pub const FOLDER: char = '\u{E256}';
/// A bundle. Open an instrument file.
pub const BUNDLE: char = '\u{E390}';
/// Write the current file.
pub const SAVE: char = '\u{E248}';
/// Write a new file. Save as, and Save as 2010.
pub const SAVE_AS: char = '\u{E236}';
/// Bring a file in.
pub const IMPORT: char = '\u{E232}';
/// Put the shipped scales back.
pub const RESTORE: char = '\u{E038}';
pub const UNDO: char = '\u{E08A}';
pub const REDO: char = '\u{E08C}';
/// Select every hole.
pub const SELECT_ALL: char = '\u{E746}';
/// The select tool.
pub const SELECT: char = '\u{E1DC}';
/// Select every hole in a time range. Columns, because time runs across the book.
pub const SELECT_TIME: char = '\u{E546}';
/// Select every hole on a range of tracks. A horizontal split of the strip.
pub const SELECT_TRACKS: char = '\u{E870}';
/// Drop the selection. The holes stay.
pub const CLEAR_SELECTION: char = '\u{E69E}';
/// Remove the selected holes.
pub const DELETE: char = '\u{E4A6}';
pub const COPY: char = '\u{E1CA}';
pub const PASTE: char = '\u{E198}';
pub const MERGE: char = '\u{E280}';
/// Move pitch up or down.
pub const TRANSPOSE: char = '\u{E098}';
/// The instrument editor.
pub const INSTRUMENT: char = '\u{E9C8}';
/// The model editor. A graph of blocks.
pub const MODEL: char = '\u{EB58}';
pub const PAN: char = '\u{E298}';
/// Draw or cut a hole.
pub const CREATE: char = '\u{E3B4}';
/// Punch a hole of a fixed width, or close that span.
pub const PUNCH: char = '\u{EA48}';
/// Open or close a gap.
pub const SPACE: char = '\u{E534}';
/// Stretch hole times. The toolbar label is still "Scale".
pub const STRETCH: char = '\u{E0A0}';
pub const ZOOM_IN: char = '\u{E310}';
pub const ZOOM_OUT: char = '\u{E30E}';
/// Drag a rectangle to zoom. Shift zooms out.
pub const ZOOM_BOX: char = '\u{E6CE}';
/// Open preferences.
pub const PREFERENCES: char = '\u{E270}';
/// The Labels page of Preferences. Text marks, not [`LANGUAGE`].
pub const LABELS: char = '\u{E6EE}';
/// The Toolbar page of Preferences.
pub const TOOLBAR: char = '\u{ECA0}';
pub const FIT: char = '\u{E626}';
pub const PLAY: char = '\u{E3D0}';
/// Return the playhead to the start of the book.
pub const REWIND: char = '\u{E6A8}';
pub const STOP: char = '\u{E46C}';
/// Hear the book at a time.
pub const AUDITION: char = '\u{E70C}';
/// The General page.
pub const GENERAL: char = '\u{E2C8}';
/// The musical scale page. Not [`STRETCH`].
pub const MUSICAL_SCALE: char = '\u{E340}';
pub const SOUNDS: char = '\u{E802}';
/// Percussion pads. This font has no drum; the word on the tab is "Drums".
pub const DRUMS: char = '\u{E190}';
pub const SCRIPTS: char = '\u{E1BC}';
/// Lua canvas tools stored in the instrument repository.
pub const LUA_TOOLS: char = '\u{E5D4}';
/// The in-studio assistant.
pub const ASSISTANT: char = '\u{E168}';
/// Dictate a question to the assistant.
pub const MICROPHONE: char = '\u{E326}';
/// Open the platform help page.
pub const HELP: char = '\u{E3E8}';
/// Choose the interface language.
pub const LANGUAGE: char = '\u{E4A2}';
/// Video to a book image.
pub const FILM: char = '\u{E792}';
/// Suggest the capture handles from the carton motion.
pub const AUTODETECT: char = '\u{E5B6}';
/// Paper measures of the scale.
pub const PAPER: char = '\u{E6A6}';
/// Hole-length and gap checks.
pub const HOLE_CHECKS: char = '\u{E606}';
/// Pipe-stop groups.
pub const PIPE_STOPS: char = '\u{E2A0}';
/// Track list of the scale.
pub const TRACKS: char = '\u{E5A2}';
/// Piano-roll score under the carton.
pub const SCORE: char = '\u{E33C}';
/// Fold the score strip to its title bar.
pub const FOLD: char = '\u{E136}';
/// Unfold the score strip.
pub const UNFOLD: char = '\u{E13C}';
/// Double a note one octave higher.
pub const OCTAVE_UP: char = '\u{E08E}';
/// Double a note one octave lower.
pub const OCTAVE_DOWN: char = '\u{E03E}';
/// Shorten notes so the pipe speaks again.
pub const PICK: char = '\u{EAE0}';
/// Join notes so the pipe stays open.
pub const LIGATURE: char = '\u{E2E2}';

/// Every role the chrome uses. A new mark is added here and in the design-system reference.
#[cfg_attr(not(test), allow(dead_code))]
pub const ROLES: &[(&str, char)] = &[
    ("book", BOOK),
    ("close", CLOSE),
    ("new book", NEW_BOOK),
    ("folder", FOLDER),
    ("bundle", BUNDLE),
    ("save", SAVE),
    ("save as", SAVE_AS),
    ("import", IMPORT),
    ("restore", RESTORE),
    ("undo", UNDO),
    ("redo", REDO),
    ("select all", SELECT_ALL),
    ("select", SELECT),
    ("select time", SELECT_TIME),
    ("select tracks", SELECT_TRACKS),
    ("clear selection", CLEAR_SELECTION),
    ("delete", DELETE),
    ("copy", COPY),
    ("paste", PASTE),
    ("merge", MERGE),
    ("transpose", TRANSPOSE),
    ("instrument", INSTRUMENT),
    ("model", MODEL),
    ("pan", PAN),
    ("create", CREATE),
    ("punch", PUNCH),
    ("space", SPACE),
    ("stretch", STRETCH),
    ("zoom in", ZOOM_IN),
    ("zoom out", ZOOM_OUT),
    ("zoom box", ZOOM_BOX),
    ("preferences", PREFERENCES),
    ("labels", LABELS),
    ("toolbar", TOOLBAR),
    ("fit", FIT),
    ("play", PLAY),
    ("rewind", REWIND),
    ("stop", STOP),
    ("audition", AUDITION),
    ("general", GENERAL),
    ("musical scale", MUSICAL_SCALE),
    ("sounds", SOUNDS),
    ("drums", DRUMS),
    ("scripts", SCRIPTS),
    ("lua tools", LUA_TOOLS),
    ("assistant", ASSISTANT),
    ("microphone", MICROPHONE),
    ("help", HELP),
    ("language", LANGUAGE),
    ("film", FILM),
    ("autodetect", AUTODETECT),
    ("paper", PAPER),
    ("hole checks", HOLE_CHECKS),
    ("pipe stops", PIPE_STOPS),
    ("tracks", TRACKS),
    ("score", SCORE),
    ("fold score", FOLD),
    ("unfold score", UNFOLD),
    ("octave up", OCTAVE_UP),
    ("octave down", OCTAVE_DOWN),
    ("pick notes", PICK),
    ("ligature", LIGATURE),
];

pub fn install(ctx: &egui::Context) {
    ctx.add_font(egui::epaint::text::FontInsert::new(
        "Phosphor",
        egui::FontData::from_static(FONT),
        vec![egui::epaint::text::InsertFontFamily {
            family: egui::FontFamily::Name(FAMILY.into()),
            priority: egui::epaint::text::FontPriority::Highest,
        }],
    ));
}

/// Icon, then the word, `space_xs` apart. [`egui::Color32::PLACEHOLDER`] lets the widget pick the ink.
pub fn labeled(ui: &egui::Ui, icon: char, label: &str) -> egui::WidgetText {
    labeled_color(ui, icon, label, egui::Color32::PLACEHOLDER)
}

pub fn labeled_color(
    ui: &egui::Ui,
    icon: char,
    label: &str,
    color: egui::Color32,
) -> egui::WidgetText {
    let word = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Button)
        .cloned()
        .unwrap_or_else(|| egui::FontId::new(14.0, egui::FontFamily::Proportional));
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &icon.to_string(),
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::new(
                word.size + ICON_OVER_TEXT,
                egui::FontFamily::Name(FAMILY.into()),
            ),
            color,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    if !label.is_empty() {
        job.append(
            label,
            f32::from(crate::theme::SPACE_XS),
            egui::TextFormat {
                font_id: word,
                color,
                valign: egui::Align::Center,
                ..Default::default()
            },
        );
    }
    job.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_is_truetype_and_every_role_has_its_own_glyph() {
        assert_eq!(&FONT[..4], &[0x00, 0x01, 0x00, 0x00]);
        let mut seen = std::collections::BTreeSet::new();
        for (name, glyph) in ROLES {
            assert!(
                seen.insert(*glyph),
                "{name} reuses a glyph already given to another role"
            );
            let id = glyph_id(FONT, u32::from(*glyph)).unwrap_or(0);
            assert!(id != 0, "{name} is missing from the icon font");
        }
    }

    fn glyph_id(font: &[u8], cp: u32) -> Option<u16> {
        let num = u16_at(font, 4)?;
        let mut cmap = None;
        for index in 0..num {
            let rec = 12 + index as usize * 16;
            let tag = &font.get(rec..rec + 4)?;
            let off = u32_at(font, rec + 8)? as usize;
            if tag == b"cmap" {
                cmap = Some(off);
            }
        }
        let cmap = cmap?;
        let subtables = u16_at(font, cmap + 2)? as usize;
        for index in 0..subtables {
            let rec = cmap + 4 + index * 8;
            let offset = cmap + u32_at(font, rec + 4)? as usize;
            if u16_at(font, offset)? != 4 {
                continue;
            }
            if let Some(id) = glyph_id_format4(font, offset, cp) {
                return Some(id);
            }
        }
        None
    }

    fn glyph_id_format4(font: &[u8], offset: usize, cp: u32) -> Option<u16> {
        if cp > 0xFFFF {
            return None;
        }
        let cp = cp as u16;
        let seg_count = u16_at(font, offset + 6)? as usize / 2;
        let end = offset + 14;
        let start = end + 2 * seg_count + 2;
        let delta = start + 2 * seg_count;
        let range = delta + 2 * seg_count;
        for seg in 0..seg_count {
            let end_code = u16_at(font, end + 2 * seg)?;
            let start_code = u16_at(font, start + 2 * seg)?;
            if start_code <= cp && cp <= end_code {
                let id_delta = i16_at(font, delta + 2 * seg)?;
                let id_range = u16_at(font, range + 2 * seg)? as usize;
                let glyph = if id_range == 0 {
                    cp.wrapping_add(id_delta as u16)
                } else {
                    let pos = range + 2 * seg + id_range + 2 * (cp - start_code) as usize;
                    let id = u16_at(font, pos)?;
                    if id == 0 {
                        return None;
                    }
                    id.wrapping_add(id_delta as u16)
                };
                return (glyph != 0).then_some(glyph);
            }
        }
        None
    }

    fn u16_at(font: &[u8], offset: usize) -> Option<u16> {
        let bytes = font.get(offset..offset + 2)?;
        Some(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn i16_at(font: &[u8], offset: usize) -> Option<i16> {
        let bytes = font.get(offset..offset + 2)?;
        Some(i16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn u32_at(font: &[u8], offset: usize) -> Option<u32> {
        let bytes = font.get(offset..offset + 4)?;
        Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
}
