//! A movie of a book scrolling while it plays.
//!
//! [`export_movie`] writes a QuickTime `.mov` of JPEG frames and 16-bit PCM.
//! [`export_mp4`] writes an MP4 of AV1 frames and Opus audio. Both run from the
//! start through the book length plus three seconds, at 25 frames per second.
//! The playhead stays in view the way playback does. Silence fills the picture
//! when the caller's sound is shorter, and the last frame holds when the sound
//! is longer.

#![forbid(unsafe_code)]

mod mov;
mod mp4;
mod paint;

use std::collections::HashSet;

use aprint_kernel::{Book, HoleId};
use thiserror::Error;

/// Frames per second of an exported movie.
pub const FPS: u32 = 25;
/// How long the picture keeps moving after the last hole, in microseconds.
pub const TAIL_US: i64 = 3_000_000;
/// Default picture width, in pixels.
pub const DEFAULT_WIDTH: u32 = 600;
/// Default picture height, in pixels.
pub const DEFAULT_HEIGHT: u32 = 400;

const MIN_SIDE: u32 = 16;
const MAX_SIDE: u32 = 4096;

/// What the movie draws besides the holes and the playhead.
///
/// The time ruler, track lines, and markers start on. Pipe-stop colors,
/// barlines, tempo, registration, and errors start off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovieLayers {
    pub ruler: bool,
    pub track_lines: bool,
    pub pipe_stops: bool,
    pub markers: bool,
    pub barlines: bool,
    pub tempo: bool,
    pub registration: bool,
    pub errors: bool,
}

impl Default for MovieLayers {
    fn default() -> Self {
        Self {
            ruler: true,
            track_lines: true,
            pipe_stops: false,
            markers: true,
            barlines: false,
            tempo: false,
            registration: false,
            errors: false,
        }
    }
}

/// Picture size and layers for [`export_movie`] and [`export_mp4`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovieOptions {
    pub width: u32,
    pub height: u32,
    pub layers: MovieLayers,
}

impl Default for MovieOptions {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            layers: MovieLayers::default(),
        }
    }
}

/// Why a movie could not be written.
#[derive(Debug, Error)]
pub enum VideoError {
    #[error("{0}")]
    Message(String),
    #[error(transparent)]
    Image(#[from] image::ImageError),
    /// The caller asked the encode to stop. No file is written.
    #[error("export cancelled")]
    Cancelled,
}

/// Which container [`export_for`] writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MovieFile {
    /// QuickTime: JPEG frames and 16-bit PCM.
    Mov,
    /// MP4: AV1 picture and Opus sound.
    Mp4,
}

impl MovieFile {
    /// `mov` or `mp4`, ignoring case.
    pub fn from_extension(extension: &str) -> Option<Self> {
        if extension.eq_ignore_ascii_case("mov") {
            Some(Self::Mov)
        } else if extension.eq_ignore_ascii_case("mp4") {
            Some(Self::Mp4)
        } else {
            None
        }
    }
}

/// Writes a `.mov` of `book`.
///
/// `interleaved_stereo` is left, right, left, right… at `sample_rate`. The
/// samples that are present are written unchanged as 16-bit PCM. Silence fills
/// the picture when the buffer is shorter than the book plus three seconds.
/// When the buffer is longer, the picture holds on the last frame until the
/// sound ends.
pub fn export_movie(
    book: &Book,
    interleaved_stereo: &[f32],
    sample_rate: u32,
    options: &MovieOptions,
) -> Result<Vec<u8>, VideoError> {
    export_movie_reporting(book, interleaved_stereo, sample_rate, options, &mut |_| {
        true
    })
}

fn export_movie_reporting(
    book: &Book,
    interleaved_stereo: &[f32],
    sample_rate: u32,
    options: &MovieOptions,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Vec<u8>, VideoError> {
    check_options(options, sample_rate)?;
    let pcm_frames = interleaved_stereo.len() / 2;
    let duration = duration_us(book, pcm_frames, sample_rate);
    let frames = frame_count(duration).max(1);
    let errors = if options.layers.errors {
        error_ids(book)
    } else {
        HashSet::new()
    };
    let pictured = book.length_us().0.saturating_add(TAIL_US).max(0);
    let mut jpegs = Vec::new();
    for index in 0..frames {
        let started = f64::from(index) / f64::from(frames);
        report(progress, (started * 0.95) as f32)?;
        let time = (i64::from(index) * 1_000_000 / i64::from(FPS)).min(pictured);
        let frame = paint::render_frame(book, time, options, &errors)?;
        jpegs.push(paint::encode_jpeg(&frame)?);
    }
    report(progress, 0.95)?;
    let samples = samples_for(frames, sample_rate)?;
    let pcm = mov::pcm_s16le(interleaved_stereo, samples);
    let bytes = mov::mux(options.width, options.height, sample_rate, &jpegs, &pcm)?;
    report(progress, 1.0)?;
    Ok(bytes)
}

/// `false` from `progress` stops the encode. The caller then writes no file.
pub(crate) fn report(
    progress: &mut dyn FnMut(f32) -> bool,
    fraction: f32,
) -> Result<(), VideoError> {
    if progress(fraction) {
        Ok(())
    } else {
        Err(VideoError::Cancelled)
    }
}

/// Writes an MP4 of `book`: AV1 picture and Opus sound.
///
/// The timeline matches [`export_movie`]. The sound is resampled to 48 kHz for
/// Opus. Width and height must both be even.
pub fn export_mp4(
    book: &Book,
    interleaved_stereo: &[f32],
    sample_rate: u32,
    options: &MovieOptions,
) -> Result<Vec<u8>, VideoError> {
    mp4::write(book, interleaved_stereo, sample_rate, options, &mut |_| {
        true
    })
}

/// Writes the container named by `file`.
pub fn export_for(
    book: &Book,
    interleaved_stereo: &[f32],
    sample_rate: u32,
    options: &MovieOptions,
    file: MovieFile,
) -> Result<Vec<u8>, VideoError> {
    export_for_with(
        book,
        interleaved_stereo,
        sample_rate,
        options,
        file,
        &mut |_| true,
    )
}

/// Same file as [`export_for`]. `progress` is 0 while the picture starts and 1
/// when the container bytes are ready.
///
/// Returning `false` stops the encode. Nothing is written.
pub fn export_for_with(
    book: &Book,
    interleaved_stereo: &[f32],
    sample_rate: u32,
    options: &MovieOptions,
    file: MovieFile,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Vec<u8>, VideoError> {
    match file {
        MovieFile::Mov => {
            export_movie_reporting(book, interleaved_stereo, sample_rate, options, progress)
        }
        MovieFile::Mp4 => mp4::write(book, interleaved_stereo, sample_rate, options, progress),
    }
}

pub(crate) fn check_options(options: &MovieOptions, sample_rate: u32) -> Result<(), VideoError> {
    if !(MIN_SIDE..=MAX_SIDE).contains(&options.width)
        || !(MIN_SIDE..=MAX_SIDE).contains(&options.height)
    {
        return Err(VideoError::Message(format!(
            "picture size must be between {MIN_SIDE} and {MAX_SIDE} pixels"
        )));
    }
    if sample_rate < FPS {
        return Err(VideoError::Message(
            "sample rate is too low for 25 frames per second".into(),
        ));
    }
    Ok(())
}

pub(crate) fn duration_us(book: &Book, pcm_frames: usize, sample_rate: u32) -> i64 {
    let pictured = book.length_us().0.saturating_add(TAIL_US).max(0);
    let audio_us = if sample_rate == 0 || pcm_frames == 0 {
        0
    } else {
        let us = (u128::try_from(pcm_frames).unwrap_or(0)).saturating_mul(1_000_000)
            / u128::from(sample_rate);
        i64::try_from(us).unwrap_or(i64::MAX)
    };
    pictured.max(audio_us).max(1)
}

pub(crate) fn frame_count(duration_us: i64) -> u32 {
    let duration = u128::try_from(duration_us.max(0)).unwrap_or(0);
    let frames = duration
        .saturating_mul(u128::from(FPS))
        .div_ceil(1_000_000)
        .max(1);
    u32::try_from(frames).unwrap_or(u32::MAX)
}

pub(crate) fn samples_for(video_frames: u32, sample_rate: u32) -> Result<usize, VideoError> {
    let samples = u64::from(video_frames) * u64::from(sample_rate) / u64::from(FPS);
    usize::try_from(samples).map_err(|_| VideoError::Message("the movie is too long".into()))
}

pub(crate) fn error_ids(book: &Book) -> HashSet<HoleId> {
    aprint_kernel::check(book)
        .into_iter()
        .flat_map(|issue| issue.holes)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::{
        Book, Constraint, Event, Hole, Mm, ScaleBuilder, TimeUs, TrackDef, TrackIndex,
    };

    fn note_book(length_us: i64, group: &str) -> Book {
        let scale = ScaleBuilder::new("movie")
            .width(Mm(30.0))
            .first_track_axis(Mm(10.0))
            .track_width(Mm(4.0))
            .intertrack(Mm(6.0))
            .speed_mm_s(40.0)
            .tracks(vec![TrackDef::Note {
                midi: 60,
                pipe_stop_group: Some(group.to_string()),
            }])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "movie");
        book.add_hole(Hole {
            track: TrackIndex(0),
            start: TimeUs(0),
            length: TimeUs(length_us),
        })
        .expect("hole");
        book
    }

    fn options(width: u32, height: u32) -> MovieOptions {
        MovieOptions {
            width,
            height,
            layers: MovieLayers {
                ruler: true,
                track_lines: true,
                ..MovieLayers::default()
            },
        }
    }

    fn pixel(frame: &paint::Rgb, x: u32, y: u32) -> [u8; 3] {
        let index = ((y * frame.width + x) * 3) as usize;
        [frame.rgb[index], frame.rgb[index + 1], frame.rgb[index + 2]]
    }

    fn has_pixel(frame: &paint::Rgb, color: [u8; 3]) -> bool {
        frame.rgb.as_chunks::<3>().0.contains(&color)
    }

    fn columns_with(frame: &paint::Rgb, color: [u8; 3]) -> u32 {
        (0..frame.width)
            .filter(|x| (0..frame.height).any(|y| pixel(frame, *x, y) == color))
            .count() as u32
    }

    fn leftmost(frame: &paint::Rgb, color: [u8; 3]) -> Option<u32> {
        for x in 0..frame.width {
            for y in 0..frame.height {
                if pixel(frame, x, y) == color {
                    return Some(x);
                }
            }
        }
        None
    }

    #[test]
    fn frame_count_covers_the_tail() {
        assert_eq!(frame_count(1_000_000), 25);
        assert_eq!(frame_count(3_500_000), 88);
        assert_eq!(frame_count(0), 1);
    }

    #[test]
    fn a_hole_is_ink_and_the_playhead_moves() {
        let book = note_book(2_000_000, "BASSE");
        let start =
            paint::render_frame(&book, 0, &options(200, 80), &HashSet::new()).expect("frame");
        assert!(has_pixel(&start, [28, 28, 28]), "hole ink");
        assert!(has_pixel(&start, [250, 244, 230]), "paper");
        assert_eq!(pixel(&start, 0, 0), [245, 243, 238], "ruler");
        let head = [190, 40, 40];
        assert_eq!(
            columns_with(&start, head),
            2,
            "the playhead is one line, not a copy every third of the width"
        );
        assert_ne!(
            pixel(&start, start.width / 2, 40),
            [214, 210, 202],
            "the paper fills the frame below the ruler"
        );
        let early = leftmost(&start, head).expect("playhead");
        let late = paint::render_frame(&book, 5_000_000, &options(200, 80), &HashSet::new())
            .expect("late");
        let later = leftmost(&late, head).expect("late playhead");
        assert!(later > early, "playhead moved from {early} to {later}");
    }

    #[test]
    fn pipe_stop_color_replaces_the_hole_ink() {
        let book = note_book(500_000, "BASSE");
        let mut plain = options(80, 48);
        plain.layers.pipe_stops = false;
        let mut colored = plain;
        colored.layers.pipe_stops = true;
        let plain = paint::render_frame(&book, 0, &plain, &HashSet::new()).expect("plain");
        let colored = paint::render_frame(&book, 0, &colored, &HashSet::new()).expect("colored");
        assert!(has_pixel(&plain, [28, 28, 28]));
        assert!(has_pixel(&colored, [70, 70, 70]));
        assert!(!has_pixel(&plain, [70, 70, 70]));
    }

    #[test]
    fn registration_paints_a_register_hole_orange() {
        let scale = ScaleBuilder::new("reg")
            .width(Mm(30.0))
            .first_track_axis(Mm(10.0))
            .track_width(Mm(4.0))
            .intertrack(Mm(6.0))
            .speed_mm_s(40.0)
            .tracks(vec![TrackDef::RegisterStart {
                group: "jeu".into(),
                stop: "bourdon".into(),
                length: None,
                delay: None,
            }])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "reg");
        book.add_hole(Hole {
            track: TrackIndex(0),
            start: TimeUs(0),
            length: TimeUs(400_000),
        })
        .expect("hole");
        let mut layers_off = options(80, 48);
        layers_off.layers.registration = false;
        layers_off.layers.pipe_stops = false;
        let mut layers_on = layers_off;
        layers_on.layers.registration = true;
        let off = paint::render_frame(&book, 0, &layers_off, &HashSet::new()).expect("off");
        let on = paint::render_frame(&book, 0, &layers_on, &HashSet::new()).expect("on");
        assert!(has_pixel(&on, [210, 120, 30]));
        assert!(!has_pixel(&off, [210, 120, 30]));
    }

    #[test]
    fn errors_outline_a_short_hole() {
        let scale = ScaleBuilder::new("short")
            .width(Mm(30.0))
            .first_track_axis(Mm(10.0))
            .track_width(Mm(4.0))
            .intertrack(Mm(6.0))
            .speed_mm_s(10.0)
            .constraints(vec![Constraint::MinimumHoleLength(Mm(5.0))])
            .tracks(vec![TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            }])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "short");
        book.add_hole(Hole {
            track: TrackIndex(0),
            start: TimeUs(1_000_000),
            length: TimeUs(1_000),
        })
        .expect("hole");
        let mut show = options(80, 48);
        show.layers.errors = true;
        let errors = error_ids(&book);
        assert!(!errors.is_empty());
        let frame = paint::render_frame(&book, 0, &show, &errors).expect("frame");
        assert!(has_pixel(&frame, [180, 30, 30]));
    }

    #[test]
    fn marker_and_tempo_are_optional() {
        let mut book = note_book(500_000, "CHANT");
        book.add_event(TimeUs(0), Event::Marker { name: "A".into() });
        book.add_event(
            TimeUs(0),
            Event::Tempo {
                crotchet: TimeUs(500_000),
            },
        );
        let mut hidden = options(80, 48);
        hidden.layers.markers = false;
        hidden.layers.tempo = false;
        hidden.layers.ruler = false;
        let mut shown = hidden;
        shown.layers.markers = true;
        let hidden = paint::render_frame(&book, 0, &hidden, &HashSet::new()).expect("hidden");
        let shown = paint::render_frame(&book, 0, &shown, &HashSet::new()).expect("shown");
        assert_eq!(pixel(&hidden, 0, 0), [214, 210, 202]);
        assert!(has_pixel(&shown, [20, 70, 150]));
    }

    #[test]
    fn movie_is_quicktime_with_the_tail_and_padded_silence() {
        let book = note_book(500_000, "BASSE");
        let mut tone = Vec::new();
        for _ in 0..100 {
            tone.extend_from_slice(&[0.5, 0.5]);
        }
        let mut movie_options = options(64, 48);
        movie_options.layers.ruler = false;
        let bytes = export_movie(&book, &tone, 44_100, &movie_options).expect("mov");
        assert_boxes(&bytes);
        let ftyp = find(&bytes, b"ftyp").expect("ftyp");
        assert_eq!(&ftyp[..4], b"qt  ");
        assert!(bytes.windows(4).any(|window| window == b"jpeg"));
        assert!(bytes.windows(4).any(|window| window == b"sowt"));
        let moov = find(&bytes, b"moov").expect("moov");
        let traks = direct(moov)
            .into_iter()
            .filter(|(kind, _)| kind == b"trak")
            .map(|(_, body)| body)
            .collect::<Vec<_>>();
        assert_eq!(traks.len(), 2);
        let video = traks[0];
        let stts = find(video, b"stts").expect("stts");
        let frames = u32::from_be_bytes(stts[8..12].try_into().unwrap());
        assert_eq!(frames, frame_count(500_000 + TAIL_US));
        let audio = traks[1];
        assert!(audio.windows(4).any(|window| window == b"sowt"));
        let stco = find(audio, b"stco").expect("stco");
        let offset = u32::from_be_bytes(stco[8..12].try_into().unwrap()) as usize;
        let stsz = find(audio, b"stsz").expect("stsz");
        let sample_size = u32::from_be_bytes(stsz[4..8].try_into().unwrap()) as usize;
        let sample_count = u32::from_be_bytes(stsz[8..12].try_into().unwrap()) as usize;
        assert_eq!(sample_size, 4);
        let pcm = &bytes[offset..offset + sample_size * sample_count];
        assert_eq!(&pcm[..4], &[0xFF, 0x3F, 0xFF, 0x3F]);
        assert!(pcm[pcm.len() - 64..].iter().all(|byte| *byte == 0));
        let video_co = find(video, b"stco").expect("video stco");
        let first = u32::from_be_bytes(video_co[8..12].try_into().unwrap()) as usize;
        assert_eq!(&bytes[first..first + 2], &[0xFF, 0xD8]);
    }

    #[test]
    fn mp4_is_av1_and_opus_with_the_same_tail() {
        let book = note_book(500_000, "BASSE");
        let mut tone = Vec::new();
        for _ in 0..100 {
            tone.extend_from_slice(&[0.5, 0.5]);
        }
        let mut movie_options = options(32, 24);
        movie_options.layers.ruler = false;
        let bytes = export_mp4(&book, &tone, 44_100, &movie_options).expect("mp4");
        assert_boxes(&bytes);
        let ftyp = find(&bytes, b"ftyp").expect("ftyp");
        assert_eq!(&ftyp[..4], b"isom");
        assert!(bytes.windows(4).any(|window| window == b"av01"));
        assert!(bytes.windows(4).any(|window| window == b"Opus"));
        assert!(bytes.windows(4).any(|window| window == b"av1C"));
        let dops = bytes
            .windows(5)
            .find(|window| &window[..4] == b"dOps")
            .expect("dOps");
        assert_eq!(dops[4], 0, "dOps version is 0");
        let moov = find(&bytes, b"moov").expect("moov");
        let traks = direct(moov)
            .into_iter()
            .filter(|(kind, _)| kind == b"trak")
            .map(|(_, body)| body)
            .collect::<Vec<_>>();
        assert_eq!(traks.len(), 2);
        let video = traks[0];
        let stts = find(video, b"stts").expect("stts");
        let frames = u32::from_be_bytes(stts[8..12].try_into().unwrap());
        assert_eq!(frames, frame_count(500_000 + TAIL_US));
        let stco = find(video, b"stco").expect("video stco");
        let first = u32::from_be_bytes(stco[8..12].try_into().unwrap()) as usize;
        assert_eq!(bytes[first] & 0x80, 0, "first sample is an AV1 obu");
        assert!(video.windows(4).any(|window| window == b"av01"));
        assert!(traks[1].windows(4).any(|window| window == b"Opus"));
    }

    #[test]
    fn an_odd_mp4_picture_is_refused() {
        let book = note_book(100_000, "BASSE");
        let bad = options(17, 16);
        let error = export_mp4(&book, &[], 44_100, &bad).expect_err("even");
        assert!(error.to_string().contains("even"));
    }

    #[test]
    fn a_cancelled_export_stops_before_the_file() {
        let book = note_book(500_000, "BASSE");
        let error = export_for_with(
            &book,
            &[],
            44_100,
            &options(32, 24),
            MovieFile::Mp4,
            &mut |_| false,
        )
        .expect_err("cancel");
        assert!(matches!(error, VideoError::Cancelled));
    }

    #[test]
    fn movie_progress_reaches_the_end() {
        let book = note_book(100_000, "BASSE");
        let mut seen = Vec::new();
        let bytes = export_for_with(
            &book,
            &[],
            44_100,
            &options(16, 16),
            MovieFile::Mov,
            &mut |fraction| {
                seen.push(fraction);
                true
            },
        )
        .expect("mov");
        assert!(!bytes.is_empty());
        assert!(seen.len() > 10, "expected a report per frame");
        let mut previous = 0.0_f32;
        for value in &seen {
            assert!(*value + 1.0e-4 >= previous, "{value} followed {previous}");
            assert!(*value <= 1.0 + 1.0e-4);
            previous = *value;
        }
        assert!(seen.last().copied().unwrap_or(0.0) >= 0.999);
    }

    #[test]
    fn a_tiny_picture_is_refused() {
        let book = note_book(100_000, "BASSE");
        let mut bad = options(8, 8);
        bad.width = 8;
        let error = export_movie(&book, &[], 44_100, &bad).expect_err("size");
        assert!(error.to_string().contains("16"));
    }

    fn assert_boxes(data: &[u8]) {
        fn walk(data: &[u8]) {
            let mut index = 0;
            while index + 8 <= data.len() {
                let size = u32::from_be_bytes(data[index..index + 4].try_into().unwrap()) as usize;
                assert!(size >= 8, "short box at {index}");
                assert!(index + size <= data.len(), "box overruns the file");
                let kind = &data[index + 4..index + 8];
                if matches!(
                    kind,
                    b"moov" | b"trak" | b"mdia" | b"minf" | b"dinf" | b"stbl"
                ) {
                    walk(&data[index + 8..index + size]);
                }
                index += size;
            }
            assert_eq!(index, data.len());
        }
        walk(data);
    }

    fn find<'a>(data: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
        let mut index = 0;
        while index + 8 <= data.len() {
            let size = u32::from_be_bytes(data[index..index + 4].try_into().ok()?) as usize;
            if size < 8 || index + size > data.len() {
                return None;
            }
            let name = &data[index + 4..index + 8];
            let body = &data[index + 8..index + size];
            if name == kind {
                return Some(body);
            }
            if matches!(
                name,
                b"moov" | b"trak" | b"mdia" | b"minf" | b"dinf" | b"stbl"
            ) {
                if let Some(found) = find(body, kind) {
                    return Some(found);
                }
            }
            index += size;
        }
        None
    }

    fn direct(data: &[u8]) -> Vec<([u8; 4], &[u8])> {
        let mut boxes = Vec::new();
        let mut index = 0;
        while index + 8 <= data.len() {
            let size = u32::from_be_bytes(data[index..index + 4].try_into().unwrap()) as usize;
            let mut kind = [0u8; 4];
            kind.copy_from_slice(&data[index + 4..index + 8]);
            boxes.push((kind, &data[index + 8..index + size]));
            index += size;
        }
        boxes
    }
}
