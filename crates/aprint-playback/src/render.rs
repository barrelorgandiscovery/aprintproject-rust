use crate::error::PlayError;
use crate::registration::Registration;
use crate::synth::open_synth;
use aprint_kernel::{Book, TimeUs, TrackDef};

pub(crate) const SAMPLE_RATE: u32 = 44_100;
/// One render block. WAV length is the hole end rounded up to this many frames.
pub(crate) const RENDER_BLOCK: usize = 64;

const VELOCITY: i32 = 100;
const PERCUSSION_CHANNEL: i32 = 9;
const ATTACK_SECONDS: f64 = 0.005;
const DECAY_SECONDS: f64 = 0.04;
const NOISE_SECONDS: f64 = 0.05;

enum Voice {
    Tone {
        midi: u8,
        start_us: i64,
        end_us: i64,
    },
    Noise {
        midi: u8,
        start_us: i64,
        end_us: i64,
    },
}

#[derive(Clone, Copy)]
enum MidiEvent {
    On {
        frame: usize,
        channel: i32,
        key: i32,
    },
    Off {
        frame: usize,
        channel: i32,
        key: i32,
    },
}

impl MidiEvent {
    fn frame(&self) -> usize {
        match self {
            MidiEvent::On { frame, .. } | MidiEvent::Off { frame, .. } => *frame,
        }
    }

    fn is_on(&self) -> bool {
        matches!(self, MidiEvent::On { .. })
    }
}

/// Stereo interleaved `f32` at [`SAMPLE_RATE`], starting at `from`.
pub(crate) fn render_interleaved(
    book: &Book,
    soundfont: Option<&[u8]>,
    from: TimeUs,
) -> Result<Vec<f32>, PlayError> {
    render_reported(book, soundfont, from, &mut |_| true)
}

/// `false` from `progress` stops the render.
pub(crate) fn proceed(
    progress: &mut dyn FnMut(f32) -> bool,
    fraction: f32,
) -> Result<(), PlayError> {
    if progress(fraction) {
        Ok(())
    } else {
        Err(PlayError::Cancelled)
    }
}

/// Same buffer as [`render_interleaved`]. `progress` moves from 0 to 1.
pub(crate) fn render_reported(
    book: &Book,
    soundfont: Option<&[u8]>,
    from: TimeUs,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Vec<f32>, PlayError> {
    let end_us = book.length_us().0;
    let origin_us = from.0.max(0);
    if origin_us >= end_us {
        proceed(progress, 1.0)?;
        return Ok(Vec::new());
    }
    let frames = frames_covering(end_us - origin_us);
    match soundfont {
        Some(bytes) => render_soundfont(book, bytes, origin_us, frames, progress),
        None => render_fallback(book, origin_us, frames, progress),
    }
}

fn fraction(done: u64, total: u64) -> f32 {
    if total == 0 {
        1.0
    } else {
        (done as f64 / total as f64).clamp(0.0, 1.0) as f32
    }
}

fn frames_covering(span_us: i64) -> usize {
    if span_us <= 0 {
        return 0;
    }
    let exact = span_us as u128 * u128::from(SAMPLE_RATE);
    let mut frames = (exact / 1_000_000) as usize;
    if !exact.is_multiple_of(1_000_000) {
        frames += 1;
    }
    frames.div_ceil(RENDER_BLOCK) * RENDER_BLOCK
}

fn us_to_frame(time_us: i64, origin_us: i64) -> i64 {
    (time_us - origin_us) * i64::from(SAMPLE_RATE) / 1_000_000
}

fn voices(book: &Book) -> Vec<Voice> {
    let tracks = book.scale().tracks();
    let mut voices = Vec::new();
    for (_id, hole) in book.holes() {
        let Some(def) = tracks.get(hole.track.0 as usize) else {
            continue;
        };
        let start_us = hole.start.0;
        let end_us = hole.start.0.saturating_add(hole.length.0);
        if end_us <= start_us {
            continue;
        }
        match def {
            TrackDef::Note { midi, .. } => voices.push(Voice::Tone {
                midi: *midi,
                start_us,
                end_us,
            }),
            TrackDef::Percussion { midi, .. } => voices.push(Voice::Noise {
                midi: *midi,
                start_us,
                end_us,
            }),
            TrackDef::Silent | TrackDef::RegisterStart { .. } | TrackDef::RegisterReset { .. } => {}
        }
    }
    voices
}

fn render_fallback(
    book: &Book,
    origin_us: i64,
    frames: usize,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Vec<f32>, PlayError> {
    let mut out = vec![0.0_f32; frames * 2];
    let voice_list = voices(book);
    let count = voice_list.len();
    if count == 0 {
        proceed(progress, 1.0)?;
        return Ok(out);
    }
    for (index, voice) in voice_list.into_iter().enumerate() {
        let start = index as f32 / count as f32;
        let end = (index + 1) as f32 / count as f32;
        let mut step = |local: f32| progress(start + (end - start) * local.clamp(0.0, 1.0));
        match voice {
            Voice::Tone {
                midi,
                start_us,
                end_us,
            } => mix_tone(&mut out, origin_us, midi, start_us, end_us, &mut step)?,
            Voice::Noise {
                midi,
                start_us,
                end_us,
            } => mix_noise(&mut out, origin_us, midi, start_us, end_us, &mut step)?,
        }
    }
    for sample in &mut out {
        *sample = sample.clamp(-1.0, 1.0);
    }
    proceed(progress, 1.0)?;
    Ok(out)
}

fn mix_tone(
    out: &mut [f32],
    origin_us: i64,
    midi: u8,
    start_us: i64,
    end_us: i64,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<(), PlayError> {
    let frames = out.len() / 2;
    let start = us_to_frame(start_us, origin_us);
    let end = us_to_frame(end_us, origin_us).max(start + 1);
    let attack = (ATTACK_SECONDS * f64::from(SAMPLE_RATE)).max(1.0);
    let decay = (DECAY_SECONDS * f64::from(SAMPLE_RATE)).max(1.0);
    let from = start.max(0);
    let to = (end + decay as i64).min(frames as i64);
    if to <= from {
        proceed(progress, 1.0)?;
        return Ok(());
    }
    let freq = 440.0 * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0);
    let amp = 0.8 * (f64::from(VELOCITY) / 127.0);
    let span = (to - from) as u64;
    let mut next_report = from;
    for frame in from..to {
        if frame >= next_report {
            proceed(progress, fraction((frame - from + 1) as u64, span))?;
            next_report = frame.saturating_add(4_096);
        }
        let age = frame - start;
        let env = if frame < end {
            (age as f64 / attack).min(1.0)
        } else {
            let past = (frame - end) as f64;
            (-past / decay).exp()
        };
        if env < 1.0e-4 {
            continue;
        }
        let phase = age as f64 * std::f64::consts::TAU * freq / f64::from(SAMPLE_RATE);
        let sample = (phase.sin() * amp * env) as f32;
        let index = frame as usize * 2;
        out[index] += sample;
        out[index + 1] += sample;
    }
    proceed(progress, 1.0)?;
    Ok(())
}

fn mix_noise(
    out: &mut [f32],
    origin_us: i64,
    midi: u8,
    start_us: i64,
    end_us: i64,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<(), PlayError> {
    let frames = out.len() / 2;
    let start = us_to_frame(start_us, origin_us).max(0) as usize;
    if start >= frames {
        proceed(progress, 1.0)?;
        return Ok(());
    }
    let hole_frames = us_to_frame(end_us, origin_us).max(0) as usize;
    let burst = (NOISE_SECONDS * f64::from(SAMPLE_RATE)) as usize;
    let end = start
        .saturating_add(burst.max(1))
        .min(hole_frames.max(start + 1))
        .min(frames);
    if end <= start {
        proceed(progress, 1.0)?;
        return Ok(());
    }
    let mut state = u32::from(midi)
        .wrapping_mul(1_000_003)
        .wrapping_add(start as u32)
        .wrapping_add(1);
    let span = (end - start) as f32;
    let steps = (end - start) as u64;
    for (offset, frame) in (start..end).enumerate() {
        state = noise_step(state);
        let env = 1.0 - offset as f32 / span;
        let sample = noise_value(state) * env * 0.7;
        let index = frame * 2;
        out[index] += sample;
        out[index + 1] += sample;
        if offset % 4_096 == 0 {
            proceed(progress, fraction(offset as u64 + 1, steps))?;
        }
    }
    proceed(progress, 1.0)?;
    Ok(())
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

fn render_soundfont(
    book: &Book,
    bytes: &[u8],
    origin_us: i64,
    frames: usize,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Vec<f32>, PlayError> {
    let mut synth = open_synth(bytes, SAMPLE_RATE as f32, 0.4)?;

    let mut events = midi_events(book, origin_us, frames);
    // Note-off before note-on at the same frame so a repeated key retriggers.
    events.sort_by(|left, right| {
        left.frame()
            .cmp(&right.frame())
            .then_with(|| left.is_on().cmp(&right.is_on()))
    });

    let mut out = vec![0.0_f32; frames * 2];
    let mut uncovered = Vec::new();
    let mut event_index = 0;
    let mut frame = 0;
    let total = frames.max(1) as u64;
    while frame < frames {
        let block_end = frame + RENDER_BLOCK;
        while event_index < events.len() && events[event_index].frame() < block_end {
            match events[event_index] {
                MidiEvent::On {
                    channel,
                    key,
                    frame: on_frame,
                } => {
                    let started = synth
                        .note_on(channel as u8, key as u8, VELOCITY as u8)
                        .unwrap_or(0);
                    // A percussion code with no sample in the bank starts no
                    // voice. That code uses the same noise burst as a book
                    // played with no soundfont.
                    if channel == PERCUSSION_CHANNEL && started == 0 {
                        let off_frame = events[event_index + 1..]
                            .iter()
                            .find_map(|event| match *event {
                                MidiEvent::Off {
                                    frame,
                                    channel: off_channel,
                                    key: off_key,
                                } if off_channel == channel && off_key == key => Some(frame),
                                _ => None,
                            })
                            .unwrap_or(on_frame);
                        uncovered.push((key as u8, on_frame, off_frame));
                    }
                }
                MidiEvent::Off { channel, key, .. } => {
                    let _ = synth.note_off(channel as u8, key as u8);
                }
            }
            event_index += 1;
        }
        let count = RENDER_BLOCK.min(frames - frame);
        synth.render(&mut out[frame * 2..(frame + count) * 2]);
        frame += RENDER_BLOCK;
        proceed(progress, fraction(frame.min(frames) as u64, total) * 0.99)?;
    }
    if !uncovered.is_empty() {
        for (midi, start_frame, end_frame) in uncovered {
            mix_noise(
                &mut out,
                origin_us,
                midi,
                frame_to_us(start_frame, origin_us),
                frame_to_us(end_frame, origin_us),
                &mut |_| progress(0.99),
            )?;
        }
        for sample in &mut out {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }
    proceed(progress, 1.0)?;
    Ok(out)
}

fn frame_to_us(frame: usize, origin_us: i64) -> i64 {
    origin_us + frame as i64 * 1_000_000 / i64::from(SAMPLE_RATE)
}

fn midi_events(book: &Book, origin_us: i64, frames: usize) -> Vec<MidiEvent> {
    let tracks = book.scale().tracks();
    let registration = Registration::parse(book);
    let mut events = Vec::new();
    for (_id, hole) in book.holes() {
        let Some(def) = tracks.get(hole.track.0 as usize) else {
            continue;
        };
        let sounding = match def {
            TrackDef::Note {
                midi,
                pipe_stop_group,
            } => registration
                .channels_at(hole.start.0, pipe_stop_group.as_deref())
                .into_iter()
                .map(|channel| (i32::from(channel), i32::from(*midi)))
                .collect(),
            TrackDef::Percussion { midi, .. } => {
                vec![(PERCUSSION_CHANNEL, i32::from(*midi))]
            }
            TrackDef::Silent | TrackDef::RegisterStart { .. } | TrackDef::RegisterReset { .. } => {
                continue
            }
        };
        let start = us_to_frame(hole.start.0, origin_us);
        let mut end = us_to_frame(hole.start.0.saturating_add(hole.length.0), origin_us);
        if end <= start && hole.length.0 > 0 {
            end = start + 1;
        }
        if end <= 0 || start >= frames as i64 {
            continue;
        }
        let start = start.max(0) as usize;
        let end = (end.max(0) as usize).min(frames);
        if end <= start {
            continue;
        }
        for (channel, key) in sounding {
            events.push(MidiEvent::On {
                frame: start,
                channel,
                key,
            });
            events.push(MidiEvent::Off {
                frame: end,
                channel,
                key,
            });
        }
    }
    events
}
