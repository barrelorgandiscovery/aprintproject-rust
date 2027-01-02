//! Book playback for APrint.
//!
//! [`render_wav`] writes a headless stereo WAV. [`render_ogg`] encodes that
//! performance as Vorbis. [`AudioPlayer`] pre-renders the same buffer and plays
//! it. On the desktop a thread pulls from that buffer.
//! In the browser the Web Audio API plays it. Play-at-time holds the notes
//! open at one instant; the callback reads that set and does not read the book.

mod audition;
mod bank;
mod drums;
mod error;
mod ogg;
#[cfg(not(target_arch = "wasm32"))]
mod player;
#[cfg(target_arch = "wasm32")]
mod player_web;
#[cfg(not(target_arch = "wasm32"))]
mod prepare;
mod preview;
mod registration;
mod render;
mod synth;
mod tuning;
mod wav;

pub use audition::notes_at;
pub use audition::AuditionNote;
pub use bank::{soundbank, WavZone};
pub use error::PlayError;
pub use ogg::{render_ogg, render_ogg_with};
#[cfg(not(target_arch = "wasm32"))]
pub use player::AudioPlayer;
#[cfg(target_arch = "wasm32")]
pub use player_web::AudioPlayer;
#[cfg(not(target_arch = "wasm32"))]
pub use prepare::{Preparation, PreparedAudio};
pub use preview::{open_stops, preview_book, PreviewPlan, MAX_PREVIEW_US};
pub use registration::PresetMap;
pub use render::performance_end;
pub use tuning::{sample_pitch, SamplePitch, FAR_CENTS, NEAR_CENTS};
pub use wav::{render_pcm, render_pcm_with, render_wav, render_wav_with};

/// Stereo sample rate used by [`render_wav`] and [`AudioPlayer`].
pub const SAMPLE_RATE: u32 = render::SAMPLE_RATE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{render_interleaved, RENDER_BLOCK};
    use aprint_kernel::{Book, Hole, Mm, ScaleBuilder, TimeUs, TrackDef, TrackIndex};
    use std::io::Cursor;

    fn scale_with(tracks: Vec<TrackDef>) -> aprint_kernel::Scale {
        ScaleBuilder::new("playback")
            .width(Mm(100.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(40.0)
            .tracks(tracks)
            .build()
            .expect("scale")
    }

    fn book_with_hole(tracks: Vec<TrackDef>, length_us: i64) -> Book {
        let mut book = Book::new(scale_with(tracks), "one note");
        book.add_hole(Hole {
            track: TrackIndex(0),
            start: TimeUs(0),
            length: TimeUs(length_us),
        })
        .expect("hole");
        book
    }

    fn note_book() -> Book {
        book_with_hole(
            vec![TrackDef::Note {
                midi: 69,
                pipe_stop_group: None,
            }],
            500_000,
        )
    }

    fn wav_stats(bytes: &[u8]) -> (f64, i32) {
        let mut reader = hound::WavReader::new(Cursor::new(bytes)).expect("wav");
        let spec = reader.spec();
        assert_eq!(spec.sample_rate, SAMPLE_RATE);
        assert_eq!(spec.channels, 2);
        assert_eq!(spec.bits_per_sample, 16);
        assert_eq!(spec.sample_format, hound::SampleFormat::Int);
        let frames = reader.duration();
        let duration_us = f64::from(frames) * 1_000_000.0 / f64::from(spec.sample_rate);
        let peak = reader
            .samples::<i16>()
            .map(|sample| i32::from(sample.expect("sample")).abs())
            .max()
            .unwrap_or(0);
        (duration_us, peak)
    }

    #[test]
    fn one_note_wav_covers_the_hole_and_is_audible() {
        let book = note_book();
        assert_eq!(book.length_us(), TimeUs(500_000));
        let bytes = render_wav(&book, None).expect("wav");
        let (duration_us, peak) = wav_stats(&bytes);
        let hole_end = 500_000.0;
        let one_buffer = RENDER_BLOCK as f64 * 1_000_000.0 / f64::from(SAMPLE_RATE);
        assert!(
            duration_us + 1.0 >= hole_end,
            "wav duration {duration_us} is shorter than the hole end {hole_end}"
        );
        assert!(
            duration_us - hole_end <= one_buffer + 1.0,
            "wav duration {duration_us} is more than one buffer ({one_buffer} µs) past {hole_end}"
        );
        assert!(peak > 0, "expected a non-silent sine");
    }

    #[test]
    fn percussion_without_a_font_is_a_general_midi_drum() {
        let kick = book_with_hole(
            vec![TrackDef::Percussion {
                midi: 36,
                delay: None,
                length: None,
            }],
            200_000,
        );
        let triangle = book_with_hole(
            vec![TrackDef::Percussion {
                midi: 81,
                delay: None,
                length: None,
            }],
            200_000,
        );
        let kick_wav = render_wav(&kick, None).expect("kick");
        let triangle_wav = render_wav(&triangle, None).expect("triangle");
        let (_duration, peak) = wav_stats(&kick_wav);
        assert!(peak > 0);
        assert_ne!(kick_wav, triangle_wav);
    }

    /// First moment above a tenth of the peak, in microseconds.
    fn attack_us(pcm: &[f32]) -> i64 {
        let peak = pcm
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        assert!(peak > 0.01, "expected a stroke, peak {peak}");
        let index = pcm
            .iter()
            .position(|sample| sample.abs() > peak * 0.1)
            .expect("attack");
        (index / 2) as i64 * 1_000_000 / i64::from(SAMPLE_RATE)
    }

    #[test]
    fn a_percussion_strikes_after_the_delay_of_its_track() {
        // 4 mm at 40 mm/s is 100 ms, the length of the hole: the stroke is
        // heard when the hole ends, after the last hole of the book.
        let drum = |delay| {
            book_with_hole(
                vec![TrackDef::Percussion {
                    midi: 38,
                    delay,
                    length: None,
                }],
                100_000,
            )
        };
        let prompt = drum(None);
        let delayed = drum(Some(Mm(4.0)));
        assert_eq!(performance_end(&prompt), TimeUs(100_000));
        assert_eq!(performance_end(&delayed), TimeUs(200_000));
        for font in [None, Some(crate::drums::GM_DRUMS)] {
            let render = |book| render_interleaved(book, font, TimeUs(0)).expect("render");
            let shift = attack_us(&render(&delayed)) - attack_us(&render(&prompt));
            assert!(
                (shift - 100_000).abs() < 3_000,
                "stroke moved by {shift} µs"
            );
        }
    }

    #[test]
    fn register_and_silent_tracks_are_silent() {
        for tracks in [
            vec![TrackDef::Silent],
            vec![TrackDef::RegisterStart {
                group: "jeu".into(),
                stop: "bourdon".into(),
                length: None,
                delay: None,
            }],
            vec![TrackDef::RegisterReset {
                group: "jeu".into(),
                length: None,
                delay: None,
            }],
        ] {
            let book = book_with_hole(tracks, 100_000);
            let (duration_us, peak) = wav_stats(&render_wav(&book, None).expect("wav"));
            assert_eq!(peak, 0);
            assert!(duration_us + 1.0 >= 100_000.0);
        }
    }

    #[test]
    fn invalid_soundfont_is_rejected() {
        let book = note_book();
        let error = render_wav(&book, Some(b"not a soundfont")).expect_err("font");
        assert!(!error.to_string().is_empty());
    }

    #[test]
    fn render_from_mid_hole_is_shorter_and_still_audible() {
        let book = note_book();
        let full = render_interleaved(&book, None, TimeUs(0)).expect("full");
        let tail = render_interleaved(&book, None, TimeUs(250_000)).expect("tail");
        assert!(tail.len() < full.len());
        assert!(tail.iter().any(|sample| sample.abs() > 0.0));
        let none = render_interleaved(&book, None, TimeUs(500_000)).expect("end");
        assert!(none.is_empty());
    }

    #[test]
    fn idle_player_reports_zero_and_stop_is_safe() {
        let mut player = AudioPlayer::new();
        assert_eq!(player.position(), TimeUs(0));
        player.stop();
        assert_eq!(player.position(), TimeUs(0));
    }

    #[test]
    fn one_note_ogg_is_vorbis_and_audible() {
        let bytes = render_ogg(&note_book(), None).expect("ogg");
        assert_eq!(&bytes[..4], b"OggS");
        assert!(
            bytes.windows(7).any(|window| window == b"\x01vorbis"),
            "missing Vorbis identification header"
        );
        let mut reader = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(bytes))
            .expect("decode ogg");
        assert_eq!(reader.ident_hdr.audio_channels, 2);
        assert_eq!(reader.ident_hdr.audio_sample_rate, SAMPLE_RATE);
        let mut peak = 0i32;
        while let Some(packet) = reader.read_dec_packet_itl().expect("packet") {
            for sample in packet {
                peak = peak.max(i32::from(sample).abs());
            }
        }
        assert!(peak > 100, "expected a decoded note, peak was {peak}");
    }

    #[test]
    fn wav_progress_advances_to_the_end() {
        let mut seen = Vec::new();
        let bytes = render_wav_with(&note_book(), None, &mut |fraction| {
            seen.push(fraction);
            true
        })
        .expect("wav");
        assert!(!bytes.is_empty());
        assert!(
            seen.len() > 2,
            "expected the render to report along the way"
        );
        assert_monotonic(&seen);
        assert!(seen.last().copied().unwrap_or(0.0) >= 0.999);
    }

    #[test]
    fn fallback_drum_pass_moves_the_progress() {
        let book = book_with_hole(
            vec![TrackDef::Percussion {
                midi: 36,
                delay: None,
                length: None,
            }],
            200_000,
        );
        let font = fluidsynth_rs::builtin_sine_font();
        let mut seen = Vec::new();
        render_pcm_with(&book, Some(&font), &mut |fraction| {
            seen.push(fraction);
            true
        })
        .expect("pcm");
        assert_monotonic(&seen);
        // Two passes over the same blocks: half of the reports fall after 0.5.
        let late = seen.iter().filter(|value| **value > 0.5).count();
        assert!(late * 3 > seen.len(), "{late} of {}", seen.len());
    }

    #[test]
    fn a_cancelled_render_stops() {
        let error = render_pcm_with(&note_book(), None, &mut |_| false).expect_err("cancel");
        assert!(matches!(error, PlayError::Cancelled));
    }

    #[test]
    fn ogg_progress_advances_to_the_end() {
        let book = book_with_hole(
            vec![TrackDef::Note {
                midi: 69,
                pipe_stop_group: None,
            }],
            1_500_000,
        );
        let mut seen = Vec::new();
        let bytes = render_ogg_with(&book, None, &mut |fraction| {
            seen.push(fraction);
            true
        })
        .expect("ogg");
        assert_eq!(&bytes[..4], b"OggS");
        assert!(seen
            .iter()
            .any(|fraction| *fraction > 0.7 && *fraction < 1.0));
        assert_monotonic(&seen);
        assert!(seen.last().copied().unwrap_or(0.0) >= 0.999);
    }

    fn assert_monotonic(seen: &[f32]) {
        let mut previous = 0.0_f32;
        for value in seen {
            assert!(*value + 1.0e-4 >= previous, "{value} followed {previous}");
            assert!(*value <= 1.0 + 1.0e-4);
            previous = *value;
        }
    }
}
