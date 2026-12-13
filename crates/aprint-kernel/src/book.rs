//! Book: holes under stable ids, events ordered by time, and a spatial index.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use thiserror::Error;

use crate::scale::Scale;
use crate::units::{TimeUs, TrackIndex};

/// Tile width of the hole spatial index, matching Java `HoleSpatialIndex`.
const TILE_US: i64 = 3_000_000;

/// A hole is immutable: track, start, and length. The book owns it under a [`HoleId`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hole {
    pub track: TrackIndex,
    pub start: TimeUs,
    pub length: TimeUs,
}

impl Hole {
    pub fn new(track: TrackIndex, start: TimeUs, length: TimeUs) -> Self {
        Self {
            track,
            start,
            length,
        }
    }
}

/// Identity of a hole in one book. Clone keeps the same id; equality of books does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HoleId(pub u64);

impl fmt::Display for HoleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Identity of an event. A time change keeps the id and reinserts the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EventId(pub u64);

impl fmt::Display for EventId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Marker, tempo, or time signature at one instant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Marker { name: String },
    Tempo { crotchet: TimeUs },
    Signature { numerator: u8, denominator: u8 },
}

/// Descriptive fields stored beside the title. Empty strings are the default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookMeta {
    pub author: String,
    pub arranger: String,
    pub genre: String,
    pub instrument_name: String,
    pub description: String,
}

/// Why a book edit was refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BookError {
    #[error("track {track} is outside 0..{track_count}")]
    TrackOutOfRange {
        track: TrackIndex,
        track_count: usize,
    },
    #[error("unknown hole {0}")]
    UnknownHole(HoleId),
    #[error("unknown event {0}")]
    UnknownEvent(EventId),
    #[error("hole {0} already exists")]
    DuplicateHole(HoleId),
    #[error("hole {0} does not match the recorded value")]
    HoleMismatch(HoleId),
}

/// A book on one scale. Holes and events compare by content, not by id.
#[derive(Clone, Debug)]
pub struct Book {
    scale: Scale,
    title: String,
    meta: BookMeta,
    holes: BTreeMap<HoleId, Hole>,
    /// Per track, hole ids ordered by start time then id.
    by_track: Vec<Vec<(TimeUs, HoleId)>>,
    /// Ids whose span touches that 3_000_000 µs tile. Java divides toward zero.
    tiles: BTreeMap<i64, Vec<HoleId>>,
    next_hole_id: u64,
    events: BTreeMap<(TimeUs, EventId), Event>,
    event_at: HashMap<EventId, TimeUs>,
    next_event_id: u64,
}

impl Book {
    pub fn new(scale: Scale, title: impl Into<String>) -> Self {
        let track_count = scale.tracks().len();
        Self {
            scale,
            title: title.into(),
            meta: BookMeta::default(),
            holes: BTreeMap::new(),
            by_track: vec![Vec::new(); track_count],
            tiles: BTreeMap::new(),
            next_hole_id: 1,
            events: BTreeMap::new(),
            event_at: HashMap::new(),
            next_event_id: 1,
        }
    }

    pub fn scale(&self) -> &Scale {
        &self.scale
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn meta(&self) -> &BookMeta {
        &self.meta
    }

    pub fn meta_mut(&mut self) -> &mut BookMeta {
        &mut self.meta
    }

    pub fn add_hole(&mut self, hole: Hole) -> Result<HoleId, BookError> {
        let id = self.allocate_hole_id();
        self.insert_with_id(id, hole)?;
        Ok(id)
    }

    pub(crate) fn allocate_hole_id(&mut self) -> HoleId {
        let id = HoleId(self.next_hole_id);
        self.next_hole_id = self.next_hole_id.saturating_add(1);
        id
    }

    pub fn remove_hole(&mut self, id: HoleId) -> Result<Hole, BookError> {
        let hole = self.holes.remove(&id).ok_or(BookError::UnknownHole(id))?;
        self.unlink(&hole, id);
        Ok(hole)
    }

    /// Replaces the hole and returns the previous value.
    pub fn replace_hole(&mut self, id: HoleId, hole: Hole) -> Result<Hole, BookError> {
        self.ensure_track(hole.track)?;
        let old = self
            .holes
            .get(&id)
            .copied()
            .ok_or(BookError::UnknownHole(id))?;
        self.unlink(&old, id);
        self.link(id, &hole);
        self.holes.insert(id, hole);
        Ok(old)
    }

    pub fn hole(&self, id: HoleId) -> Option<&Hole> {
        self.holes.get(&id)
    }

    /// Number of holes. Does not copy them.
    pub fn hole_count(&self) -> usize {
        self.holes.len()
    }

    /// Owned copies ordered by track, then start, then id.
    pub fn holes(&self) -> Vec<(HoleId, Hole)> {
        let mut holes: Vec<(HoleId, Hole)> =
            self.holes.iter().map(|(id, hole)| (*id, *hole)).collect();
        holes.sort_by_key(|(id, hole)| (hole.track, hole.start, *id));
        holes
    }

    /// Holes on one track, ordered by start time. An unknown track yields an empty list.
    pub fn holes_on_track(&self, track: TrackIndex) -> Vec<(HoleId, Hole)> {
        let Some(list) = self.by_track.get(track.0 as usize) else {
            return Vec::new();
        };
        list.iter()
            .filter_map(|(_, id)| self.holes.get(id).map(|hole| (*id, *hole)))
            .collect()
    }

    /// Holes on `track` that intersect `[start, start + length]`, including endpoint contact.
    ///
    /// Walks the per-track list, which is already ordered by start. A tile bucket
    /// mixes every track, so a fit view used to scan the whole book once per track.
    pub fn holes_intersecting(
        &self,
        track: TrackIndex,
        start: TimeUs,
        length: TimeUs,
    ) -> Vec<HoleId> {
        let Some(list) = self.by_track.get(track.0 as usize) else {
            return Vec::new();
        };
        let window_end = start.0.saturating_add(length.0);
        let mut ids = Vec::new();
        for &(hole_start, id) in list {
            if hole_start.0 > window_end {
                break;
            }
            let Some(hole) = self.holes.get(&id) else {
                continue;
            };
            if intersects(hole, start, length) {
                ids.push(id);
            }
        }
        ids
    }

    pub fn add_event(&mut self, time: TimeUs, event: Event) -> EventId {
        let id = EventId(self.next_event_id);
        self.next_event_id = self.next_event_id.saturating_add(1);
        self.events.insert((time, id), event);
        self.event_at.insert(id, time);
        id
    }

    pub fn remove_event(&mut self, id: EventId) -> Result<(TimeUs, Event), BookError> {
        let time = self
            .event_at
            .remove(&id)
            .ok_or(BookError::UnknownEvent(id))?;
        let event = self
            .events
            .remove(&(time, id))
            .ok_or(BookError::UnknownEvent(id))?;
        Ok((time, event))
    }

    /// Removes the event and inserts it at `time`. The id is unchanged.
    pub fn shift_event(&mut self, id: EventId, time: TimeUs) -> Result<(), BookError> {
        let old = self
            .event_at
            .get(&id)
            .copied()
            .ok_or(BookError::UnknownEvent(id))?;
        let event = self
            .events
            .remove(&(old, id))
            .ok_or(BookError::UnknownEvent(id))?;
        self.events.insert((time, id), event);
        self.event_at.insert(id, time);
        Ok(())
    }

    /// Events ordered by time, then id.
    pub fn events(&self) -> Vec<(EventId, TimeUs, Event)> {
        self.events
            .iter()
            .map(|((time, id), event)| (*id, *time, event.clone()))
            .collect()
    }

    /// End of the latest hole, or zero when the book has no holes.
    pub fn length_us(&self) -> TimeUs {
        self.holes
            .values()
            .map(|hole| hole.start.0.saturating_add(hole.length.0))
            .max()
            .map(TimeUs)
            .unwrap_or(TimeUs(0))
    }

    pub(crate) fn insert_with_id(&mut self, id: HoleId, hole: Hole) -> Result<(), BookError> {
        self.ensure_track(hole.track)?;
        if self.holes.contains_key(&id) {
            return Err(BookError::DuplicateHole(id));
        }
        self.link(id, &hole);
        self.holes.insert(id, hole);
        if id.0 >= self.next_hole_id {
            self.next_hole_id = id.0.saturating_add(1);
        }
        Ok(())
    }

    pub(crate) fn ensure_track(&self, track: TrackIndex) -> Result<(), BookError> {
        let track_count = self.scale.tracks().len();
        if track.0 as usize >= track_count {
            Err(BookError::TrackOutOfRange { track, track_count })
        } else {
            Ok(())
        }
    }

    fn link(&mut self, id: HoleId, hole: &Hole) {
        let track = hole.track.0 as usize;
        let list = &mut self.by_track[track];
        let entry = (hole.start, id);
        if let Err(pos) = list.binary_search(&entry) {
            list.insert(pos, entry);
        }
        self.tiles_insert(id, hole);
    }

    fn unlink(&mut self, hole: &Hole, id: HoleId) {
        let track = hole.track.0 as usize;
        if let Some(list) = self.by_track.get_mut(track) {
            let entry = (hole.start, id);
            if let Ok(pos) = list.binary_search(&entry) {
                list.remove(pos);
            }
        }
        self.tiles_remove(id, hole);
    }

    fn tiles_insert(&mut self, id: HoleId, hole: &Hole) {
        let (first, last) = tile_span(hole.start.0, hole.length.0);
        for tile in first..=last {
            self.tiles.entry(tile).or_default().push(id);
        }
    }

    fn tiles_remove(&mut self, id: HoleId, hole: &Hole) {
        let (first, last) = tile_span(hole.start.0, hole.length.0);
        for tile in first..=last {
            let empty = if let Some(bucket) = self.tiles.get_mut(&tile) {
                bucket.retain(|existing| *existing != id);
                bucket.is_empty()
            } else {
                false
            };
            if empty {
                self.tiles.remove(&tile);
            }
        }
    }
}

impl PartialEq for Book {
    fn eq(&self, other: &Self) -> bool {
        self.scale == other.scale
            && self.title == other.title
            && self.meta == other.meta
            && hole_values(self) == hole_values(other)
            && event_values(self) == event_values(other)
    }
}

impl Eq for Book {}

fn hole_values(book: &Book) -> Vec<Hole> {
    let mut values: Vec<Hole> = book.holes.values().copied().collect();
    values.sort_by_key(|hole| (hole.track, hole.start, hole.length));
    values
}

fn event_values(book: &Book) -> Vec<(TimeUs, Event)> {
    let mut values: Vec<(TimeUs, Event)> = book
        .events
        .iter()
        .map(|((time, _), event)| (*time, event.clone()))
        .collect();
    values.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| cmp_event(&left.1, &right.1))
    });
    values
}

fn cmp_event(left: &Event, right: &Event) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (left, right) {
        (Event::Marker { name: a }, Event::Marker { name: b }) => a.cmp(b),
        (Event::Tempo { crotchet: a }, Event::Tempo { crotchet: b }) => a.cmp(b),
        (
            Event::Signature {
                numerator: an,
                denominator: ad,
            },
            Event::Signature {
                numerator: bn,
                denominator: bd,
            },
        ) => an.cmp(bn).then(ad.cmp(bd)),
        (Event::Marker { .. }, _) => Ordering::Less,
        (_, Event::Marker { .. }) => Ordering::Greater,
        (Event::Tempo { .. }, Event::Signature { .. }) => Ordering::Less,
        (Event::Signature { .. }, Event::Tempo { .. }) => Ordering::Greater,
    }
}

/// Java `Hole.isIntersect` without the track test. Endpoint contact overlaps.
pub(crate) fn intersects(hole: &Hole, start: TimeUs, length: TimeUs) -> bool {
    crate::geom::time_spans_intersect(hole.start.0, hole.length.0, start.0, length.0)
}

/// Tile number, truncating toward zero the way Java `long` division does.
fn tile_of(timestamp: i64) -> i64 {
    timestamp / TILE_US
}

fn tile_span(start: i64, length: i64) -> (i64, i64) {
    let end = start.saturating_add(length);
    let start_tile = tile_of(start);
    let end_tile = tile_of(end);
    if start_tile <= end_tile {
        (start_tile, end_tile)
    } else {
        (end_tile, start_tile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::Scale;
    use crate::units::TimeUs;

    #[test]
    fn hole_count_is_the_map_length() {
        let mut book = Book::new(Scale::default(), "count");
        assert_eq!(book.hole_count(), 0);
        book.add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(1)))
            .unwrap();
        assert_eq!(book.hole_count(), 1);
        assert_eq!(book.holes().len(), book.hole_count());
    }
}
