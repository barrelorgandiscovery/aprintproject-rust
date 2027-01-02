use crate::drums::{gm_drum_key, open_drum_synth};
use crate::error::PlayError;
use crate::registration::{delay_us, Registration};
use crate::synth::open_synth;
use aprint_kernel::{Book, Hole, Scale, TimeUs, TrackDef};
use fluidsynth_rs::Synth;

pub(crate) const SAMPLE_RATE: u32 = 44_100;
/// One render block. WAV length is [`performance_end`] rounded up to this many frames.
pub(crate) const RENDER_BLOCK: usize = 64;

const VELOCITY: i32 = 100;
const PERCUSSION_CHANNEL: i32 = 9;
const ATTACK_SECONDS: f64 = 0.005;
const DECAY_SECONDS: f64 = 0.04;

#[derive(Clone, Copy)]
enum Voice {
    Tone {
        midi: u8,
        start_us: i64,
        end_us: i64,
    },
    Drum {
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
    let end_us = performance_end(book).0;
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

/// Start and end of what a hole makes heard, in microseconds.
///
/// A percussion strikes after its hole starts, by the delay its track defines.
/// The delay moves both edges, so the stroke keeps the length of the hole.
fn sounding_span(scale: &Scale, def: &TrackDef, hole: &Hole) -> (i64, i64) {
    let shift = match def {
        TrackDef::Percussion { delay, .. } => delay_us(scale, *delay),
        _ => 0,
    };
    let start = hole.start.0.saturating_add(shift);
    (start, start.saturating_add(hole.length.0))
}

/// When the performance of `book` ends.
///
/// This is the end of the last hole, or the end of a delayed percussion that
/// is still sounding after it.
pub fn performance_end(book: &Book) -> TimeUs {
    let scale = book.scale();
    let mut end = book.length_us().0;
    for (_id, hole) in book.holes() {
        if let Some(def @ TrackDef::Percussion { .. }) = scale.tracks().get(hole.track.0 as usize) {
            end = end.max(sounding_span(scale, def, &hole).1);
        }
    }
    TimeUs(end)
}

fn voices(book: &Book) -> Vec<Voice> {
    let tracks = book.scale().tracks();
    let mut voices = Vec::new();
    for (_id, hole) in book.holes() {
        let Some(def) = tracks.get(hole.track.0 as usize) else {
            continue;
        };
        let (start_us, end_us) = sounding_span(book.scale(), def, &hole);
        if end_us <= start_us {
            continue;
        }
        match def {
            TrackDef::Note { midi, .. } => voices.push(Voice::Tone {
                midi: *midi,
                start_us,
                end_us,
            }),
            TrackDef::Percussion { midi, .. } => voices.push(Voice::Drum {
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
    let tones: Vec<_> = voice_list
        .iter()
        .filter(|voice| matches!(voice, Voice::Tone { .. }))
        .cloned()
        .collect();
    let drums: Vec<_> = voice_list
        .into_iter()
        .filter(|voice| matches!(voice, Voice::Drum { .. }))
        .collect();
    let tone_count = tones.len();
    let count = tone_count + usize::from(!drums.is_empty());
    if count == 0 {
        proceed(progress, 1.0)?;
        return Ok(out);
    }
    for (index, voice) in tones.into_iter().enumerate() {
        let start = index as f32 / count as f32;
        let end = (index + 1) as f32 / count as f32;
        let mut step = |local: f32| progress(start + (end - start) * local.clamp(0.0, 1.0));
        if let Voice::Tone {
            midi,
            start_us,
            end_us,
        } = voice
        {
            mix_tone(&mut out, origin_us, midi, start_us, end_us, &mut step)?;
        }
    }
    if !drums.is_empty() {
        let mut events = drum_events(&drums, origin_us, frames);
        events.sort_by(|left, right| {
            left.frame()
                .cmp(&right.frame())
                .then_with(|| left.is_on().cmp(&right.is_on()))
        });
        let mut synth = open_drum_synth(SAMPLE_RATE as f32)?;
        let start = tone_count as f32 / count as f32;
        let mut step = |local: f32| progress(start + (1.0 - start) * local.clamp(0.0, 1.0));
        mix_synth(&mut out, &mut synth, &events, frames, &mut step)?;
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

fn drum_events(voices: &[Voice], origin_us: i64, frames: usize) -> Vec<MidiEvent> {
    let mut events = Vec::new();
    for voice in voices {
        let Voice::Drum {
            midi,
            start_us,
            end_us,
        } = *voice
        else {
            continue;
        };
        push_drum_event(&mut events, midi, start_us, end_us, origin_us, frames);
    }
    events
}

fn push_drum_event(
    events: &mut Vec<MidiEvent>,
    midi: u8,
    start_us: i64,
    end_us: i64,
    origin_us: i64,
    frames: usize,
) {
    let start = us_to_frame(start_us, origin_us);
    let mut end = us_to_frame(end_us, origin_us);
    if end <= start {
        end = start + 1;
    }
    if end <= 0 || start >= frames as i64 {
        return;
    }
    let start = start.max(0) as usize;
    let end = (end.max(0) as usize).min(frames);
    if end <= start {
        return;
    }
    let key = i32::from(gm_drum_key(midi));
    events.push(MidiEvent::On {
        frame: start,
        channel: PERCUSSION_CHANNEL,
        key,
    });
    events.push(MidiEvent::Off {
        frame: end,
        channel: PERCUSSION_CHANNEL,
        key,
    });
}

fn mix_synth(
    out: &mut [f32],
    synth: &mut Synth,
    events: &[MidiEvent],
    frames: usize,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<(), PlayError> {
    let mut event_index = 0;
    let mut frame = 0;
    let total = frames.max(1) as u64;
    let mut extra = vec![0.0_f32; RENDER_BLOCK * 2];
    while frame < frames {
        let block_end = frame + RENDER_BLOCK;
        while event_index < events.len() && events[event_index].frame() < block_end {
            match events[event_index] {
                MidiEvent::On { channel, key, .. } => {
                    let _ = synth.note_on(channel as u8, key as u8, VELOCITY as u8);
                }
                MidiEvent::Off { channel, key, .. } => {
                    let _ = synth.note_off(channel as u8, key as u8);
                }
            }
            event_index += 1;
        }
        let count = RENDER_BLOCK.min(frames - frame);
        extra[..count * 2].fill(0.0);
        synth.render(&mut extra[..count * 2]);
        for (dest, add) in out[frame * 2..frame * 2 + count * 2]
            .iter_mut()
            .zip(extra.iter())
        {
            *dest += *add;
        }
        frame += RENDER_BLOCK;
        proceed(progress, fraction(frame.min(frames) as u64, total))?;
    }
    Ok(())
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

    // The fallback drums are a second pass over the whole book. Give that
    // pass its own share of the progress.
    let main_share = if misses_a_drum(&synth, bytes, &events) {
        0.5
    } else {
        0.99
    };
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
                    // voice. That code plays the embedded General MIDI drum.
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
        proceed(
            progress,
            fraction(frame.min(frames) as u64, total) * main_share,
        )?;
    }
    if !uncovered.is_empty() {
        let mut events = Vec::new();
        for (midi, start_frame, end_frame) in uncovered {
            push_drum_event(
                &mut events,
                midi,
                frame_to_us(start_frame, origin_us),
                frame_to_us(end_frame, origin_us),
                origin_us,
                frames,
            );
        }
        events.sort_by(|left, right| {
            left.frame()
                .cmp(&right.frame())
                .then_with(|| left.is_on().cmp(&right.is_on()))
        });
        let mut synth = open_drum_synth(SAMPLE_RATE as f32)?;
        mix_synth(&mut out, &mut synth, &events, frames, &mut |local| {
            progress(main_share + (1.0 - main_share) * local)
        })?;
        for sample in &mut out {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }
    proceed(progress, 1.0)?;
    Ok(out)
}

/// True when a percussion key of `events` has no sample in the bank.
fn misses_a_drum(synth: &Synth, bytes: &[u8], events: &[MidiEvent]) -> bool {
    let mut keys = [false; 128];
    for event in events {
        if let MidiEvent::On { channel, key, .. } = *event {
            if channel == PERCUSSION_CHANNEL {
                if let Some(used) = keys.get_mut(key as usize) {
                    *used = true;
                }
            }
        }
    }
    if !keys.contains(&true) {
        return false;
    }
    let has_kit = synth
        .soundfont(0)
        .is_some_and(|font| font.presets().any(|preset| preset.bank == 128));
    if !has_kit {
        return true;
    }
    // A separate synth, so probing leaves no voice in the one that renders.
    let Ok(mut probe) = open_synth(bytes, SAMPLE_RATE as f32, 0.4) else {
        return false;
    };
    (0..128_u8)
        .filter(|key| keys[usize::from(*key)])
        .any(|key| {
            let started = probe
                .note_on(PERCUSSION_CHANNEL as u8, key, VELOCITY as u8)
                .unwrap_or(0);
            let _ = probe.note_off(PERCUSSION_CHANNEL as u8, key);
            started == 0
        })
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
        let (start_us, end_us) = sounding_span(book.scale(), def, &hole);
        let start = us_to_frame(start_us, origin_us);
        let mut end = us_to_frame(end_us, origin_us);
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
