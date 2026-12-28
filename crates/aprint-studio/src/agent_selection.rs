//! What the person selected, in the terms of a musician.
//!
//! Child of `studio`, next to `agent_desk`. The selection is a set of holes. A
//! drag also says what was meant: a passage, some tracks, or both. An agent
//! reads the two in the desk, so "this passage" has a place in the book.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use aprint_kernel::{read_bars, Book, HoleId, Mm, Scale, TrackDef};
use serde_json::{json, Value};

use super::StudioApp;
use crate::view::track_overlaps_view;

/// Longest list of tracks in the line of the assistant window.
const SHORT_TRACKS: usize = 24;

/// One drag of a selection tool. A side that the tool ignores is `None`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Drag {
    time: Option<(i64, i64)>,
    tracks: Option<BTreeSet<u16>>,
}

impl Drag {
    /// `x` and `y` are millimetres of paper. `None` for a drag beside the book.
    pub(super) fn new(scale: &Scale, x: Option<(f64, f64)>, y: Option<(f64, f64)>) -> Option<Self> {
        let time = match x {
            Some((x0, x1)) => {
                let (t0, t1) = (scale.mm_to_time(Mm(x0)).0, scale.mm_to_time(Mm(x1)).0);
                let (start, end) = (t0.min(t1).max(0), t0.max(t1));
                if end <= start {
                    return None;
                }
                Some((start, end))
            }
            None => None,
        };
        let tracks = match y {
            Some((y0, y1)) => {
                let tracks: BTreeSet<u16> = (0..scale.tracks().len())
                    .filter(|index| track_overlaps_view(scale, *index, y0.min(y1), y0.max(y1)))
                    .filter_map(|index| u16::try_from(index).ok())
                    .collect();
                if tracks.is_empty() {
                    return None;
                }
                Some(tracks)
            }
            None => None,
        };
        Some(Self { time, tracks })
    }

    fn json(&self) -> Value {
        let mut row = json!({});
        if let Some((start, end)) = self.time {
            row["start_us"] = json!(start);
            row["end_us"] = json!(end);
        }
        if let Some(tracks) = &self.tracks {
            row["tracks"] = json!(ranges(tracks));
        }
        row
    }
}

/// The drags that made the selection, with the holes they left selected.
///
/// Many places change the selection. The drags count only while the selected
/// holes are still those, so none of these places has to know about them.
#[derive(Default)]
pub(super) struct Drags {
    list: Vec<Drag>,
    left: HashSet<HoleId>,
}

/// The selected holes, counted.
struct Selected {
    holes: usize,
    span: Option<(i64, i64)>,
    tracks: BTreeSet<u16>,
    groups: BTreeMap<String, usize>,
}

impl StudioApp {
    pub(super) fn clear_selection(&mut self) {
        self.selection.clear();
        self.drags = Drags::default();
    }

    /// Selects the holes of a drag and keeps the place of the drag.
    pub(super) fn apply_drag(
        &mut self,
        drag: Option<Drag>,
        picked: Vec<HoleId>,
        shift: bool,
        ctrl: bool,
    ) {
        // Shift adds to holes that may have been clicked one by one. The drag
        // alone would not describe them.
        let describes_all = !shift || self.selection.is_empty() || !self.current_drags().is_empty();
        let mut list = if shift {
            self.current_drags().to_vec()
        } else {
            Vec::new()
        };
        self.apply_picked(picked, shift, ctrl);
        if ctrl {
            return;
        }
        list.extend(drag.filter(|_| describes_all));
        self.drags = Drags {
            list,
            left: self.selection.clone(),
        };
    }

    fn current_drags(&self) -> &[Drag] {
        if self.drags.left == self.selection {
            &self.drags.list
        } else {
            &[]
        }
    }

    fn selected(&self, book: &Book) -> Selected {
        let mut selected = Selected {
            holes: 0,
            span: None,
            tracks: BTreeSet::new(),
            groups: BTreeMap::new(),
        };
        for hole in self.selection.iter().filter_map(|id| book.hole(*id)) {
            let (start, end) = (hole.start.0, hole.start.0.saturating_add(hole.length.0));
            selected.holes += 1;
            selected.span = Some(selected.span.map_or((start, end), |(first, last)| {
                (first.min(start), last.max(end))
            }));
            selected.tracks.insert(hole.track.0);
            let group = group_name(book.scale().tracks().get(usize::from(hole.track.0)));
            *selected.groups.entry(group).or_default() += 1;
        }
        selected
    }

    /// The passage of the selection: the dragged time, else the holes.
    fn passage(&self, selected: &Selected) -> Option<(i64, i64)> {
        let drags = self.current_drags();
        let times: Vec<(i64, i64)> = drags.iter().filter_map(|drag| drag.time).collect();
        if times.is_empty() || times.len() < drags.len() {
            return selected.span;
        }
        let start = times.iter().map(|(start, _)| *start).min()?;
        let end = times.iter().map(|(_, end)| *end).max()?;
        Some((start, end))
    }

    /// `selected` of the desk. Null when nothing is selected or dragged.
    pub(super) fn selected_json(&self) -> Value {
        let Some(book) = self.host.active_book() else {
            return Value::Null;
        };
        let selected = self.selected(book);
        let drags = self.current_drags();
        if selected.holes == 0 && drags.is_empty() {
            return Value::Null;
        }
        let mut body = json!({
            "holes": selected.holes,
            "tracks": ranges(&selected.tracks),
            "groups": selected.groups,
        });
        if let Some((start, end)) = selected.span {
            body["start_us"] = json!(start);
            body["end_us"] = json!(end);
        }
        if !drags.is_empty() {
            body["dragged"] = drags.iter().map(Drag::json).collect();
        }
        if let Some(bars) = self
            .passage(&selected)
            .and_then(|(start, end)| bars_json(book, start, end))
        {
            body["bars"] = bars;
        }
        body
    }

    /// The selection in one line, for the assistant window.
    pub(super) fn selection_line(&self) -> Option<String> {
        let book = self.host.active_book()?;
        let selected = self.selected(book);
        let drags = self.current_drags();
        if selected.holes == 0 && drags.is_empty() {
            return None;
        }
        let text = crate::i18n::t();
        let n = selected.holes.to_string();
        let mut dragged = BTreeSet::new();
        dragged.extend(
            drags
                .iter()
                .filter_map(|drag| drag.tracks.as_ref())
                .flatten(),
        );
        let tracks = ranges(if dragged.is_empty() {
            &selected.tracks
        } else {
            &dragged
        });
        let only = |side: fn(&Drag) -> bool| !drags.is_empty() && drags.iter().all(side);
        if only(|drag| drag.time.is_none()) {
            return Some(crate::i18n::fill(
                text.assistant_selection_tracks,
                &[("n", &n), ("tracks", &tracks)],
            ));
        }
        let (start, end) = self.passage(&selected)?;
        let (from, to) = (clock(start), clock(end));
        if only(|drag| drag.tracks.is_none()) || tracks.len() > SHORT_TRACKS {
            return Some(crate::i18n::fill(
                text.assistant_selection_time,
                &[("n", &n), ("from", &from), ("to", &to)],
            ));
        }
        Some(crate::i18n::fill(
            text.assistant_selection_both,
            &[("n", &n), ("from", &from), ("to", &to), ("tracks", &tracks)],
        ))
    }
}

fn group_name(track: Option<&TrackDef>) -> String {
    match track {
        Some(TrackDef::Note {
            pipe_stop_group: Some(group),
            ..
        }) => group.clone(),
        Some(TrackDef::Note { .. }) => "no group".into(),
        Some(TrackDef::Percussion { .. }) => "percussion".into(),
        _ => "registers".into(),
    }
}

/// First and last bar of a passage. A drag rarely stops on the bar line, so a
/// bar it only brushes is left out.
fn bars_json(book: &Book, start: i64, end: i64) -> Option<Value> {
    let reading = read_bars(book);
    let shared = |bar: &aprint_kernel::Bar| bar.end.min(end) - bar.start.max(start);
    let mut inside: Vec<usize> = reading
        .bars
        .iter()
        .filter(|bar| shared(bar) > (bar.end - bar.start) / 8)
        .map(|bar| bar.number)
        .collect();
    if inside.is_empty() {
        let most = reading.bars.iter().max_by_key(|bar| shared(bar))?;
        if shared(most) <= 0 {
            return None;
        }
        inside.push(most.number);
    }
    Some(json!({
        "first": inside.first()?,
        "last": inside.last()?,
        "source": if reading.tempo_stored && reading.meter_stored { "book" } else { "assumed" },
    }))
}

/// Track numbers with their runs joined: `3-9, 12`.
fn ranges(tracks: &BTreeSet<u16>) -> String {
    let mut runs: Vec<(u16, u16)> = Vec::new();
    for track in tracks {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == *track => *last = *track,
            _ => runs.push((*track, *track)),
        }
    }
    runs.iter()
        .map(|(first, last)| {
            if first == last {
                first.to_string()
            } else {
                format!("{first}-{last}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Minutes, seconds, and tenths.
fn clock(us: i64) -> String {
    let tenths = us.max(0) / 100_000;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_host::Host;
    use aprint_kernel::{Event, Hole, TimeUs, TrackIndex};

    /// Three tracks, 50 mm/s, bars of two seconds, one hole per second on each.
    fn studio() -> StudioApp {
        let note = |midi, group: &str| TrackDef::Note {
            midi,
            pipe_stop_group: Some(group.into()),
        };
        let scale = Scale::builder("three")
            .width(Mm(100.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(50.0)
            .tracks(vec![
                note(48, "BASSE"),
                note(60, "CHANT"),
                note(62, "CHANT"),
            ])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "tune");
        book.add_event(
            TimeUs(0),
            Event::Tempo {
                crotchet: TimeUs(500_000),
            },
        );
        book.add_event(
            TimeUs(0),
            Event::Signature {
                numerator: 4,
                denominator: 4,
            },
        );
        for track in 0..3 {
            for second in (0..10).filter(|second| *second != 5) {
                book.add_hole(Hole::new(
                    TrackIndex(track),
                    TimeUs(second * 1_000_000),
                    TimeUs(500_000),
                ))
                .expect("hole");
            }
        }
        let mut app = StudioApp::new(Host::new(), None, None, None, None, None);
        app.host.open_book(book, None);
        app
    }

    #[test]
    fn a_time_drag_gives_the_passage_and_its_bars() {
        let mut app = studio();
        assert_eq!(app.selected_json(), Value::Null);
        // 2 s to 4.125 s: the second bar, and a little of the third.
        app.commit_select_time(206.25, 100.0, false, false);
        let desk = app.desk_json();
        let selected = &desk["selected"];
        assert_eq!(
            selected["dragged"],
            json!([{ "start_us": 2_000_000, "end_us": 4_125_000 }])
        );
        assert_eq!(selected["holes"], 9);
        assert_eq!(selected["tracks"], "0-2");
        assert_eq!(selected["groups"], json!({ "BASSE": 3, "CHANT": 6 }));
        assert_eq!(
            selected["bars"],
            json!({ "first": 2, "last": 2, "source": "book" })
        );
    }

    #[test]
    fn a_track_drag_gives_the_tracks_and_no_time() {
        let mut app = studio();
        app.commit_select_tracks(8.0, 11.0, false, false);
        let selected = app.selected_json();
        assert_eq!(selected["dragged"], json!([{ "tracks": "1-2" }]));
        assert_eq!(selected["groups"], json!({ "CHANT": 18 }));
    }

    #[test]
    fn a_rectangle_gives_both() {
        let mut app = studio();
        app.commit_select(0.0, 8.0, 90.0, 8.0, false, false);
        assert_eq!(
            app.selected_json()["dragged"],
            json!([{ "start_us": 0, "end_us": 1_800_000, "tracks": "1" }])
        );
    }

    #[test]
    fn an_empty_passage_is_still_a_place() {
        let mut app = studio();
        app.commit_select_time(280.0, 295.0, false, false);
        let selected = app.selected_json();
        assert_eq!(selected["holes"], 0);
        assert_eq!(selected["dragged"][0]["start_us"], 5_600_000);
        assert_eq!(selected["bars"]["first"], 3);
        assert!(app.selection_line().is_some());
        app.clear_selection();
        assert_eq!(app.selected_json(), Value::Null);
        assert!(app.selection_line().is_none());
    }

    #[test]
    fn a_drag_is_forgotten_when_the_selection_is_another_one() {
        let mut app = studio();
        app.commit_select_time(100.0, 200.0, false, false);
        app.select_all();
        let selected = app.selected_json();
        assert_eq!(selected["holes"], 27);
        assert!(selected.get("dragged").is_none());
        // Added to holes that no drag describes.
        app.commit_select_time(100.0, 200.0, true, false);
        assert!(app.selected_json().get("dragged").is_none());
    }

    #[test]
    fn shift_keeps_both_passages_and_ctrl_leaves_the_holes() {
        let mut app = studio();
        app.commit_select_time(0.0, 40.0, false, false);
        app.commit_select_time(300.0, 340.0, true, false);
        assert_eq!(
            app.selected_json()["dragged"].as_array().map(Vec::len),
            Some(2)
        );
        app.commit_select_tracks(5.0, 5.0, false, true);
        let selected = app.selected_json();
        assert!(selected.get("dragged").is_none());
        assert_eq!(selected["tracks"], "1-2");
    }

    #[test]
    fn selected_holes_can_be_asked_alone() {
        let mut app = studio();
        app.commit_select_tracks(5.0, 5.0, false, false);
        let count = |args: Value| {
            app.query_holes(&args).body["holes"]
                .as_array()
                .map(Vec::len)
        };
        assert_eq!(count(json!({})), Some(27));
        assert_eq!(count(json!({ "selected": true })), Some(9));
        let part = json!({ "selected": true, "start_us": 0, "end_us": 2_000_000 });
        assert_eq!(count(part), Some(2));
    }

    #[test]
    fn runs_of_tracks_are_joined() {
        assert_eq!(
            ranges(&BTreeSet::from([3, 4, 5, 9, 11, 12])),
            "3-5, 9, 11-12"
        );
        assert_eq!(clock(72_450_000), "1:12.4");
    }
}
