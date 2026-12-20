//! Default General MIDI drums, used when a percussion code has no sample.
//!
//! The bank is the Standard kit extracted from Fluid R3. That SoundFont is
//! MIT licensed; the notice is in `assets/LICENSE-FluidR3.txt`.

use fluidsynth_rs::Synth;

use crate::error::PlayError;
use crate::synth::open_synth;

/// Standard General MIDI drum kit, bank 128 program 0.
pub(crate) const GM_DRUMS: &[u8] = include_bytes!("../assets/gm-drums.sf2");

const DRUM_GAIN: f32 = 0.4;
#[cfg(any(test, target_arch = "wasm32"))]
const STROKE_SECONDS: f32 = 2.0;

/// MIDI key sent to the General MIDI drum kit.
///
/// Codes below 35 play 35. Codes above 81 play 81.
pub(crate) fn gm_drum_key(midi: u8) -> u8 {
    midi.clamp(35, 81)
}

pub(crate) fn open_drum_synth(sample_rate: f32) -> Result<Synth, PlayError> {
    open_synth(GM_DRUMS, sample_rate, DRUM_GAIN)
}

/// One stroke of the default kit, stereo interleaved, until the stroke dies
/// or two seconds have passed.
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn render_drum_stroke(midi: u8, sample_rate: u32) -> Result<Vec<f32>, PlayError> {
    let rate = if sample_rate == 0 {
        44_100
    } else {
        sample_rate
    };
    let mut synth = open_drum_synth(rate as f32)?;
    let key = gm_drum_key(midi);
    let _ = synth.note_on(9, key, 100);
    let frames = ((STROKE_SECONDS * rate as f32) as usize).max(1);
    let mut out = vec![0.0_f32; frames * 2];
    synth.render(&mut out);
    let mut last = 0;
    for (index, sample) in out.iter().enumerate() {
        if sample.abs() > 1.0e-4 {
            last = index;
        }
    }
    let keep = ((last / 2) + 1).saturating_mul(2).min(out.len());
    out.truncate(keep.max(2));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_kit_loads_and_plays_a_bass_drum() {
        let stroke = render_drum_stroke(36, 44_100).expect("stroke");
        let peak = stroke
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        assert!(peak > 0.01, "bass drum peak {peak}");
        assert!(
            stroke.len() > 2_000,
            "bass drum should ring, frames {}",
            stroke.len() / 2
        );
    }

    #[test]
    fn a_kick_and_a_triangle_are_different_strokes() {
        let kick = render_drum_stroke(36, 44_100).expect("kick");
        let triangle = render_drum_stroke(81, 44_100).expect("triangle");
        assert_ne!(kick, triangle);
    }
}
