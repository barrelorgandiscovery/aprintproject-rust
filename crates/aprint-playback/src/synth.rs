//! Open a SoundFont and point each MIDI channel at the program the bank stored.
//!
//! Channel 9 stays on bank 128. Every other channel plays the melodic program
//! of the same number, skipping channel 9 the way the Java converter does.

use fluidsynth_rs::{Settings, Synth};

use crate::error::PlayError;
use crate::registration::channel_for;

pub(crate) fn open_synth(bytes: &[u8], sample_rate: f32, gain: f32) -> Result<Synth, PlayError> {
    let mut synth = Synth::new(Settings {
        sample_rate,
        polyphony: 256,
        gain,
        channels: 128,
        ..Settings::default()
    });
    let id = synth
        .load_soundfont(bytes)
        .map_err(|err| PlayError::SoundFont(err.to_string()))?;
    if let Some(font) = synth.soundfont(id) {
        let assignments: Vec<(u16, u16)> = font
            .presets()
            .map(|preset| (preset.bank, preset.program))
            .collect();
        for (bank, program) in assignments {
            if program > 127 {
                continue;
            }
            let program = program as u8;
            if bank == 128 {
                let _ = synth.program_change(9, program);
            } else if bank == 0 {
                let _ = synth.program_change(channel_for(u16::from(program)), program);
            }
        }
    }
    Ok(synth)
}
