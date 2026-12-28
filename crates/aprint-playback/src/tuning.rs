//! Pitch of a recorded pipe, compared with equal temperament at A 440 Hz.
//!
//! The measure looks for the strongest frequency near the note written on the
//! sample, and near the octaves above and below it: many recordings sound an
//! octave away from their label. It describes the recording. A sample that was
//! retuned by its author says nothing about the organ.

use std::f64::consts::TAU;

use crate::bank::decode_wav;

/// Reach for a pipe that sounds near its label.
pub const NEAR_CENTS: f64 = 80.0;

/// Reach for an instrument whose labels are written some semitones away.
pub const FAR_CENTS: f64 = 560.0;

/// Periods listened to. More periods separate closer pitches.
const PERIODS: f64 = 500.0;

/// Longest part of the sample listened to, in seconds.
const LONGEST_S: f64 = 1.2;

/// Share of the sound the peak must hold. Below it the sample is mostly noise.
const CLEAR: f64 = 0.02;

/// Pitch of one sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SamplePitch {
    /// Distance from equal temperament. Positive is sharp.
    pub cents: f64,
    /// Octaves between the label and what sounds: -1, 0, or 1.
    pub octave: i8,
}

/// Measures `wav`, whose label says `midi`, up to `reach` cents away.
///
/// `None` when no clear pitch is that near.
pub fn sample_pitch(wav: &[u8], midi: u8, reach: f64) -> Option<SamplePitch> {
    let (rate, pcm) = decode_wav(wav)?;
    let rate = f64::from(rate);
    // The attack and the release are not steady.
    let quarter = pcm.len() / 4;
    let steady = &pcm[quarter..pcm.len() - quarter];
    let nominal = 440.0 * 2f64.powf((f64::from(midi) - 69.0) / 12.0);

    let mut best: Option<(f64, SamplePitch)> = None;
    for octave in [0i8, 1, -1] {
        let centre = nominal * 2f64.powi(i32::from(octave));
        if centre * 2.5 > rate {
            continue;
        }
        let Some(window) = Window::new(steady, rate, centre) else {
            continue;
        };
        let (coarse, _) = window.peak(centre, -reach, reach, 4.0);
        let (cents, share) = window.peak(centre, coarse - 4.0, coarse + 4.0, 0.5);
        let at_edge = cents.abs() >= reach - 1.0;
        if !at_edge && share >= CLEAR && best.is_none_or(|(top, _)| share > top) {
            best = Some((share, SamplePitch { cents, octave }));
        }
    }
    best.map(|(_, pitch)| pitch)
}

/// The steady part of a sample, thinned out and faded at both ends.
struct Window {
    samples: Vec<f64>,
    rate: f64,
    energy: f64,
}

impl Window {
    fn new(steady: &[i16], rate: f64, centre: f64) -> Option<Self> {
        let step = ((rate / (centre * 10.0)).floor() as usize).max(1);
        let seconds = LONGEST_S.min(PERIODS / centre);
        let wanted = ((seconds * rate) as usize).min(steady.len());
        let from = (steady.len() - wanted) / 2;
        let thin: Vec<f64> = steady[from..from + wanted]
            .chunks_exact(step)
            .map(|chunk| chunk.iter().map(|value| f64::from(*value)).sum::<f64>() / step as f64)
            .collect();
        let rate = rate / step as f64;
        // Fewer than twenty periods cannot place a pitch within some cents.
        if (thin.len() as f64) * centre / rate < 20.0 {
            return None;
        }
        let mean = thin.iter().sum::<f64>() / thin.len() as f64;
        let size = thin.len() as f64;
        let samples: Vec<f64> = thin
            .iter()
            .enumerate()
            .map(|(index, value)| (value - mean) * 0.5 * (1.0 - (TAU * index as f64 / size).cos()))
            .collect();
        let energy = samples.iter().map(|value| value * value).sum::<f64>();
        (energy > 0.0).then_some(Self {
            samples,
            rate,
            energy,
        })
    }

    /// Strongest pitch between two distances from `centre`, and its share.
    fn peak(&self, centre: f64, from: f64, to: f64, step: f64) -> (f64, f64) {
        let mut best = (from, 0.0);
        let count = ((to - from) / step).round() as usize;
        for index in 0..=count {
            let cents = from + step * index as f64;
            let share = self.share(centre * 2f64.powf(cents / 1200.0));
            if share > best.1 {
                best = (cents, share);
            }
        }
        best
    }

    /// Part of the energy at `frequency`, by Goertzel's recurrence. A pure tone gives 2/3.
    fn share(&self, frequency: f64) -> f64 {
        let turn = 2.0 * (TAU * frequency / self.rate).cos();
        let (mut one, mut two) = (0.0, 0.0);
        for sample in &self.samples {
            let next = sample + turn * one - two;
            two = one;
            one = next;
        }
        let power = one * one + two * two - turn * one * two;
        2.0 * power / (self.energy * self.samples.len() as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn wav(frequency: f64, seconds: f64, harmonic: f64) -> Vec<u8> {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 44_100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut bytes = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(&mut bytes, spec).expect("writer");
        for index in 0..(seconds * 44_100.0) as usize {
            let at = TAU * frequency * index as f64 / 44_100.0;
            let value = 0.4 * at.sin() + harmonic * (3.0 * at).sin();
            writer
                .write_sample((value * f64::from(i16::MAX)) as i16)
                .expect("sample");
        }
        writer.finalize().expect("wav");
        bytes.into_inner()
    }

    fn sharp(midi: u8, cents: f64) -> f64 {
        440.0 * 2f64.powf((f64::from(midi) - 69.0) / 12.0 + cents / 1200.0)
    }

    #[test]
    fn the_distance_is_found_within_one_cent() {
        for (midi, cents) in [(41u8, -16.0), (55, 7.0), (69, 0.0), (89, 13.0), (96, -40.0)] {
            let pitch =
                sample_pitch(&wav(sharp(midi, cents), 2.0, 0.2), midi, NEAR_CENTS).expect("pitch");
            assert!((pitch.cents - cents).abs() <= 1.0, "{midi}: {pitch:?}");
            assert_eq!(pitch.octave, 0);
        }
    }

    #[test]
    fn a_pipe_that_sounds_an_octave_lower_is_measured() {
        let pitch =
            sample_pitch(&wav(sharp(60, 5.0) / 2.0, 2.0, 0.0), 60, NEAR_CENTS).expect("pitch");
        assert_eq!(pitch.octave, -1);
        assert!((pitch.cents - 5.0).abs() <= 1.0, "{pitch:?}");
    }

    #[test]
    fn a_transposing_label_needs_the_far_reach() {
        let high = wav(sharp(60, 260.0), 2.0, 0.2);
        assert_eq!(sample_pitch(&high, 60, NEAR_CENTS), None);
        let pitch = sample_pitch(&high, 60, FAR_CENTS).expect("pitch");
        assert!((pitch.cents - 260.0).abs() <= 1.0, "{pitch:?}");
    }

    #[test]
    fn a_sound_away_from_its_label_has_no_pitch() {
        assert_eq!(
            sample_pitch(&wav(sharp(66, 0.0), 2.0, 0.0), 69, NEAR_CENTS),
            None
        );
        assert_eq!(sample_pitch(&wav(440.0, 0.01, 0.0), 69, NEAR_CENTS), None);
        assert_eq!(sample_pitch(b"not a wav", 69, NEAR_CENTS), None);
    }
}
