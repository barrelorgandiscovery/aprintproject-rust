//! Plays a pre-rendered buffer through the Web Audio API.
//!
//! The first Play of a book renders on the calling thread and keeps the
//! `AudioBuffer`. Later Play, Stop, and Rewind reuse that buffer and start
//! at an offset, so the page does not render the book again.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::audition::{midi_hz, AuditionNote};
use crate::drums::render_drum_stroke;
use crate::error::PlayError;
use crate::render::{render_interleaved, SAMPLE_RATE};
use aprint_kernel::{Book, TimeUs};
use wasm_bindgen::JsValue;

/// Plays a pre-rendered book in the page's audio context.
///
/// `play` starts an `AudioBufferSourceNode` on the cached buffer.
/// `position` reads the time already heard, from `AudioContext.currentTime`
/// minus the output latency. `stop` disconnects the source.
pub struct AudioPlayer {
    context: Option<web_sys::AudioContext>,
    playing: Option<Playing>,
    caches: Vec<CachedBuffer>,
    tones: Vec<HeldTone>,
    drums: Vec<HeldDrum>,
    strokes: Vec<Option<web_sys::AudioBuffer>>,
    audition_notes: Vec<AuditionNote>,
}

struct CachedBuffer {
    book: u64,
    font: u64,
    buffer: web_sys::AudioBuffer,
}

struct HeldTone {
    note: AuditionNote,
    osc: web_sys::OscillatorNode,
    gain: web_sys::GainNode,
}

struct HeldDrum {
    midi: u8,
    source: web_sys::AudioBufferSourceNode,
}

struct Playing {
    context: web_sys::AudioContext,
    source: web_sys::AudioBufferSourceNode,
    started_at: f64,
    from_us: i64,
}

impl Default for AudioPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioPlayer {
    pub fn new() -> Self {
        Self {
            context: None,
            playing: None,
            caches: Vec::new(),
            tones: Vec::new(),
            drums: Vec::new(),
            strokes: vec![None; 128],
            audition_notes: Vec::new(),
        }
    }

    /// Renders `book` once and keeps the buffer for later Play calls.
    pub fn prepare(&mut self, book: &Book, soundfont: Option<&[u8]>) -> Result<(), PlayError> {
        self.ensure_cache(book, soundfont)?;
        Ok(())
    }

    /// Plays `book` from `from`.
    ///
    /// Stops any current playback first. A seek is that stop plus the next `from`.
    /// The book is rendered from the start once; later calls start the same
    /// buffer at `from`.
    pub fn play(
        &mut self,
        book: &Book,
        soundfont: Option<&[u8]>,
        from: TimeUs,
    ) -> Result<(), PlayError> {
        self.shutdown();
        let buffer = self.ensure_cache(book, soundfont)?;
        let duration = buffer.duration();
        let from_us = from.0.max(0);
        let offset = from_us as f64 / 1_000_000.0;
        if duration <= 0.0 || offset >= duration {
            return Ok(());
        }
        let context = self.context()?;
        let _ = context.resume();
        let source = context.create_buffer_source().map_err(js_device)?;
        source.set_buffer(Some(&buffer));
        source
            .connect_with_audio_node(&context.destination())
            .map_err(js_device)?;
        let started_at = context.current_time();
        if offset > 0.0 {
            source
                .start_with_when_and_grain_offset(0.0, offset)
                .map_err(js_device)?;
        } else {
            source.start().map_err(js_device)?;
        }
        self.playing = Some(Playing {
            started_at,
            context: context.clone(),
            source,
            from_us,
        });
        Ok(())
    }

    fn ensure_cache(
        &mut self,
        book: &Book,
        soundfont: Option<&[u8]>,
    ) -> Result<web_sys::AudioBuffer, PlayError> {
        let book_stamp = book_stamp(book);
        let font_stamp = font_stamp(soundfont);
        if let Some(cache) = self
            .caches
            .iter()
            .find(|cache| cache.book == book_stamp && cache.font == font_stamp)
        {
            return Ok(cache.buffer.clone());
        }
        let pcm = render_interleaved(book, soundfont, TimeUs(0))?;
        let frames = pcm.len() / 2;
        let frames = u32::try_from(frames).map_err(|_| {
            PlayError::Device("the rendered buffer is too long for Web Audio".into())
        })?;
        let context = self.context()?;
        let buffer = context
            .create_buffer(2, frames.max(1), SAMPLE_RATE as f32)
            .map_err(js_device)?;
        if frames > 0 {
            let mut left = vec![0.0; frames as usize];
            let mut right = vec![0.0; frames as usize];
            for (index, chunk) in pcm.chunks_exact(2).enumerate() {
                left[index] = chunk[0];
                right[index] = chunk[1];
            }
            buffer.copy_to_channel(&mut left, 0).map_err(js_device)?;
            buffer.copy_to_channel(&mut right, 1).map_err(js_device)?;
        }
        self.caches.push(CachedBuffer {
            book: book_stamp,
            font: font_stamp,
            buffer: buffer.clone(),
        });
        if self.caches.len() > 4 {
            self.caches.remove(0);
        }
        Ok(buffer)
    }

    /// Hold `notes` until the set changes or [`AudioPlayer::stop`] runs.
    ///
    /// The browser path uses oscillators for pitches and the embedded General
    /// MIDI drum kit for percussion. The same set leaves those voices running.
    pub fn audition(
        &mut self,
        notes: &[AuditionNote],
        _soundfont: Option<&[u8]>,
    ) -> Result<(), PlayError> {
        self.stop_buffer();
        let mut notes = notes.to_vec();
        notes.sort_unstable();
        notes.dedup();
        if self.audition_notes == notes && self.context.is_some() {
            return Ok(());
        }
        let context = self.context()?;
        let _ = context.resume();
        self.sync_tones(&context, &notes)?;
        self.sync_drums(&context, &notes)?;
        self.audition_notes = notes;
        Ok(())
    }

    pub fn stop(&mut self) {
        self.shutdown();
    }

    pub fn position(&self) -> TimeUs {
        let Some(playing) = &self.playing else {
            return TimeUs(0);
        };
        let heard = playing.context.current_time() - output_latency(&playing.context);
        let elapsed = heard - playing.started_at;
        let add = if elapsed.is_finite() && elapsed > 0.0 {
            (elapsed * 1_000_000.0) as i64
        } else {
            0
        };
        TimeUs(playing.from_us.saturating_add(add))
    }

    fn context(&mut self) -> Result<web_sys::AudioContext, PlayError> {
        if let Some(context) = &self.context {
            return Ok(context.clone());
        }
        let context = web_sys::AudioContext::new().map_err(js_device)?;
        self.context = Some(context.clone());
        Ok(context)
    }

    fn shutdown(&mut self) {
        self.stop_buffer();
        self.stop_voices();
    }

    fn stop_buffer(&mut self) {
        if let Some(playing) = self.playing.take() {
            // web-sys marks both `stop` overloads deprecated and offers no replacement.
            #[allow(deprecated)]
            let _ = playing.source.stop();
            let _ = playing.source.disconnect();
        }
    }

    fn stop_voices(&mut self) {
        for held in self.tones.drain(..) {
            stop_osc(&held.osc);
            let _ = held.osc.disconnect();
            let _ = held.gain.disconnect();
        }
        for held in self.drums.drain(..) {
            stop_source(&held.source);
            let _ = held.source.disconnect();
        }
        self.audition_notes.clear();
    }

    fn sync_tones(
        &mut self,
        context: &web_sys::AudioContext,
        notes: &[AuditionNote],
    ) -> Result<(), PlayError> {
        self.tones.retain(|held| {
            if notes.iter().any(|note| *note == held.note) {
                true
            } else {
                stop_osc(&held.osc);
                let _ = held.osc.disconnect();
                let _ = held.gain.disconnect();
                false
            }
        });
        for note in notes.iter().filter(|note| !note.percussion) {
            if self.tones.iter().any(|held| held.note == *note) {
                continue;
            }
            self.tones.push(start_tone(context, *note)?);
        }
        Ok(())
    }

    fn sync_drums(
        &mut self,
        context: &web_sys::AudioContext,
        notes: &[AuditionNote],
    ) -> Result<(), PlayError> {
        self.drums.retain(|held| {
            if notes
                .iter()
                .any(|note| note.percussion && note.midi == held.midi)
            {
                true
            } else {
                stop_source(&held.source);
                let _ = held.source.disconnect();
                false
            }
        });
        for note in notes.iter().filter(|note| note.percussion) {
            if self.drums.iter().any(|held| held.midi == note.midi) {
                continue;
            }
            let stroke = self.stroke_buffer(context, note.midi)?;
            let source = context.create_buffer_source().map_err(js_device)?;
            source.set_buffer(Some(&stroke));
            source
                .connect_with_audio_node(&context.destination())
                .map_err(js_device)?;
            source.start().map_err(js_device)?;
            self.drums.push(HeldDrum {
                midi: note.midi,
                source,
            });
        }
        Ok(())
    }

    fn stroke_buffer(
        &mut self,
        context: &web_sys::AudioContext,
        midi: u8,
    ) -> Result<web_sys::AudioBuffer, PlayError> {
        let index = usize::from(midi);
        if let Some(buffer) = self.strokes.get(index).and_then(Option::as_ref) {
            return Ok(buffer.clone());
        }
        let pcm = render_drum_stroke(midi, SAMPLE_RATE)?;
        let frames = (pcm.len() / 2) as u32;
        let buffer = context
            .create_buffer(2, frames.max(1), SAMPLE_RATE as f32)
            .map_err(js_device)?;
        let mut left = vec![0.0; frames.max(1) as usize];
        let mut right = vec![0.0; frames.max(1) as usize];
        for (frame, chunk) in pcm.chunks_exact(2).enumerate() {
            left[frame] = chunk[0];
            right[frame] = chunk[1];
        }
        buffer.copy_to_channel(&mut left, 0).map_err(js_device)?;
        buffer.copy_to_channel(&mut right, 1).map_err(js_device)?;
        if let Some(slot) = self.strokes.get_mut(index) {
            *slot = Some(buffer.clone());
        }
        Ok(buffer)
    }
}

fn start_tone(context: &web_sys::AudioContext, note: AuditionNote) -> Result<HeldTone, PlayError> {
    let osc = context.create_oscillator().map_err(js_device)?;
    osc.set_type(web_sys::OscillatorType::Sine);
    osc.frequency().set_value(midi_hz(note.midi));
    let gain = context.create_gain().map_err(js_device)?;
    gain.gain().set_value(0.2);
    osc.connect_with_audio_node(&gain).map_err(js_device)?;
    gain.connect_with_audio_node(&context.destination())
        .map_err(js_device)?;
    osc.start().map_err(js_device)?;
    Ok(HeldTone { note, osc, gain })
}

fn stop_osc(osc: &web_sys::OscillatorNode) {
    #[allow(deprecated)]
    let _ = osc.stop();
}

fn stop_source(source: &web_sys::AudioBufferSourceNode) {
    #[allow(deprecated)]
    let _ = source.stop();
}

impl Drop for AudioPlayer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl aprint_host::Player for AudioPlayer {
    fn play(
        &mut self,
        book: &Book,
        soundfont: Option<&[u8]>,
        from: TimeUs,
    ) -> Result<(), aprint_host::PlayerError> {
        AudioPlayer::play(self, book, soundfont, from)
            .map_err(|err| aprint_host::PlayerError::Message(err.to_string()))
    }

    fn stop(&mut self) {
        AudioPlayer::stop(self);
    }

    fn position(&self) -> TimeUs {
        AudioPlayer::position(self)
    }
}

/// Seconds between the audio clock and the speakers. Missing in a browser
/// that does not report it, and then the playhead follows the audio clock.
fn output_latency(context: &web_sys::AudioContext) -> f64 {
    js_sys::Reflect::get(context, &JsValue::from_str("outputLatency"))
        .ok()
        .and_then(|value| value.as_f64())
        .filter(|latency| latency.is_finite() && *latency > 0.0)
        .unwrap_or(0.0)
}

fn js_device(value: JsValue) -> PlayError {
    let message = value
        .as_string()
        .unwrap_or_else(|| "Web Audio failed".into());
    PlayError::Device(message)
}

fn book_stamp(book: &Book) -> u64 {
    let mut hasher = DefaultHasher::new();
    book.length_us().0.hash(&mut hasher);
    book.hole_count().hash(&mut hasher);
    book.scale().name().hash(&mut hasher);
    book.scale().speed_mm_s().to_bits().hash(&mut hasher);
    for (id, hole) in book.holes() {
        id.hash(&mut hasher);
        hole.track.hash(&mut hasher);
        hole.start.0.hash(&mut hasher);
        hole.length.0.hash(&mut hasher);
    }
    for (id, time, event) in book.events() {
        id.hash(&mut hasher);
        time.0.hash(&mut hasher);
        format!("{event:?}").hash(&mut hasher);
    }
    hasher.finish()
}

fn font_stamp(soundfont: Option<&[u8]>) -> u64 {
    let mut hasher = DefaultHasher::new();
    match soundfont {
        Some(bytes) => bytes.hash(&mut hasher),
        None => 0u8.hash(&mut hasher),
    }
    hasher.finish()
}
