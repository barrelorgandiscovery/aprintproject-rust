use crate::audition::{AuditionEngine, AuditionNote, Chord};
use crate::error::PlayError;
use crate::prepare::PreparedAudio;
use crate::render::{render_interleaved, SAMPLE_RATE};
use aprint_kernel::{Book, TimeUs};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig, SupportedStreamConfig};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Plays a pre-rendered book on the default output device.
///
/// `play` renders the buffer on the calling thread, then starts a thread that
/// owns the stream. A window renders with [`crate::Preparation`] instead and
/// hands the result to `play_prepared`. The callback only pulls from that buffer. `position` reads
/// an atomic the callback updates. `stop` sets a flag; it does not kill the thread.
pub struct AudioPlayer {
    stop: Arc<AtomicBool>,
    position: Arc<AtomicI64>,
    worker: Option<JoinHandle<()>>,
    chord: Arc<Mutex<Chord>>,
    sounding: Chord,
    auditioning: bool,
}

impl Default for AudioPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioPlayer {
    pub fn new() -> Self {
        Self {
            stop: Arc::new(AtomicBool::new(false)),
            position: Arc::new(AtomicI64::new(0)),
            worker: None,
            chord: Arc::new(Mutex::new(Chord::default())),
            sounding: Chord::default(),
            auditioning: false,
        }
    }

    /// Renders `book` from `from` and plays it.
    ///
    /// Stops any current playback first. A seek is that stop plus the next `from`.
    /// Returns an error when the device cannot be opened. Tests should call
    /// [`crate::render_wav`] instead of this method.
    pub fn play(
        &mut self,
        book: &Book,
        soundfont: Option<&[u8]>,
        from: TimeUs,
    ) -> Result<(), PlayError> {
        self.shutdown();
        let pcm = render_interleaved(book, soundfont, from)?;
        self.start(pcm, from.0.max(0))
    }

    /// Plays audio rendered ahead of time, from where that render began.
    ///
    /// Stops any current playback first. Only opening the device happens here.
    pub fn play_prepared(&mut self, audio: PreparedAudio) -> Result<(), PlayError> {
        self.shutdown();
        self.start(audio.pcm, audio.from_us)
    }

    fn start(&mut self, pcm: Vec<f32>, from_us: i64) -> Result<(), PlayError> {
        let stop = Arc::new(AtomicBool::new(false));
        let position = Arc::new(AtomicI64::new(from_us));
        let stream = open_stream(pcm, from_us, Arc::clone(&stop), Arc::clone(&position))?;
        let stop_for_thread = Arc::clone(&stop);
        let worker = thread::spawn(move || {
            while !stop_for_thread.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(20));
            }
            drop(stream);
        });
        self.stop = stop;
        self.position = position;
        self.worker = Some(worker);
        self.auditioning = false;
        Ok(())
    }

    /// Hold `notes` until the set changes or [`AudioPlayer::stop`] runs.
    ///
    /// The same set leaves the sounding notes alone. A change replaces that
    /// set. This does not move [`AudioPlayer::position`].
    pub fn audition(
        &mut self,
        notes: &[AuditionNote],
        soundfont: Option<&[u8]>,
    ) -> Result<(), PlayError> {
        let chord = Chord::from_notes(notes);
        if self.auditioning && self.sounding == chord {
            return Ok(());
        }
        if !self.auditioning {
            self.shutdown();
            self.store_chord(chord);
            self.start_audition(soundfont)?;
            return Ok(());
        }
        self.store_chord(chord);
        Ok(())
    }

    pub fn stop(&mut self) {
        self.shutdown();
    }

    pub fn position(&self) -> TimeUs {
        TimeUs(self.position.load(Ordering::Acquire))
    }

    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        self.position.store(0, Ordering::Release);
        self.auditioning = false;
        self.store_chord(Chord::default());
    }

    fn store_chord(&mut self, chord: Chord) {
        self.sounding = chord;
        if let Ok(mut guard) = self.chord.lock() {
            *guard = chord;
        }
    }

    fn start_audition(&mut self, soundfont: Option<&[u8]>) -> Result<(), PlayError> {
        let stop = Arc::new(AtomicBool::new(false));
        let stream = open_audition_stream(Arc::clone(&self.chord), soundfont, Arc::clone(&stop))?;
        let stop_for_thread = Arc::clone(&stop);
        let worker = thread::spawn(move || {
            while !stop_for_thread.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(20));
            }
            drop(stream);
        });
        self.stop = stop;
        self.worker = Some(worker);
        self.auditioning = true;
        Ok(())
    }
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

struct Pull {
    pcm: Vec<f32>,
    frames: usize,
    cursor: usize,
    src_pos: f64,
    step: f64,
    same_rate: bool,
    channels: usize,
    from_us: i64,
    position: Arc<AtomicI64>,
    stop: Arc<AtomicBool>,
}

impl Pull {
    fn new(
        pcm: Vec<f32>,
        from_us: i64,
        dst_rate: u32,
        channels: usize,
        position: Arc<AtomicI64>,
        stop: Arc<AtomicBool>,
    ) -> Self {
        let frames = pcm.len() / 2;
        let same_rate = dst_rate == SAMPLE_RATE;
        let step = if dst_rate == 0 {
            1.0
        } else {
            f64::from(SAMPLE_RATE) / f64::from(dst_rate)
        };
        Self {
            pcm,
            frames,
            cursor: 0,
            src_pos: 0.0,
            step,
            same_rate,
            channels,
            from_us,
            position,
            stop,
        }
    }

    fn write<T>(&mut self, output: &mut [T], convert: &impl Fn(f32) -> T) {
        if self.stop.load(Ordering::Acquire) {
            for sample in output.iter_mut() {
                *sample = convert(0.0);
            }
            return;
        }
        let channels = self.channels.max(1);
        let frames_out = output.len() / channels;
        for frame in 0..frames_out {
            let (left, right) = self.next_frame();
            let base = frame * channels;
            if channels == 1 {
                output[base] = convert(0.5 * (left + right));
            } else {
                output[base] = convert(left);
                output[base + 1] = convert(right);
                for channel in 2..channels {
                    output[base + channel] = convert(0.0);
                }
            }
        }
        self.publish();
    }

    fn next_frame(&mut self) -> (f32, f32) {
        if self.frames == 0 {
            return (0.0, 0.0);
        }
        if self.same_rate {
            if self.cursor >= self.frames {
                return (0.0, 0.0);
            }
            let index = self.cursor * 2;
            self.cursor += 1;
            (self.pcm[index], self.pcm[index + 1])
        } else if self.src_pos >= self.frames as f64 {
            (0.0, 0.0)
        } else {
            let sample = interpolate(&self.pcm, self.frames, self.src_pos);
            self.src_pos += self.step;
            sample
        }
    }

    fn publish(&self) {
        let consumed = if self.same_rate {
            self.cursor as f64
        } else {
            self.src_pos.min(self.frames as f64)
        };
        let us = self.from_us + (consumed / f64::from(SAMPLE_RATE) * 1_000_000.0) as i64;
        self.position.store(us, Ordering::Release);
    }
}

fn interpolate(pcm: &[f32], frames: usize, pos: f64) -> (f32, f32) {
    let index = pos.floor() as usize;
    if index >= frames {
        return (0.0, 0.0);
    }
    let frac = (pos - index as f64) as f32;
    let left = pcm[index * 2];
    let right = pcm[index * 2 + 1];
    if index + 1 >= frames {
        return (left, right);
    }
    let next_left = pcm[(index + 1) * 2];
    let next_right = pcm[(index + 1) * 2 + 1];
    (
        left + (next_left - left) * frac,
        right + (next_right - right) * frac,
    )
}

fn open_stream(
    pcm: Vec<f32>,
    from_us: i64,
    stop: Arc<AtomicBool>,
    position: Arc<AtomicI64>,
) -> Result<cpal::Stream, PlayError> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| PlayError::Device("no default output device".into()))?;
    let supported = select_config(&device)?;
    let format = supported.sample_format();
    let config = supported.config();
    if config.channels == 0 {
        return Err(PlayError::Device("output device has no channels".into()));
    }
    build_stream(&device, &config, format, pcm, from_us, stop, position)
}

fn select_config(device: &cpal::Device) -> Result<SupportedStreamConfig, PlayError> {
    let ranges = device
        .supported_output_configs()
        .map_err(|err| PlayError::Device(err.to_string()))?;
    let mut stereo = None;
    let mut other = None;
    for range in ranges {
        let channels = range.channels();
        let format = range.sample_format();
        let min = range.min_sample_rate();
        let max = range.max_sample_rate();
        let wants_44100 = format == SampleFormat::F32 && min <= SAMPLE_RATE && max >= SAMPLE_RATE;
        if stereo.is_none() && wants_44100 && channels == 2 {
            stereo = Some(range.with_sample_rate(SAMPLE_RATE));
            continue;
        }
        if other.is_none() {
            let rate = if (min..=max).contains(&SAMPLE_RATE) {
                SAMPLE_RATE
            } else {
                max
            };
            other = Some(range.with_sample_rate(rate));
        }
    }
    if let Some(config) = stereo.or(other) {
        return Ok(config);
    }
    device
        .default_output_config()
        .map_err(|err| PlayError::Device(err.to_string()))
}

fn build_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    format: SampleFormat,
    pcm: Vec<f32>,
    from_us: i64,
    stop: Arc<AtomicBool>,
    position: Arc<AtomicI64>,
) -> Result<cpal::Stream, PlayError> {
    let channels = config.channels as usize;
    let rate = config.sample_rate;
    let make = |pcm| {
        Pull::new(
            pcm,
            from_us,
            rate,
            channels,
            Arc::clone(&position),
            Arc::clone(&stop),
        )
    };
    let stream = match format {
        SampleFormat::F32 => {
            let mut pull = make(pcm);
            device.build_output_stream(
                *config,
                move |output: &mut [f32], _| pull.write(output, &|sample| sample.clamp(-1.0, 1.0)),
                |_| {},
                None,
            )
        }
        SampleFormat::I16 => {
            let mut pull = make(pcm);
            device.build_output_stream(
                *config,
                move |output: &mut [i16], _| pull.write(output, &f32_to_i16),
                |_| {},
                None,
            )
        }
        SampleFormat::U16 => {
            let mut pull = make(pcm);
            device.build_output_stream(
                *config,
                move |output: &mut [u16], _| pull.write(output, &f32_to_u16),
                |_| {},
                None,
            )
        }
        SampleFormat::F64 => {
            let mut pull = make(pcm);
            device.build_output_stream(
                *config,
                move |output: &mut [f64], _| {
                    pull.write(output, &|sample| f64::from(sample.clamp(-1.0, 1.0)))
                },
                |_| {},
                None,
            )
        }
        other => {
            return Err(PlayError::Device(format!(
                "unsupported sample format {other}"
            )))
        }
    };
    let stream = stream.map_err(|err| PlayError::Device(err.to_string()))?;
    stream
        .play()
        .map_err(|err| PlayError::Device(err.to_string()))?;
    Ok(stream)
}

struct AuditionCb {
    engine: AuditionEngine,
    chord: Arc<Mutex<Chord>>,
    stop: Arc<AtomicBool>,
    scratch: Vec<f32>,
    channels: usize,
}

impl AuditionCb {
    fn write<T>(&mut self, output: &mut [T], convert: &impl Fn(f32) -> T) {
        let channels = self.channels.max(1);
        let frames = output.len() / channels;
        let samples = frames.saturating_mul(2);
        if self.scratch.len() < samples {
            self.scratch.resize(samples, 0.0);
        }
        let buf = &mut self.scratch[..samples];
        if self.stop.load(Ordering::Acquire) {
            buf.fill(0.0);
        } else {
            let chord = self.chord.lock().map(|guard| *guard).unwrap_or_default();
            self.engine.render(chord, buf);
        }
        for sample in output.iter_mut() {
            *sample = convert(0.0);
        }
        for frame in 0..frames {
            let left = buf[frame * 2];
            let right = buf[frame * 2 + 1];
            let base = frame * channels;
            if channels == 1 {
                output[base] = convert(0.5 * (left + right));
            } else {
                output[base] = convert(left);
                output[base + 1] = convert(right);
            }
        }
    }
}

fn open_audition_stream(
    chord: Arc<Mutex<Chord>>,
    soundfont: Option<&[u8]>,
    stop: Arc<AtomicBool>,
) -> Result<cpal::Stream, PlayError> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| PlayError::Device("no default output device".into()))?;
    let supported = select_config(&device)?;
    let format = supported.sample_format();
    let config = supported.config();
    let channels = config.channels as usize;
    if channels == 0 {
        return Err(PlayError::Device("output device has no channels".into()));
    }
    let engine = AuditionEngine::new(soundfont, config.sample_rate)?;
    let mut callback = AuditionCb {
        engine,
        chord,
        stop,
        scratch: Vec::new(),
        channels,
    };
    let stream = match format {
        SampleFormat::F32 => device.build_output_stream(
            config,
            move |output: &mut [f32], _| callback.write(output, &|sample| sample.clamp(-1.0, 1.0)),
            |_| {},
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            config,
            move |output: &mut [i16], _| callback.write(output, &f32_to_i16),
            |_| {},
            None,
        ),
        SampleFormat::U16 => device.build_output_stream(
            config,
            move |output: &mut [u16], _| callback.write(output, &f32_to_u16),
            |_| {},
            None,
        ),
        SampleFormat::F64 => device.build_output_stream(
            config,
            move |output: &mut [f64], _| {
                callback.write(output, &|sample| f64::from(sample.clamp(-1.0, 1.0)))
            },
            |_| {},
            None,
        ),
        other => {
            return Err(PlayError::Device(format!(
                "unsupported sample format {other}"
            )))
        }
    };
    let stream = stream.map_err(|err| PlayError::Device(err.to_string()))?;
    stream
        .play()
        .map_err(|err| PlayError::Device(err.to_string()))?;
    Ok(stream)
}

fn f32_to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16
}

fn f32_to_u16(sample: f32) -> u16 {
    let unit = (sample.clamp(-1.0, 1.0) + 1.0) * 0.5;
    (unit * f32::from(u16::MAX)) as u16
}
