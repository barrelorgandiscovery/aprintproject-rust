//! Renders a book on a worker thread, so a window stays responsive meanwhile.

use crate::error::PlayError;
use crate::render::render_reported;
use aprint_kernel::{Book, TimeUs};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread;

/// Audio rendered ahead of playback. [`crate::AudioPlayer::play_prepared`] plays it.
pub struct PreparedAudio {
    pub(crate) pcm: Vec<f32>,
    pub(crate) from_us: i64,
}

/// A render running on its own thread. Dropping it cancels that render.
pub struct Preparation {
    cancel: Arc<AtomicBool>,
    /// Bits of the fraction done, as `f32`.
    progress: Arc<AtomicU32>,
    done: Receiver<Result<PreparedAudio, PlayError>>,
}

impl Preparation {
    /// Starts rendering `book` from `from` and returns at once.
    ///
    /// No output device is opened here.
    pub fn start(book: Book, soundfont: Option<Vec<u8>>, from: TimeUs) -> Result<Self, PlayError> {
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU32::new(0.0_f32.to_bits()));
        let (tx, done) = mpsc::channel();
        let stop = Arc::clone(&cancel);
        let slot = Arc::clone(&progress);
        thread::Builder::new()
            .name("prepare-audio".into())
            .spawn(move || {
                let result = render_reported(&book, soundfont.as_deref(), from, &mut |fraction| {
                    slot.store(fraction.to_bits(), Ordering::Relaxed);
                    !stop.load(Ordering::Relaxed)
                })
                .map(|pcm| PreparedAudio {
                    pcm,
                    from_us: from.0.max(0),
                });
                // The receiver is gone when the preparation was cancelled.
                let _ = tx.send(result);
            })
            .map_err(|err| PlayError::Synthesizer(err.to_string()))?;
        Ok(Self {
            cancel,
            progress,
            done,
        })
    }

    /// Share of the render done, from 0 to 1.
    pub fn progress(&self) -> f32 {
        f32::from_bits(self.progress.load(Ordering::Relaxed)).clamp(0.0, 1.0)
    }

    /// The outcome once the render has ended. Never waits.
    pub fn poll(&self) -> Option<Result<PreparedAudio, PlayError>> {
        match self.done.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(PlayError::Synthesizer(
                "audio preparation stopped unexpectedly".into(),
            ))),
        }
    }
}

impl Drop for Preparation {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::render_interleaved;
    use aprint_kernel::{Hole, Mm, ScaleBuilder, TrackDef, TrackIndex};
    use std::time::{Duration, Instant};

    fn book(length_us: i64) -> Book {
        let scale = ScaleBuilder::new("prepare")
            .width(Mm(100.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(40.0)
            .tracks(vec![TrackDef::Note {
                midi: 69,
                pipe_stop_group: None,
            }])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "one note");
        book.add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(length_us)))
            .expect("hole");
        book
    }

    fn wait(job: &Preparation) -> Result<PreparedAudio, PlayError> {
        let started = Instant::now();
        loop {
            if let Some(result) = job.poll() {
                return result;
            }
            assert!(started.elapsed() < Duration::from_secs(20));
            thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn prepared_audio_matches_the_direct_render() {
        let book = book(300_000);
        let from = TimeUs(100_000);
        let job = Preparation::start(book.clone(), None, from).expect("start");
        let audio = wait(&job).expect("audio");
        assert_eq!(audio.from_us, 100_000);
        assert_eq!(
            audio.pcm,
            render_interleaved(&book, None, from).expect("direct")
        );
        assert_eq!(job.progress(), 1.0);
    }

    #[test]
    fn a_bad_soundfont_is_reported_by_poll() {
        let job =
            Preparation::start(book(100_000), Some(b"no font".to_vec()), TimeUs(0)).expect("start");
        assert!(matches!(wait(&job), Err(PlayError::SoundFont(_))));
    }

    #[test]
    fn dropping_a_preparation_cancels_it() {
        let job = Preparation::start(book(60_000_000), None, TimeUs(0)).expect("start");
        assert!(job.poll().is_none());
        let cancel = Arc::clone(&job.cancel);
        drop(job);
        assert!(cancel.load(Ordering::Relaxed));
        // The worker lets go of its flag when it ends.
        let started = Instant::now();
        while Arc::strong_count(&cancel) > 1 {
            assert!(started.elapsed() < Duration::from_secs(20));
            thread::sleep(Duration::from_millis(2));
        }
    }
}
