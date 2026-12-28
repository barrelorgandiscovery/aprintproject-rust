//! A short book that lets someone hear holes before they are written.
//!
//! The preview is a new [`Book`] on the same scale. The open book is only read.

use aprint_kernel::{Book, Hole, TimeUs, TrackDef, TrackIndex};

use crate::registration::{delay_us, Registration};

/// Longest preview. An idea is a few bars; the whole book has Play.
pub const MAX_PREVIEW_US: i64 = 30_000_000;

/// A register hole of this length, placed before the first note.
const STOP_HOLE_US: i64 = 50_000;

/// Silence between the last register command and the first note.
const LEAD_US: i64 = 100_000;

/// What the preview plays.
#[derive(Clone, Debug, Default)]
pub struct PreviewPlan {
    /// Holes to hear, at the times they would have in the book.
    pub holes: Vec<Hole>,
    /// Also play the holes of the book over the same span.
    pub with_book: bool,
    /// Pipe stops to open first, as `(group, stop)`.
    pub stops: Vec<(String, String)>,
}

/// Pipe stops open in `book` just after `at`, as `(group, stop)`.
pub fn open_stops(book: &Book, at: TimeUs) -> Vec<(String, String)> {
    Registration::parse(book)
        .stops_before(at.0.saturating_add(1))
        .iter()
        .cloned()
        .collect()
}

/// Builds the book to play. It starts at zero, with the stops opened first.
pub fn preview_book(book: &Book, plan: &PreviewPlan) -> Result<Book, String> {
    let scale = book.scale();
    let start = plan.holes.iter().map(|hole| hole.start.0).min();
    let end = plan.holes.iter().map(hole_end).max();
    let (Some(start), Some(end)) = (start, end) else {
        return Err("the preview has no hole".into());
    };
    if end.saturating_sub(start) > MAX_PREVIEW_US {
        return Err(format!(
            "the preview lasts {} s and the limit is {} s",
            (end - start) / 1_000_000,
            MAX_PREVIEW_US / 1_000_000
        ));
    }
    let mut preview = Book::new(scale.clone(), "preview");
    let mut lead = LEAD_US;
    for (group, stop) in &plan.stops {
        let found = scale
            .tracks()
            .iter()
            .enumerate()
            .find_map(|(index, track)| {
                let TrackDef::RegisterStart {
                    group: track_group,
                    stop: track_stop,
                    delay,
                    ..
                } = track
                else {
                    return None;
                };
                (track_group.eq_ignore_ascii_case(group) && track_stop.eq_ignore_ascii_case(stop))
                    .then_some((index, *delay))
            });
        let Some((index, delay)) = found else {
            return Err(format!("no register track opens {group} {stop}"));
        };
        let track = TrackIndex(u16::try_from(index).map_err(|err| err.to_string())?);
        preview
            .add_hole(Hole::new(track, TimeUs(0), TimeUs(STOP_HOLE_US)))
            .map_err(|err| err.to_string())?;
        lead = lead.max(LEAD_US.saturating_add(delay_us(scale, delay)));
    }
    let shift = lead - start;
    for hole in &plan.holes {
        add_shifted(&mut preview, *hole, shift)?;
    }
    if plan.with_book {
        for (_, hole) in book.holes() {
            let from = hole.start.0.max(start);
            let to = hole_end(&hole).min(end);
            if from < to {
                let cut = Hole::new(hole.track, TimeUs(from), TimeUs(to - from));
                add_shifted(&mut preview, cut, shift)?;
            }
        }
    }
    Ok(preview)
}

fn hole_end(hole: &Hole) -> i64 {
    hole.start.0.saturating_add(hole.length.0)
}

fn add_shifted(preview: &mut Book, hole: Hole, shift: i64) -> Result<(), String> {
    let start = TimeUs(hole.start.0.saturating_add(shift));
    preview
        .add_hole(Hole::new(hole.track, start, hole.length))
        .map(|_| ())
        .map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::{Mm, PipeStop, PipeStopGroup, ScaleBuilder};

    /// Track 0 is a note, track 1 opens its stop after 6 mm, track 2 resets.
    fn organ() -> Book {
        let scale = ScaleBuilder::new("organ")
            .width(Mm(100.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(60.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 72,
                    pipe_stop_group: Some("CHANT".into()),
                },
                TrackDef::RegisterStart {
                    group: "CHANT".into(),
                    stop: "FLUTE".into(),
                    length: None,
                    delay: Some(Mm(6.0)),
                },
                TrackDef::RegisterReset {
                    group: "CHANT".into(),
                    length: None,
                    delay: None,
                },
            ])
            .pipe_stops(vec![PipeStopGroup {
                name: "CHANT".into(),
                stops: vec![PipeStop {
                    name: "FLUTE".into(),
                    register_controlled: true,
                }],
            }])
            .build()
            .expect("scale");
        Book::new(scale, "tune")
    }

    fn hole(track: u16, start: i64, length: i64) -> Hole {
        Hole::new(TrackIndex(track), TimeUs(start), TimeUs(length))
    }

    #[test]
    fn the_stop_is_open_before_the_first_note() {
        let book = organ();
        let plan = PreviewPlan {
            holes: vec![hole(0, 40_000_000, 500_000)],
            stops: vec![("chant".into(), "flute".into())],
            ..PreviewPlan::default()
        };
        let preview = preview_book(&book, &plan).expect("preview");
        let note = preview.holes_on_track(TrackIndex(0))[0].1;
        assert_eq!(note.start, TimeUs(200_000));
        assert_eq!(
            open_stops(&preview, note.start),
            [("CHANT".to_string(), "FLUTE".to_string())]
        );
        assert_eq!(book.hole_count(), 0);
    }

    #[test]
    fn the_book_is_cut_to_the_span() {
        let mut book = organ();
        book.add_hole(hole(0, 0, 1_500_000)).expect("hole");
        book.add_hole(hole(0, 9_000_000, 500_000)).expect("hole");
        let plan = PreviewPlan {
            holes: vec![hole(0, 1_000_000, 1_000_000)],
            with_book: true,
            ..PreviewPlan::default()
        };
        let preview = preview_book(&book, &plan).expect("preview");
        assert_eq!(preview.hole_count(), 2);
        assert_eq!(preview.length_us(), TimeUs(LEAD_US + 1_000_000));
    }

    #[test]
    fn a_long_or_empty_preview_is_refused() {
        let book = organ();
        assert!(preview_book(&book, &PreviewPlan::default()).is_err());
        let long = PreviewPlan {
            holes: vec![hole(0, 0, MAX_PREVIEW_US + 1)],
            ..PreviewPlan::default()
        };
        assert!(preview_book(&book, &long).unwrap_err().contains("30 s"));
        let unknown = PreviewPlan {
            holes: vec![hole(0, 0, 1_000)],
            stops: vec![("CHANT".into(), "VIOLONS".into())],
            ..PreviewPlan::default()
        };
        assert!(preview_book(&book, &unknown)
            .unwrap_err()
            .contains("VIOLONS"));
    }
}
