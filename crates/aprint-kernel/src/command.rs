//! Edits the undo stack can apply and revert, plus transpose and merge.

use std::collections::HashSet;

use crate::book::{intersects, Book, BookError, Hole, HoleId};
use crate::midi::MidiCode;
use crate::scale::TrackDef;
use crate::units::{TimeUs, TrackIndex};

/// A reversible change to the holes of a book.
///
/// [`Edit::Batch`] is an ordered combination. `apply` runs the steps in order
/// and `revert` runs them in reverse, which is how merge records a replace
/// together with the removals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    AddHoles {
        holes: Vec<(HoleId, Hole)>,
    },
    RemoveHoles {
        holes: Vec<(HoleId, Hole)>,
    },
    /// `(id, old, new)`.
    ReplaceHoles {
        holes: Vec<(HoleId, Hole, Hole)>,
    },
    /// Several edits. Merge uses this when one hole grows and others disappear.
    Batch {
        edits: Vec<Edit>,
    },
}

impl Edit {
    pub fn apply(&self, book: &mut Book) -> Result<(), BookError> {
        match self {
            Edit::AddHoles { holes } => apply_add(book, holes),
            Edit::RemoveHoles { holes } => apply_remove(book, holes),
            Edit::ReplaceHoles { holes } => apply_replace(book, holes),
            Edit::Batch { edits } => {
                for edit in edits {
                    edit.apply(book)?;
                }
                Ok(())
            }
        }
    }

    pub fn revert(&self, book: &mut Book) -> Result<(), BookError> {
        match self {
            Edit::AddHoles { holes } => revert_add(book, holes),
            Edit::RemoveHoles { holes } => revert_remove(book, holes),
            Edit::ReplaceHoles { holes } => revert_replace(book, holes),
            Edit::Batch { edits } => {
                for edit in edits.iter().rev() {
                    edit.revert(book)?;
                }
                Ok(())
            }
        }
    }
}

fn apply_add(book: &mut Book, holes: &[(HoleId, Hole)]) -> Result<(), BookError> {
    let mut seen = HashSet::new();
    for (id, hole) in holes {
        if !seen.insert(*id) || book.hole(*id).is_some() {
            return Err(BookError::DuplicateHole(*id));
        }
        book.ensure_track(hole.track)?;
    }
    for (id, hole) in holes {
        book.insert_with_id(*id, *hole)?;
    }
    Ok(())
}

fn revert_add(book: &mut Book, holes: &[(HoleId, Hole)]) -> Result<(), BookError> {
    for (id, _) in holes {
        if book.hole(*id).is_none() {
            return Err(BookError::UnknownHole(*id));
        }
    }
    for (id, _) in holes.iter().rev() {
        book.remove_hole(*id)?;
    }
    Ok(())
}

fn apply_remove(book: &mut Book, holes: &[(HoleId, Hole)]) -> Result<(), BookError> {
    for (id, hole) in holes {
        match book.hole(*id) {
            Some(current) if current == hole => {}
            Some(_) => return Err(BookError::HoleMismatch(*id)),
            None => return Err(BookError::UnknownHole(*id)),
        }
    }
    for (id, _) in holes {
        book.remove_hole(*id)?;
    }
    Ok(())
}

fn revert_remove(book: &mut Book, holes: &[(HoleId, Hole)]) -> Result<(), BookError> {
    for (id, hole) in holes {
        book.ensure_track(hole.track)?;
        if book.hole(*id).is_some() {
            return Err(BookError::DuplicateHole(*id));
        }
    }
    for (id, hole) in holes.iter().rev() {
        book.insert_with_id(*id, *hole)?;
    }
    Ok(())
}

fn apply_replace(book: &mut Book, holes: &[(HoleId, Hole, Hole)]) -> Result<(), BookError> {
    let mut seen = HashSet::new();
    for (id, old, new) in holes {
        if !seen.insert(*id) {
            return Err(BookError::DuplicateHole(*id));
        }
        book.ensure_track(new.track)?;
        match book.hole(*id) {
            Some(current) if current == old => {}
            Some(_) => return Err(BookError::HoleMismatch(*id)),
            None => return Err(BookError::UnknownHole(*id)),
        }
    }
    for (id, _, new) in holes {
        book.replace_hole(*id, *new)?;
    }
    Ok(())
}

fn revert_replace(book: &mut Book, holes: &[(HoleId, Hole, Hole)]) -> Result<(), BookError> {
    for (id, _, new) in holes {
        match book.hole(*id) {
            Some(current) if current == new => {}
            Some(_) => return Err(BookError::HoleMismatch(*id)),
            None => return Err(BookError::UnknownHole(*id)),
        }
    }
    for (id, old, _) in holes.iter().rev() {
        book.replace_hole(*id, *old)?;
    }
    Ok(())
}

/// Move note-track holes by semitones onto another note track with that MIDI note.
/// Returns hole ids that had no destination and were left in place.
pub fn transpose_semitones(book: &mut Book, semitones: i32) -> Vec<HoleId> {
    let note_tracks: Vec<(TrackIndex, MidiCode)> = book
        .scale()
        .tracks()
        .iter()
        .enumerate()
        .filter_map(|(index, def)| {
            let TrackDef::Note { midi, .. } = def else {
                return None;
            };
            let Ok(index) = u16::try_from(index) else {
                return None;
            };
            Some((TrackIndex(index), *midi))
        })
        .collect();

    let snapshot = book.holes();
    let mut stuck = Vec::new();
    for (id, hole) in snapshot {
        let midi = match book.scale().tracks().get(hole.track.0 as usize) {
            Some(TrackDef::Note { midi, .. }) => *midi,
            _ => continue,
        };
        let target = i32::from(midi) + semitones;
        if i32::from(midi) == target {
            continue;
        }
        let dest = note_tracks
            .iter()
            .find(|(_, note)| i32::from(*note) == target)
            .map(|(index, _)| *index);
        match dest {
            Some(dest) if dest != hole.track => {
                let moved = Hole {
                    track: dest,
                    ..hole
                };
                if book.replace_hole(id, moved).is_err() {
                    stuck.push(id);
                }
            }
            Some(_) => {}
            None => stuck.push(id),
        }
    }
    stuck
}

/// Add `hole`, merging it with every hole it overlaps on the same track.
/// Returns the edit that was applied.
pub fn add_merged(book: &mut Book, hole: Hole) -> Result<Edit, BookError> {
    book.ensure_track(hole.track)?;
    if hole.length.0 <= 0 {
        return Ok(Edit::RemoveHoles { holes: Vec::new() });
    }
    let ids = book.holes_intersecting(hole.track, hole.start, hole.length);
    let existing: Vec<(HoleId, Hole)> = ids
        .into_iter()
        .filter_map(|id| book.hole(id).copied().map(|found| (id, found)))
        .collect();
    let union = union_span(
        hole.track,
        std::iter::once(hole).chain(existing.iter().map(|(_, h)| *h)),
    );
    let edit = if existing.is_empty() {
        let id = book.allocate_hole_id();
        Edit::AddHoles {
            holes: vec![(id, union)],
        }
    } else {
        let (keep_id, keep_hole) = existing[0];
        let mut edits = Vec::new();
        if union != keep_hole {
            edits.push(Edit::ReplaceHoles {
                holes: vec![(keep_id, keep_hole, union)],
            });
        }
        let removed: Vec<_> = existing.into_iter().skip(1).collect();
        if !removed.is_empty() {
            edits.push(Edit::RemoveHoles { holes: removed });
        }
        match edits.len() {
            0 => Edit::RemoveHoles { holes: Vec::new() },
            1 => edits.pop().unwrap(),
            _ => Edit::Batch { edits },
        }
    };
    edit.apply(book)?;
    Ok(edit)
}

/// Cut `[start, start+length]` out of the holes on `track`. A hole may shrink,
/// split into two, or disappear. Returns the edit that was applied.
pub fn cut_span(
    book: &mut Book,
    track: TrackIndex,
    start: TimeUs,
    length: TimeUs,
) -> Result<Edit, BookError> {
    book.ensure_track(track)?;
    if length.0 <= 0 {
        return Ok(Edit::RemoveHoles { holes: Vec::new() });
    }
    let cut_end = start.0.saturating_add(length.0);
    let ids = book.holes_intersecting(track, start, length);
    let mut replacements = Vec::new();
    let mut removals = Vec::new();
    let mut additions = Vec::new();
    for id in ids {
        let Some(hole) = book.hole(id).copied() else {
            continue;
        };
        let (left, right) = split_hole(hole, start.0, cut_end);
        match (left, right) {
            (None, None) => removals.push((id, hole)),
            (Some(kept), None) | (None, Some(kept)) => {
                if kept != hole {
                    replacements.push((id, hole, kept));
                }
            }
            (Some(kept), Some(extra)) => {
                replacements.push((id, hole, kept));
                additions.push((book.allocate_hole_id(), extra));
            }
        }
    }
    let mut edits = Vec::new();
    if !replacements.is_empty() {
        edits.push(Edit::ReplaceHoles {
            holes: replacements,
        });
    }
    if !removals.is_empty() {
        edits.push(Edit::RemoveHoles { holes: removals });
    }
    if !additions.is_empty() {
        edits.push(Edit::AddHoles { holes: additions });
    }
    let edit = match edits.len() {
        0 => Edit::RemoveHoles { holes: Vec::new() },
        1 => edits.pop().unwrap(),
        _ => Edit::Batch { edits },
    };
    edit.apply(book)?;
    Ok(edit)
}

/// Shift every hole that starts at or after `time` by `delta` microseconds.
pub fn shift_holes_from(book: &mut Book, time: TimeUs, delta: i64) -> Result<Edit, BookError> {
    if delta == 0 {
        return Ok(Edit::RemoveHoles { holes: Vec::new() });
    }
    let mut replacements = Vec::new();
    for (id, hole) in book.holes() {
        if hole.start.0 < time.0 {
            continue;
        }
        let start = hole.start.0.saturating_add(delta).max(0);
        let moved = Hole {
            start: TimeUs(start),
            ..hole
        };
        if moved != hole {
            replacements.push((id, hole, moved));
        }
    }
    let edit = if replacements.is_empty() {
        Edit::RemoveHoles { holes: Vec::new() }
    } else {
        Edit::ReplaceHoles {
            holes: replacements,
        }
    };
    edit.apply(book)?;
    Ok(edit)
}

/// Multiply every hole start and length by `factor`. A non-positive factor does nothing.
pub fn scale_hole_times(book: &mut Book, factor: f64) -> Result<Edit, BookError> {
    if !factor.is_finite() || factor <= 0.0 || (factor - 1.0).abs() < 1e-9 {
        return Ok(Edit::RemoveHoles { holes: Vec::new() });
    }
    let mut replacements = Vec::new();
    for (id, hole) in book.holes() {
        let start = (hole.start.0 as f64 * factor).round().max(0.0) as i64;
        let length = (hole.length.0 as f64 * factor).round().max(1.0) as i64;
        let scaled = Hole {
            start: TimeUs(start),
            length: TimeUs(length),
            ..hole
        };
        if scaled != hole {
            replacements.push((id, hole, scaled));
        }
    }
    let edit = if replacements.is_empty() {
        Edit::RemoveHoles { holes: Vec::new() }
    } else {
        Edit::ReplaceHoles {
            holes: replacements,
        }
    };
    edit.apply(book)?;
    Ok(edit)
}

/// Merge overlapping holes per track into one span. Returns the edit that was applied.
pub fn merge_overlaps(book: &mut Book) -> Result<Edit, BookError> {
    let mut replacements = Vec::new();
    let mut removals = Vec::new();
    let track_count = book.scale().tracks().len();
    for index in 0..track_count {
        let Ok(index) = u16::try_from(index) else {
            continue;
        };
        let track = TrackIndex(index);
        let mut clusters: Vec<Vec<(HoleId, Hole)>> = Vec::new();
        for (id, hole) in book.holes_on_track(track) {
            let overlaps_open = clusters.last().is_some_and(|cluster| {
                let union = union_of(cluster);
                intersects(&union, hole.start, hole.length)
            });
            if overlaps_open {
                if let Some(cluster) = clusters.last_mut() {
                    cluster.push((id, hole));
                }
            } else {
                clusters.push(vec![(id, hole)]);
            }
        }
        for cluster in clusters {
            if cluster.len() < 2 {
                continue;
            }
            let (keep_id, keep_hole) = cluster[0];
            let union = union_of(&cluster);
            if union != keep_hole {
                replacements.push((keep_id, keep_hole, union));
            }
            removals.extend(cluster.into_iter().skip(1));
        }
    }

    let edit = match (replacements.is_empty(), removals.is_empty()) {
        (true, true) => Edit::RemoveHoles { holes: Vec::new() },
        (true, false) => Edit::RemoveHoles { holes: removals },
        (false, true) => Edit::ReplaceHoles {
            holes: replacements,
        },
        (false, false) => Edit::Batch {
            edits: vec![
                Edit::ReplaceHoles {
                    holes: replacements,
                },
                Edit::RemoveHoles { holes: removals },
            ],
        },
    };
    edit.apply(book)?;
    Ok(edit)
}

fn union_span(track: TrackIndex, holes: impl Iterator<Item = Hole>) -> Hole {
    let mut start = i64::MAX;
    let mut end = i64::MIN;
    for hole in holes {
        start = start.min(hole.start.0);
        end = end.max(hole.start.0.saturating_add(hole.length.0));
    }
    if start == i64::MAX {
        return Hole::new(track, TimeUs(0), TimeUs(0));
    }
    Hole::new(
        track,
        TimeUs(start),
        TimeUs(end.saturating_sub(start).max(0)),
    )
}

fn split_hole(hole: Hole, cut_start: i64, cut_end: i64) -> (Option<Hole>, Option<Hole>) {
    let h0 = hole.start.0;
    let h1 = h0.saturating_add(hole.length.0);
    let left = if h0 < cut_start {
        let end = h1.min(cut_start);
        (end > h0).then(|| Hole::new(hole.track, TimeUs(h0), TimeUs(end - h0)))
    } else {
        None
    };
    let right = if h1 > cut_end {
        let start = h0.max(cut_end);
        (h1 > start).then(|| Hole::new(hole.track, TimeUs(start), TimeUs(h1 - start)))
    } else {
        None
    };
    (left, right)
}

fn union_of(cluster: &[(HoleId, Hole)]) -> Hole {
    let track = cluster[0].1.track;
    let start = cluster
        .iter()
        .map(|(_, hole)| hole.start.0)
        .min()
        .unwrap_or(0);
    let end = cluster
        .iter()
        .map(|(_, hole)| hole.start.0.saturating_add(hole.length.0))
        .max()
        .unwrap_or(start);
    Hole {
        track,
        start: crate::units::TimeUs(start),
        length: crate::units::TimeUs(end.saturating_sub(start)),
    }
}
