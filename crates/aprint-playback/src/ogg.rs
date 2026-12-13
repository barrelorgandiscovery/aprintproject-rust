//! Ogg Vorbis of the same performance as [`crate::render_wav`].

use std::num::{NonZeroU32, NonZeroU8};

use aprint_kernel::Book;
use vorbis_enc::{BitrateManagementStrategy, EncoderBuilder};

use crate::error::PlayError;
use crate::render::SAMPLE_RATE;
use crate::wav::{render_pcm, render_pcm_with};

const RATE: NonZeroU32 = NonZeroU32::new(SAMPLE_RATE).expect("44100");
const STEREO: NonZeroU8 = NonZeroU8::new(2).expect("stereo");
/// Vorbis VBR quality on the encoder's 0–1 scale. About 128 kbps for stereo.
const QUALITY: f32 = 0.4;

/// Encodes [`render_pcm`] as Ogg Vorbis and returns the file bytes.
///
/// An empty book, which has no samples, becomes a short silent stream so the
/// container is still a valid Ogg file.
pub fn render_ogg(book: &Book, soundfont: Option<&[u8]>) -> Result<Vec<u8>, PlayError> {
    let pcm = render_pcm(book, soundfont)?;
    encode(book.title(), &pcm, None, &mut |_| true)
}

/// Same file as [`render_ogg`]. `progress` moves from 0 to 1.
///
/// Returning `false` stops the encode. Nothing is written.
///
/// Vorbis is handed the samples in one-second pieces so the fraction can move
/// during the encode. A single piece, which is what [`render_ogg`] writes, keeps
/// the same bytes.
pub fn render_ogg_with(
    book: &Book,
    soundfont: Option<&[u8]>,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Vec<u8>, PlayError> {
    let pcm = render_pcm_with(book, soundfont, &mut |fraction| progress(fraction * 0.7))?;
    encode(
        book.title(),
        &pcm,
        Some(usize::try_from(SAMPLE_RATE).unwrap_or(44_100)),
        &mut |fraction| progress(0.7 + fraction * 0.3),
    )
}

fn encode(
    title: &str,
    pcm: &[f32],
    chunk: Option<usize>,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Vec<u8>, PlayError> {
    let (left, right) = planar(pcm);
    let mut encoder = EncoderBuilder::new(RATE, STEREO, Vec::new())
        .bitrate_management_strategy(BitrateManagementStrategy::QualityVbr {
            target_quality: QUALITY,
        })
        .comment_tag("TITLE", title)
        .comment_tag("ENCODER", "APrint")
        .build()
        .map_err(|err| PlayError::Ogg(err.to_string()))?;
    let frames = left.len().max(1);
    let step = chunk.unwrap_or(frames).max(1);
    let mut done = 0;
    while done < left.len() {
        let end = (done + step).min(left.len());
        encoder
            .encode_audio_block([&left[done..end], &right[done..end]])
            .map_err(|err| PlayError::Ogg(err.to_string()))?;
        done = end;
        crate::render::proceed(progress, done as f32 / frames as f32)?;
    }
    crate::render::proceed(progress, 1.0)?;
    encoder
        .finish()
        .map_err(|err| PlayError::Ogg(err.to_string()))
}

fn planar(interleaved: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let frames = interleaved.len() / 2;
    let mut left = Vec::with_capacity(frames.max(1));
    let mut right = Vec::with_capacity(frames.max(1));
    for frame in interleaved.as_chunks::<2>().0 {
        left.push(frame[0]);
        right.push(frame[1]);
    }
    if left.is_empty() {
        left.push(0.0);
        right.push(0.0);
    }
    (left, right)
}
