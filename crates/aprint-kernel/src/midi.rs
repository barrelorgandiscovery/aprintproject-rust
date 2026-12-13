//! Note names as `MidiHelper` defines them.
//!
//! C is 0 and the octave is `code / 12`, so MIDI 60 is `C5`.

use thiserror::Error;

const NOTES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// MIDI note number (key) stored on a track. Middle C is 60 (`C5`).
///
/// [`midi_label`] and [`midi_code`] stay on `i32`: a note name can fall outside
/// `0..=255`, and a `.gamme` file stores the label an octave below the key.
pub type MidiCode = u8;

/// A note label that `midi_code` cannot read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MidiNameError {
    #[error("midi name is empty")]
    Empty,
    #[error("unknown note '{0}'")]
    UnknownNote(char),
    #[error("midi name is missing an octave")]
    MissingOctave,
    #[error("midi octave is not an integer")]
    BadOctave,
}

/// `MidiHelper.midiLibelle`. MIDI 60 is `"C5"`.
pub fn midi_label(code: i32) -> String {
    let note = code.rem_euclid(12) as usize;
    let octave = code.div_euclid(12);
    format!("{}{octave}", NOTES[note])
}

/// `MidiHelper.midiCode`. `C` is 0, `#` raises by one, then the octave is added.
pub fn midi_code(label: &str) -> Result<i32, MidiNameError> {
    let mut chars = label.chars();
    let Some(note_char) = chars.next() else {
        return Err(MidiNameError::Empty);
    };
    let mut value = match note_char.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return Err(MidiNameError::UnknownNote(note_char)),
    };
    let rest: String = chars.collect();
    if rest.is_empty() {
        return Err(MidiNameError::MissingOctave);
    }
    let octave_text = if let Some(stripped) = rest.strip_prefix('#') {
        value += 1;
        stripped
    } else {
        rest.as_str()
    };
    if octave_text.is_empty() {
        return Err(MidiNameError::MissingOctave);
    }
    let octave: i32 = octave_text.parse().map_err(|_| MidiNameError::BadOctave)?;
    Ok(value + octave * 12)
}
