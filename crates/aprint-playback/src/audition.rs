//! Notes sounding at one instant, and a mixer that holds them.
//!
//! The audio callback receives a [`Chord`]. It does not read the book.
//! The browser player uses oscillators instead of this mixer, so the mixer
//! is compiled there only to keep one implementation.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use aprint_kernel::{Book, TimeUs, TrackDef, TrackIndex};
use fluidsynth_rs::Synth;

use crate::error::PlayError;
use crate::registration::Registration;
use crate::synth::open_synth;

const VELOCITY: u8 = 100;
const PERCUSSION_CHANNEL: u8 = 9;
const MELODIC_CHANNELS: usize = 128;

/// One pitch held while the playhead stays on a hole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AuditionNote {
    pub percussion: bool,
    pub channel: u8,
    pub midi: u8,
}

/// Notes open at `at`. Overlapping holes on one track are one note.
///
/// A hole contains `at` when it meets a zero-length window there, including
/// the endpoint. Silent and register tracks are omitted. A note sounds on
/// `DEFAULT`, on its group's default preset, and on each stop latched for
/// that group. The same pitch on the same channel is one voice.
pub fn notes_at(book: &Book, at: TimeUs) -> Vec<AuditionNote> {
    let tracks = book.scale().tracks();
    let registration = Registration::parse(book);
    let mut notes = Vec::new();
    for (index, def) in tracks.iter().enumerate() {
        let Ok(index) = u16::try_from(index) else {
            continue;
        };
        if !track_sounds_at(book, TrackIndex(index), at) {
            continue;
        }
        match def {
            TrackDef::Note {
                midi,
                pipe_stop_group,
            } => {
                for channel in registration.channels_at(at.0, pipe_stop_group.as_deref()) {
                    notes.push(AuditionNote {
                        percussion: false,
                        channel,
                        midi: *midi,
                    });
                }
            }
            TrackDef::Percussion { midi, .. } => notes.push(AuditionNote {
                percussion: true,
                channel: PERCUSSION_CHANNEL,
                midi: *midi,
            }),
            TrackDef::Silent | TrackDef::RegisterStart { .. } | TrackDef::RegisterReset { .. } => {}
        }
    }
    notes.sort_unstable();
    notes.dedup();
    notes
}

fn track_sounds_at(book: &Book, track: TrackIndex, at: TimeUs) -> bool {
    book.holes_intersecting(track, at, TimeUs(0))
        .iter()
        .any(|id| book.hole(*id).is_some_and(|hole| hole.length.0 > 0))
}

/// Bitset of the notes the callback should be holding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Chord {
    notes: [[u64; 2]; MELODIC_CHANNELS],
    drums: [u64; 2],
}

impl Default for Chord {
    fn default() -> Self {
        Self {
            notes: [[0; 2]; MELODIC_CHANNELS],
            drums: [0; 2],
        }
    }
}

impl Chord {
    pub(crate) fn from_notes(notes: &[AuditionNote]) -> Self {
        let mut chord = Self::default();
        for note in notes {
            if note.percussion {
                chord.set_drum(note.midi);
            } else {
                chord.set_note(note.channel, note.midi);
            }
        }
        chord
    }

    fn set_note(&mut self, channel: u8, midi: u8) {
        let channel = usize::from(channel);
        if channel >= MELODIC_CHANNELS || channel == usize::from(PERCUSSION_CHANNEL) {
            return;
        }
        let index = usize::from(midi);
        self.notes[channel][index / 64] |= 1_u64 << (index % 64);
    }

    fn set_drum(&mut self, midi: u8) {
        let index = usize::from(midi);
        self.drums[index / 64] |= 1_u64 << (index % 64);
    }

    fn contains(words: [u64; 2], midi: usize) -> bool {
        (words[midi / 64] & (1_u64 << (midi % 64))) != 0
    }

    fn melodic(&self, midi: usize) -> bool {
        self.notes.iter().any(|words| Self::contains(*words, midi))
    }
}

pub(crate) fn midi_hz(midi: u8) -> f32 {
    (440.0 * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0)) as f32
}

pub(crate) struct AuditionEngine {
    kind: EngineKind,
}

enum EngineKind {
    Fallback(Box<Fallback>),
    Font(Box<FontEngine>),
}

struct FontEngine {
    synth: Synth,
    held: Chord,
    /// Frames left in the default noise burst, one slot per MIDI code.
    /// Used when the drum preset has no sample for that code.
    noise_left: [u32; 128],
    noise_state: [u32; 128],
    burst: u32,
}

struct Fallback {
    rate: f64,
    attack: f64,
    decay: f64,
    burst: u32,
    phase: [f64; 128],
    env: [f64; 128],
    noise_left: [u32; 128],
    noise_state: [u32; 128],
    drum_down: [bool; 128],
}

impl AuditionEngine {
    pub(crate) fn new(soundfont: Option<&[u8]>, sample_rate: u32) -> Result<Self, PlayError> {
        let rate = if sample_rate == 0 {
            44_100
        } else {
            sample_rate
        };
        let kind = if let Some(bytes) = soundfont {
            EngineKind::Font(Box::new(FontEngine {
                synth: open_synth(bytes, rate as f32, 0.4)?,
                held: Chord::default(),
                noise_left: [0; 128],
                noise_state: [0; 128],
                burst: (0.05 * f64::from(rate)) as u32,
            }))
        } else {
            EngineKind::Fallback(Box::new(Fallback::new(rate)))
        };
        Ok(Self { kind })
    }

    pub(crate) fn render(&mut self, chord: Chord, stereo: &mut [f32]) {
        match &mut self.kind {
            EngineKind::Fallback(fallback) => fallback.render(chord, stereo),
            EngineKind::Font(font) => {
                sync_font(
                    &mut font.synth,
                    &mut font.held,
                    chord,
                    &mut font.noise_left,
                    &mut font.noise_state,
                    font.burst,
                );
                font.synth.render(stereo);
                add_drum_noise(
                    stereo,
                    &mut font.noise_left,
                    &mut font.noise_state,
                    font.burst,
                );
            }
        }
    }
}

impl Fallback {
    fn new(rate: u32) -> Self {
        let rate = f64::from(rate.max(1));
        let attack_frames = (0.005 * rate).max(1.0);
        let decay_frames = (0.04 * rate).max(1.0);
        Self {
            rate,
            attack: 1.0 / attack_frames,
            decay: (-1.0 / decay_frames).exp(),
            burst: (0.05 * rate) as u32,
            phase: [0.0; 128],
            env: [0.0; 128],
            noise_left: [0; 128],
            noise_state: [0; 128],
            drum_down: [false; 128],
        }
    }

    fn render(&mut self, chord: Chord, stereo: &mut [f32]) {
        let frames = stereo.len() / 2;
        for frame in 0..frames {
            let mut sample = 0.0_f64;
            for midi in 0..128 {
                let want = chord.melodic(midi);
                let env = &mut self.env[midi];
                if want {
                    *env = (*env + self.attack).min(1.0);
                } else if *env > 0.0 {
                    *env *= self.decay;
                    if *env < 1.0e-4 {
                        *env = 0.0;
                    }
                }
                if *env <= 0.0 {
                    continue;
                }
                let freq = f64::from(midi_hz(midi as u8));
                let phase = &mut self.phase[midi];
                *phase = (*phase + freq / self.rate).fract();
                let amp = 0.8 * (f64::from(VELOCITY) / 127.0);
                sample += (*phase * std::f64::consts::TAU).sin() * amp * *env;
            }
            for midi in 0..128 {
                let want = Chord::contains(chord.drums, midi);
                if want && !self.drum_down[midi] {
                    self.noise_left[midi] = self.burst.max(1);
                    self.noise_state[midi] = (midi as u32).wrapping_mul(1_000_003).wrapping_add(1);
                }
                self.drum_down[midi] = want;
                if self.noise_left[midi] == 0 {
                    continue;
                }
                self.noise_left[midi] -= 1;
                self.noise_state[midi] = noise_step(self.noise_state[midi]);
                let env = self.noise_left[midi] as f64 / f64::from(self.burst.max(1));
                sample += f64::from(noise_value(self.noise_state[midi])) * env * 0.7;
            }
            let sample = sample.clamp(-1.0, 1.0) as f32;
            stereo[frame * 2] = sample;
            stereo[frame * 2 + 1] = sample;
        }
    }
}

fn sync_font(
    synth: &mut Synth,
    held: &mut Chord,
    want: Chord,
    noise_left: &mut [u32; 128],
    noise_state: &mut [u32; 128],
    burst: u32,
) {
    for channel in 0..MELODIC_CHANNELS {
        if channel == usize::from(PERCUSSION_CHANNEL) {
            continue;
        }
        sync_channel(
            synth,
            &mut held.notes[channel],
            want.notes[channel],
            channel as u8,
        );
    }
    for midi in 0..128 {
        let have = Chord::contains(held.drums, midi);
        let need = Chord::contains(want.drums, midi);
        if have == need {
            continue;
        }
        if need {
            let started = synth
                .note_on(PERCUSSION_CHANNEL, midi as u8, VELOCITY)
                .unwrap_or(0);
            if started == 0 {
                noise_left[midi] = burst.max(1);
                noise_state[midi] = (midi as u32).wrapping_mul(1_000_003).wrapping_add(1);
            }
        } else {
            let _ = synth.note_off(PERCUSSION_CHANNEL, midi as u8);
        }
    }
    *held = want;
}

/// Adds the default drum noise for codes the soundfont did not voice.
fn add_drum_noise(
    stereo: &mut [f32],
    noise_left: &mut [u32; 128],
    noise_state: &mut [u32; 128],
    burst: u32,
) {
    if noise_left.iter().all(|left| *left == 0) {
        return;
    }
    let frames = stereo.len() / 2;
    let span = f64::from(burst.max(1));
    for frame in 0..frames {
        let mut extra = 0.0_f64;
        for midi in 0..128 {
            if noise_left[midi] == 0 {
                continue;
            }
            noise_left[midi] -= 1;
            noise_state[midi] = noise_step(noise_state[midi]);
            let env = noise_left[midi] as f64 / span;
            extra += f64::from(noise_value(noise_state[midi])) * env * 0.7;
        }
        if extra == 0.0 {
            continue;
        }
        let left = frame * 2;
        stereo[left] = (f64::from(stereo[left]) + extra).clamp(-1.0, 1.0) as f32;
        stereo[left + 1] = (f64::from(stereo[left + 1]) + extra).clamp(-1.0, 1.0) as f32;
    }
}

fn sync_channel(synth: &mut Synth, held: &mut [u64; 2], want: [u64; 2], channel: u8) {
    for midi in 0..128 {
        let have = Chord::contains(*held, midi);
        let need = Chord::contains(want, midi);
        if have == need {
            continue;
        }
        if need {
            let _ = synth.note_on(channel, midi as u8, VELOCITY);
        } else {
            let _ = synth.note_off(channel, midi as u8);
        }
    }
    *held = want;
}

fn noise_step(mut state: u32) -> u32 {
    state ^= state << 13;
    state ^= state >> 17;
    state ^= state << 5;
    if state == 0 {
        0xA5A5_A5A5
    } else {
        state
    }
}

fn noise_value(state: u32) -> f32 {
    (state as f32 / u32::MAX as f32) * 2.0 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::{Hole, Mm, ScaleBuilder, TrackDef};

    fn book(tracks: Vec<TrackDef>) -> Book {
        Book::new(
            ScaleBuilder::new("audition")
                .width(Mm(40.0))
                .first_track_axis(Mm(5.0))
                .track_width(Mm(2.0))
                .intertrack(Mm(3.0))
                .speed_mm_s(10.0)
                .tracks(tracks)
                .build()
                .expect("scale"),
            "audition",
        )
    }

    #[test]
    fn notes_follow_the_holes_open_at_that_instant() {
        let mut book = book(vec![
            TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            },
            TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            },
            TrackDef::Percussion {
                midi: 36,
                delay: None,
                length: None,
            },
            TrackDef::Silent,
            TrackDef::RegisterStart {
                group: "jeu".into(),
                stop: "bourdon".into(),
                length: None,
                delay: None,
            },
        ]);
        book.add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(1_000)))
            .expect("hole");
        book.add_hole(Hole::new(TrackIndex(1), TimeUs(0), TimeUs(1_000)))
            .expect("hole");
        book.add_hole(Hole::new(TrackIndex(2), TimeUs(500), TimeUs(100)))
            .expect("hole");
        book.add_hole(Hole::new(TrackIndex(3), TimeUs(0), TimeUs(1_000)))
            .expect("hole");
        book.add_hole(Hole::new(TrackIndex(4), TimeUs(0), TimeUs(1_000)))
            .expect("hole");

        let at_start = notes_at(&book, TimeUs(0));
        assert_eq!(
            at_start,
            vec![AuditionNote {
                percussion: false,
                channel: 0,
                midi: 60,
            }]
        );
        let mid = notes_at(&book, TimeUs(500));
        assert_eq!(
            mid,
            vec![
                AuditionNote {
                    percussion: false,
                    channel: 0,
                    midi: 60,
                },
                AuditionNote {
                    percussion: true,
                    channel: PERCUSSION_CHANNEL,
                    midi: 36,
                },
            ]
        );
        assert_eq!(notes_at(&book, TimeUs(1_000)).len(), 1);
        assert!(notes_at(&book, TimeUs(1_001)).is_empty());
    }

    #[test]
    fn fallback_holds_a_note_and_stays_silent_without_one() {
        let mut engine = AuditionEngine::new(None, 44_100).expect("engine");
        let mut silent = vec![0.0; 64 * 2];
        engine.render(Chord::default(), &mut silent);
        assert!(silent.iter().all(|sample| *sample == 0.0));

        let mut chord = Chord::default();
        chord.set_note(0, 69);
        let mut sounding = vec![0.0; 4_096 * 2];
        engine.render(chord, &mut sounding);
        assert!(sounding.iter().any(|sample| sample.abs() > 0.01));
    }
}
