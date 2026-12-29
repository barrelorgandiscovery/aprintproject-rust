use crate::error::PlayError;
use crate::render::{render_reported, SAMPLE_RATE};
use aprint_kernel::{Book, TimeUs};
use std::io::Cursor;

/// Renders `book` to a stereo 16-bit WAV at 44100 Hz and returns the file bytes.
///
/// No output device is opened. `soundfont` is optional SoundFont 2 data. When it
/// is absent, notes are sines and percussion is the embedded General MIDI drum
/// kit. A percussion code with no sample in the font uses that same kit. The file
/// lasts until [`crate::performance_end`], rounded up by at most one render block.
pub fn render_wav(book: &Book, soundfont: Option<&[u8]>) -> Result<Vec<u8>, PlayError> {
    render_wav_with(book, soundfont, &mut |_| true)
}

/// Same file as [`render_wav`]. `progress` moves from 0 to 1 as the samples are made.
///
/// Returning `false` stops the render. Nothing is written.
pub fn render_wav_with(
    book: &Book,
    soundfont: Option<&[u8]>,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Vec<u8>, PlayError> {
    let pcm = render_pcm_with(book, soundfont, &mut |fraction| progress(fraction * 0.9))?;
    write_wav(&pcm, &mut |fraction| progress(0.9 + fraction * 0.1))
}

/// Stereo interleaved `f32` at [`SAMPLE_RATE`], the samples [`render_wav`] writes.
///
/// The same rules as [`render_wav`]: no output device, optional SoundFont, and
/// the buffer lasts until [`crate::performance_end`], rounded up by at most one render block.
/// An empty book yields an empty buffer.
pub fn render_pcm(book: &Book, soundfont: Option<&[u8]>) -> Result<Vec<f32>, PlayError> {
    render_pcm_with(book, soundfont, &mut |_| true)
}

/// Same buffer as [`render_pcm`]. `progress` moves from 0 to 1.
///
/// Returning `false` stops the render.
pub fn render_pcm_with(
    book: &Book,
    soundfont: Option<&[u8]>,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Vec<f32>, PlayError> {
    render_reported(book, soundfont, TimeUs(0), progress)
}

fn write_wav(
    interleaved: &[f32],
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Vec<u8>, PlayError> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut cursor = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut cursor, spec)?;
    let total = interleaved.len().max(1);
    for (index, sample) in interleaved.iter().enumerate() {
        let scaled = sample.clamp(-1.0, 1.0) * f32::from(i16::MAX);
        writer.write_sample(scaled as i16)?;
        if index.is_multiple_of(8_192) {
            crate::render::proceed(progress, index as f32 / total as f32)?;
        }
    }
    writer.finalize()?;
    crate::render::proceed(progress, 1.0)?;
    Ok(cursor.into_inner())
}
