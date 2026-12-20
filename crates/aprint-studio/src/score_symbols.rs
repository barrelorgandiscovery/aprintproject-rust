//! GUIDO music symbols for the staff score.
//!
//! The glyphs come from `guido2.ttf`, the font GUIDOLib uses for score
//! symbols. The C++ engine is not linked. Glyph codes follow GUIDO
//! `MusicalSymbols.h`. The font stays under the Mozilla Public License 2.0.

use eframe::egui;

/// Font family of the GUIDO symbol face.
pub const FAMILY: &str = "guido-score";

const FONT: &[u8] = include_bytes!("../assets/score/guido2.ttf");

pub const CLEF_TREBLE: char = '\u{0026}';
pub const CLEF_BASS: char = '\u{003F}';
pub const CLEF_PERC: char = '\u{0072}';
pub const SHARP: char = '\u{0023}';
pub const NATURAL: char = '\u{006E}';
pub const HEAD_FULL: char = '\u{0058}';
pub const HEAD_HALF: char = '\u{0045}';
pub const HEAD_WHOLE: char = '\u{0077}';
pub const HEAD_PERC: char = '\u{00BF}';
pub const STACCATO: char = '\u{002E}';
pub const FLAG_8_UP: char = '\u{006A}';
pub const FLAG_8_DOWN: char = '\u{004A}';
pub const FLAG_16_UP: char = '\u{006B}';
pub const FLAG_16_DOWN: char = '\u{004B}';
pub const FLAG_32_UP: char = '\u{00DD}';
pub const FLAG_32_DOWN: char = '\u{00DE}';
pub const REST_WHOLE: char = '\u{00E7}';
pub const REST_HALF: char = '\u{0044}';
pub const REST_QUARTER: char = '\u{00A5}';
pub const REST_8: char = '\u{0061}';
pub const REST_16: char = '\u{0040}';
pub const REST_32: char = '\u{00AE}';

/// Loads the GUIDO symbol face. Called from [`crate::theme::install`].
pub fn install(ctx: &egui::Context) {
    ctx.add_font(egui::epaint::text::FontInsert::new(
        "Guido2",
        egui::FontData::from_static(FONT),
        vec![egui::epaint::text::InsertFontFamily {
            family: egui::FontFamily::Name(FAMILY.into()),
            priority: egui::epaint::text::FontPriority::Highest,
        }],
    ));
}

/// Font id for a symbol of `size` points.
pub fn font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(FAMILY.into()))
}

/// Paint `glyph` so its font origin sits on `origin`.
///
/// GUIDO glyphs are registered on that origin: a note head is centred on the
/// baseline at its left edge, a flag hangs from the stem end. Centring the
/// text galley misses those points, and the stem then misses the head.
pub fn paint_origin(
    painter: &egui::Painter,
    origin: egui::Pos2,
    glyph: char,
    size: f32,
    color: egui::Color32,
) {
    let galley = painter.layout_no_wrap(glyph.to_string(), font(size), color);
    let ascent = galley
        .rows
        .first()
        .and_then(|row| row.glyphs.first())
        .map(|glyph| glyph.font_ascent)
        .unwrap_or(size);
    painter.galley(egui::pos2(origin.x, origin.y - ascent), galley, color);
}

/// Width of a filled note head at `size`.
pub fn head_width(size: f32) -> f32 {
    size * (308.0 / 1024.0)
}

/// Note head for a quantized duration, in thirty-second notes.
pub fn note_head(thirty_seconds: u16, percussion: bool) -> char {
    if percussion {
        HEAD_PERC
    } else if thirty_seconds >= 32 {
        HEAD_WHOLE
    } else if thirty_seconds >= 16 {
        HEAD_HALF
    } else {
        HEAD_FULL
    }
}

/// Note head for a written tick length. 48 ticks are one crotchet.
pub fn note_head_ticks(ticks: u16, percussion: bool) -> char {
    note_head(ticks_to_head_thirty_seconds(ticks), percussion)
}

fn ticks_to_head_thirty_seconds(ticks: u16) -> u16 {
    if ticks >= 192 {
        32
    } else if ticks >= 96 {
        16
    } else {
        8
    }
}

/// Rest glyph for a quantized duration, in thirty-second notes.
pub fn rest(thirty_seconds: u16) -> char {
    match thirty_seconds {
        0..=1 => REST_32,
        2..=3 => REST_16,
        4..=7 => REST_8,
        8..=15 => REST_QUARTER,
        16..=31 => REST_HALF,
        _ => REST_WHOLE,
    }
}

/// Flag glyph for a stemmed note, or none when the note has no flag.
pub fn flag(thirty_seconds: u16, stem_up: bool) -> Option<char> {
    match (thirty_seconds, stem_up) {
        (0..=1, true) => Some(FLAG_32_UP),
        (0..=1, false) => Some(FLAG_32_DOWN),
        (2..=3, true) => Some(FLAG_16_UP),
        (2..=3, false) => Some(FLAG_16_DOWN),
        (4..=7, true) => Some(FLAG_8_UP),
        (4..=7, false) => Some(FLAG_8_DOWN),
        _ => None,
    }
}

/// Number of beams or flags for a written tick length.
pub fn beam_count(ticks: u16) -> u8 {
    if ticks <= 6 {
        3
    } else if ticks <= 12 {
        2
    } else if ticks <= 24 {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_chooses_the_guido_head_and_rest() {
        assert_eq!(note_head(8, false), HEAD_FULL);
        assert_eq!(note_head(16, false), HEAD_HALF);
        assert_eq!(note_head(32, false), HEAD_WHOLE);
        assert_eq!(note_head_ticks(48, false), HEAD_FULL);
        assert_eq!(note_head_ticks(96, false), HEAD_HALF);
        assert_eq!(note_head_ticks(192, false), HEAD_WHOLE);
        assert_eq!(note_head(8, true), HEAD_PERC);
        assert_eq!(rest(8), REST_QUARTER);
        assert_eq!(flag(4, true), Some(FLAG_8_UP));
        assert_eq!(flag(8, true), None);
    }

    #[test]
    fn font_is_truetype() {
        assert_eq!(&FONT[..4], &[0, 1, 0, 0]);
    }
}
