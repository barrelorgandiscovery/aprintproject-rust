//! Suggested edits for checker findings. They plan a change; they do not apply it.

use aprint_kernel::{Book, Constraint, Edit, Hole, HoleId, Issue, IssueKind, Mm, TimeUs};

/// Shorten `id` so it no longer shares time with another hole on the same track.
///
/// Endpoint contact counts as an overlap, so the trimmed hole stops one
/// microsecond before the neighbour, or starts one microsecond after it.
/// `None` when the hole would vanish or fall below the scale minimum.
pub fn trim_overlap(book: &Book, id: HoleId) -> Option<Edit> {
    let hole = *book.hole(id)?;
    let (start, length) = trimmed_span(book, id, hole)?;
    if start == hole.start.0 && length == hole.length.0 {
        return None;
    }
    if below_minimum(book, length) {
        return None;
    }
    Some(Edit::ReplaceHoles {
        holes: vec![(
            id,
            hole,
            Hole::new(hole.track, TimeUs(start), TimeUs(length)),
        )],
    })
}

/// Shorten every overlapping hole, track by track, keeping the earlier start.
///
/// A hole that would vanish is removed. Returns `None` when nothing overlaps.
pub fn trim_all_overlaps(book: &Book) -> Option<Edit> {
    let mut replacements = Vec::new();
    let mut removals = Vec::new();
    let track_count = book.scale().tracks().len();
    for index in 0..track_count {
        let Ok(index) = u16::try_from(index) else {
            continue;
        };
        let track = aprint_kernel::TrackIndex(index);
        let mut kept_end: Option<i64> = None;
        for (id, hole) in book.holes_on_track(track) {
            let start = hole.start.0;
            let end = hole.start.0.saturating_add(hole.length.0);
            let Some(prev_end) = kept_end else {
                kept_end = Some(end);
                continue;
            };
            if start > prev_end {
                kept_end = Some(end);
                continue;
            }
            let next_start = prev_end.saturating_add(1);
            if end < next_start {
                removals.push((id, hole));
                continue;
            }
            let length = end.saturating_sub(next_start);
            replacements.push((
                id,
                hole,
                Hole::new(hole.track, TimeUs(next_start), TimeUs(length)),
            ));
            kept_end = Some(end);
        }
    }
    match (replacements.is_empty(), removals.is_empty()) {
        (true, true) => None,
        (true, false) => Some(Edit::RemoveHoles { holes: removals }),
        (false, true) => Some(Edit::ReplaceHoles {
            holes: replacements,
        }),
        (false, false) => Some(Edit::Batch {
            edits: vec![
                Edit::ReplaceHoles {
                    holes: replacements,
                },
                Edit::RemoveHoles { holes: removals },
            ],
        }),
    }
}

/// Lengthen a short hole up to the scale minimum, without covering the next hole.
pub fn lengthen_hole(book: &Book, id: HoleId) -> Option<Edit> {
    let hole = *book.hole(id)?;
    if minimum_hole_mm(book).is_none() || !below_minimum(book, hole.length.0) {
        return None;
    }
    let mut length = hole.length.0.max(1);
    while below_minimum(book, length) {
        length = length.saturating_add(1);
        if length > hole.length.0.saturating_add(10_000_000) {
            return None;
        }
    }
    let end_limit = next_start_after(book, hole).map(|start| start.saturating_sub(1));
    if let Some(limit) = end_limit {
        let max_length = limit.saturating_sub(hole.start.0);
        if max_length < length {
            return None;
        }
    }
    if length <= hole.length.0 {
        return None;
    }
    Some(Edit::ReplaceHoles {
        holes: vec![(id, hole, Hole::new(hole.track, hole.start, TimeUs(length)))],
    })
}

/// Shorten the first hole of a short gap so the next hole starts far enough.
pub fn widen_gap(book: &Book, issue: &Issue) -> Option<Edit> {
    if issue.kind != IssueKind::InterleaveTooShort {
        return None;
    }
    let first_id = *issue.holes.first()?;
    let second_id = *issue.holes.get(1)?;
    let first = *book.hole(first_id)?;
    let second = *book.hole(second_id)?;
    let gap = minimum_gap_us(book)?;
    // Checker looks from end+1 across a window shortened by 1%. Leave that window clear.
    let latest_end = second.start.0.saturating_sub(gap).saturating_sub(2);
    if latest_end < first.start.0 {
        return None;
    }
    let length = latest_end.saturating_sub(first.start.0);
    if length <= 0 || length >= first.length.0 || below_minimum(book, length) {
        return None;
    }
    Some(Edit::ReplaceHoles {
        holes: vec![(
            first_id,
            first,
            Hole::new(first.track, first.start, TimeUs(length)),
        )],
    })
}

fn trimmed_span(book: &Book, id: HoleId, hole: Hole) -> Option<(i64, i64)> {
    let mut start = hole.start.0;
    let mut end = hole.start.0.saturating_add(hole.length.0);
    let hits = book.holes_intersecting(hole.track, hole.start, hole.length);
    let mut changed = false;
    for other_id in hits {
        if other_id == id {
            continue;
        }
        let other = *book.hole(other_id)?;
        let other_start = other.start.0;
        let other_end = other.start.0.saturating_add(other.length.0);
        if other_start <= hole.start.0 {
            let next = other_end.saturating_add(1);
            if next > start {
                start = next;
                changed = true;
            }
        } else if other_start <= end {
            let prev = other_start.saturating_sub(1);
            if prev < end {
                end = prev;
                changed = true;
            }
        }
    }
    if !changed || end < start {
        return None;
    }
    Some((start, end.saturating_sub(start)))
}

fn next_start_after(book: &Book, hole: Hole) -> Option<i64> {
    book.holes_on_track(hole.track)
        .into_iter()
        .filter(|(_, other)| other.start.0 > hole.start.0)
        .map(|(_, other)| other.start.0)
        .min()
}

fn below_minimum(book: &Book, length_us: i64) -> bool {
    let Some(minimum) = minimum_hole_mm(book) else {
        return length_us <= 0;
    };
    book.scale().time_to_mm(TimeUs(length_us)) < minimum
}

fn minimum_hole_mm(book: &Book) -> Option<Mm> {
    book.scale()
        .constraints()
        .iter()
        .find_map(|constraint| match constraint {
            Constraint::MinimumHoleLength(mm) => Some(*mm),
            Constraint::MinimumInterHoleLength(_) => None,
        })
}

fn minimum_gap_us(book: &Book) -> Option<i64> {
    book.scale()
        .constraints()
        .iter()
        .find_map(|constraint| match constraint {
            Constraint::MinimumInterHoleLength(mm) => Some(book.scale().mm_to_time(*mm).0.max(1)),
            Constraint::MinimumHoleLength(_) => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::{check, Hole, ScaleBuilder, TrackDef, TrackIndex};

    fn scale(constraints: Vec<Constraint>) -> aprint_kernel::Scale {
        ScaleBuilder::new("Jazz")
            .width(Mm(120.0))
            .first_track_axis(Mm(6.0))
            .track_width(Mm(2.5))
            .intertrack(Mm(3.0))
            .speed_mm_s(45.5)
            .tracks(vec![TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            }])
            .constraints(constraints)
            .build()
            .expect("scale")
    }

    #[test]
    fn trim_stops_one_microsecond_before_the_next_hole() {
        let mut book = Book::new(scale(Vec::new()), "overlap");
        let first = book
            .add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(1_000)))
            .unwrap();
        book.add_hole(Hole::new(TrackIndex(0), TimeUs(800), TimeUs(400)))
            .unwrap();
        let edit = trim_overlap(&book, first).expect("trim");
        edit.apply(&mut book).unwrap();
        let hole = book.hole(first).copied().expect("kept");
        assert_eq!(hole.length, TimeUs(799));
        assert!(check(&book)
            .iter()
            .all(|issue| issue.kind != IssueKind::OverlappingHole));
    }

    #[test]
    fn lengthen_reaches_the_scale_minimum() {
        let mut book = Book::new(scale(vec![Constraint::MinimumHoleLength(Mm(4.0))]), "short");
        let id = book
            .add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(1_000)))
            .unwrap();
        let edit = lengthen_hole(&book, id).expect("lengthen");
        edit.apply(&mut book).unwrap();
        let hole = book.hole(id).copied().expect("kept");
        assert!(book.scale().time_to_mm(hole.length) >= Mm(4.0));
    }
}
