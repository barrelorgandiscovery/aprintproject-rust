//! Microphone capture for assistant dictation. The stream stays on the UI thread.

use std::io::Cursor;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};

const TARGET_RATE: u32 = 16_000;
const MAX_SECONDS: u64 = 60;
const MIN_SECONDS: f32 = 0.3;

/// Live capture. Dropping it stops the microphone.
pub struct Recorder {
    stream: Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    error: Arc<Mutex<Option<String>>>,
    sample_rate: u32,
    started: Instant,
}

impl Recorder {
    /// Opens the default input device and starts recording.
    pub fn start() -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| "microphone missing".to_string())?;
        let supported = device
            .default_input_config()
            .map_err(|err| format!("microphone denied: {err}"))?;
        let sample_rate = supported.sample_rate();
        let channels = supported.channels();
        if channels == 0 {
            return Err("microphone missing".into());
        }
        let format = supported.sample_format();
        let config = supported.config();
        let samples = Arc::new(Mutex::new(Vec::new()));
        let error = Arc::new(Mutex::new(None));
        let stream = build_stream(
            &device,
            &config,
            format,
            channels,
            Arc::clone(&samples),
            Arc::clone(&error),
        )?;
        stream
            .play()
            .map_err(|err| format!("microphone denied: {err}"))?;
        Ok(Self {
            stream,
            samples,
            error,
            sample_rate,
            started: Instant::now(),
        })
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    pub fn reached_limit(&self) -> bool {
        self.elapsed() >= Duration::from_secs(MAX_SECONDS)
    }

    /// Stops the microphone and returns a 16 kHz mono WAV.
    pub fn finish(self) -> Result<Vec<u8>, String> {
        if let Some(err) = self.error.lock().ok().and_then(|guard| guard.clone()) {
            return Err(err);
        }
        drop(self.stream);
        let captured = self
            .samples
            .lock()
            .map_err(|_| "microphone denied: lock".to_string())?
            .clone();
        encode_wav(&captured, self.sample_rate)
    }
}

fn build_stream(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    format: SampleFormat,
    channels: u16,
    samples: Arc<Mutex<Vec<f32>>>,
    error: Arc<Mutex<Option<String>>>,
) -> Result<Stream, String> {
    let on_error = {
        let error = Arc::clone(&error);
        move |err: cpal::Error| {
            if let Ok(mut slot) = error.lock() {
                *slot = Some(format!("microphone denied: {err}"));
            }
        }
    };
    let stream = match format {
        SampleFormat::F32 => {
            let samples = Arc::clone(&samples);
            device.build_input_stream(
                *config,
                move |data: &[f32], _| push_frames(&samples, data, channels, |sample| sample),
                on_error,
                None,
            )
        }
        SampleFormat::I16 => {
            let samples = Arc::clone(&samples);
            device.build_input_stream(
                *config,
                move |data: &[i16], _| {
                    push_frames(&samples, data, channels, |sample| {
                        f32::from(sample) / 32768.0
                    })
                },
                on_error,
                None,
            )
        }
        SampleFormat::U16 => {
            let samples = Arc::clone(&samples);
            device.build_input_stream(
                *config,
                move |data: &[u16], _| {
                    push_frames(&samples, data, channels, |sample| {
                        (f32::from(sample) / 32768.0) - 1.0
                    })
                },
                on_error,
                None,
            )
        }
        other => {
            return Err(format!("microphone denied: unsupported format {other:?}"));
        }
    };
    stream.map_err(|err| format!("microphone denied: {err}"))
}

fn push_frames<T: Copy>(
    samples: &Arc<Mutex<Vec<f32>>>,
    data: &[T],
    channels: u16,
    convert: impl Fn(T) -> f32,
) {
    let channels = usize::from(channels).max(1);
    let Ok(mut out) = samples.lock() else {
        return;
    };
    let max = 192_000 * MAX_SECONDS as usize;
    if out.len() >= max {
        return;
    }
    for frame in data.chunks(channels) {
        let mut sum = 0.0;
        for sample in frame {
            sum += convert(*sample);
        }
        out.push(sum / frame.len() as f32);
    }
}

fn encode_wav(mono: &[f32], sample_rate: u32) -> Result<Vec<u8>, String> {
    if sample_rate == 0 {
        return Err("speech empty".into());
    }
    let seconds = mono.len() as f32 / sample_rate as f32;
    if seconds < MIN_SECONDS {
        return Err("speech empty".into());
    }
    let resampled = resample(mono, sample_rate, TARGET_RATE);
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: TARGET_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = hound::WavWriter::new(&mut cursor, spec)
            .map_err(|err| format!("speech empty: {err}"))?;
        for sample in resampled {
            let value = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
            writer
                .write_sample(value)
                .map_err(|err| format!("speech empty: {err}"))?;
        }
        writer
            .finalize()
            .map_err(|err| format!("speech empty: {err}"))?;
    }
    Ok(cursor.into_inner())
}

fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == 0 || to == 0 || input.is_empty() {
        return Vec::new();
    }
    if from == to {
        return input.to_vec();
    }
    let out_len = ((input.len() as u64) * u64::from(to) / u64::from(from)).max(1) as usize;
    let mut out = Vec::with_capacity(out_len);
    let ratio = from as f32 / to as f32;
    for index in 0..out_len {
        let src = index as f32 * ratio;
        let left = src.floor() as usize;
        let right = (left + 1).min(input.len() - 1);
        let frac = src - left as f32;
        let sample = input[left.min(input.len() - 1)] * (1.0 - frac) + input[right] * frac;
        out.push(sample);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{encode_wav, resample};

    #[test]
    fn wav_header_is_16khz_mono() {
        let samples = vec![0.1; 16_000];
        let wav = encode_wav(&samples, 16_000).expect("wav");
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        let reader = hound::WavReader::new(std::io::Cursor::new(wav)).expect("read");
        assert_eq!(reader.spec().channels, 1);
        assert_eq!(reader.spec().sample_rate, 16_000);
        assert_eq!(reader.spec().bits_per_sample, 16);
    }

    #[test]
    fn short_capture_is_empty() {
        let err = encode_wav(&[0.0; 10], 16_000).unwrap_err();
        assert_eq!(err, "speech empty");
    }

    #[test]
    fn resample_halves_the_length() {
        let input: Vec<f32> = (0..32).map(|n| n as f32).collect();
        let out = resample(&input, 32_000, 16_000);
        assert_eq!(out.len(), 16);
    }
}
