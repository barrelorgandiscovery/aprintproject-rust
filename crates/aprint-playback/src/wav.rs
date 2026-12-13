use crate::error::PlayError;
use crate::render::{render_interleaved, SAMPLE_RATE};
use aprint_kernel::{Book, TimeUs};
use std::io::Cursor;

/// Renders `book` to a stereo 16-bit WAV at 44100 Hz and returns the file bytes.
///
/// No output device is opened. `soundfont` is optional SoundFont 2 data. When it
/// is absent, notes are sines and percussion is a short noise burst. A
/// percussion code with no sample in the font uses that same noise. The file
/// lasts until the last hole, rounded up by at most one render block.
pub fn render_wav(book: &Book, soundfont: Option<&[u8]>) -> Result<Vec<u8>, PlayError> {
    let pcm = render_interleaved(book, soundfont, TimeUs(0))?;
    write_wav(&pcm)
}

fn write_wav(interleaved: &[f32]) -> Result<Vec<u8>, PlayError> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut cursor = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut cursor, spec)?;
    for sample in interleaved {
        let scaled = sample.clamp(-1.0, 1.0) * f32::from(i16::MAX);
        writer.write_sample(scaled as i16)?;
    }
    writer.finalize()?;
    Ok(cursor.into_inner())
}
