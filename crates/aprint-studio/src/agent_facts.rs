//! What an agent command did to the open book, in numbers.
//!
//! Child of `studio`, next to `agent_desk`. An edit answers with the book
//! before and after it, so an agent reports a result and not an intention.

use std::collections::BTreeMap;

use aprint_host::AgentReply;
use aprint_kernel::{check, Book, Hole, HoleId, IssueKind, TrackDef};
use serde_json::{json, Value};

use super::StudioApp;

/// Edits that take their holes from the selection, or from `args.hole_ids`.
const ON_SELECTION: &[&str] = &[
    "edit.copy",
    "edit.delete",
    "edit.octave_up",
    "edit.octave_down",
    "edit.pick",
    "edit.ligature",
];

/// Whether [`StudioApp::reported_command`] adds the book before and after.
/// `script.run` and `model.run` write their own.
fn reports_book(id: &str) -> bool {
    matches!(
        id,
        "edit.undo"
            | "edit.redo"
            | "edit.paste"
            | "edit.delete"
            | "edit.merge"
            | "edit.transpose"
            | "edit.octave_up"
            | "edit.octave_down"
            | "edit.pick"
            | "edit.ligature"
            | "hole.add"
            | "hole.add_many"
    )
}

impl StudioApp {
    /// Runs a command. An edit of the book also answers `changed`, `before`,
    /// and `after`, and says why when nothing changed.
    pub(super) fn reported_command(&mut self, id: &str, args: &Value) -> AgentReply {
        if ON_SELECTION.contains(&id) {
            if let Err(err) = self.select_given_holes(args) {
                return AgentReply::err(err);
            }
        }
        if !reports_book(id) {
            return self.run_command(id, args);
        }
        let Some(before) = self.host.active_book().cloned() else {
            return AgentReply::err("no active book");
        };
        let mut reply = self.run_command(id, args);
        let (true, Some(after)) = (reply.ok, self.host.active_book()) else {
            return reply;
        };
        let changed = rows(&before) != rows(after);
        if let Some(body) = reply.body.as_object_mut() {
            body.insert("changed".into(), json!(changed));
            body.insert("before".into(), summary(&before));
            body.insert("after".into(), summary(after));
            if !changed {
                body.insert(
                    "note".into(),
                    json!(format!("The book is as it was: {}", self.status)),
                );
            }
        }
        reply
    }

    fn select_given_holes(&mut self, args: &Value) -> Result<(), String> {
        let Some(ids) = args.get("hole_ids").and_then(Value::as_array) else {
            return Ok(());
        };
        let book = self.host.active_book().ok_or("no active book")?;
        let ids: Vec<HoleId> = ids.iter().filter_map(Value::as_u64).map(HoleId).collect();
        if let Some(missing) = ids.iter().find(|id| book.hole(**id).is_none()) {
            return Err(format!("missing hole {missing}"));
        }
        self.selection = ids.into_iter().collect();
        Ok(())
    }
}

/// Checker findings with the place of each one. `touch_only` marks holes that
/// meet end to end: the checker counts them as overlaps, but nothing is lost.
pub(super) fn check_rows(book: &Book) -> Vec<Value> {
    check(book)
        .into_iter()
        .map(|issue| {
            let mut row = json!({
                "kind": format!("{:?}", issue.kind),
                "holes": issue.holes.iter().map(|id| id.0).collect::<Vec<_>>(),
            });
            let first = issue
                .holes
                .first()
                .and_then(|id| Some((*id, book.hole(*id)?)));
            if let (Some(row), Some((id, hole))) = (row.as_object_mut(), first) {
                row.insert("track".into(), json!(hole.track.0));
                row.insert("start_us".into(), json!(hole.start.0));
                if let Some(TrackDef::Note { midi, .. } | TrackDef::Percussion { midi, .. }) =
                    book.scale().tracks().get(hole.track.0 as usize)
                {
                    row.insert("midi".into(), json!(midi));
                }
                if issue.kind == IssueKind::OverlappingHole {
                    row.insert("touch_only".into(), json!(touches_only(book, id, hole)));
                }
            }
            row
        })
        .collect()
}

/// Whether the holes next to this one on its track meet it without covering it.
fn touches_only(book: &Book, id: HoleId, hole: &Hole) -> bool {
    let end = |hole: &Hole| hole.start.0.saturating_add(hole.length.0);
    book.holes_intersecting(hole.track, hole.start, hole.length)
        .into_iter()
        .filter(|other| *other != id)
        .filter_map(|other| book.hole(other))
        .all(|other| end(hole).min(end(other)) <= hole.start.0.max(other.start.0))
}

/// Findings per kind. Overlaps are split into `Overlapping` and `TouchingOnly`.
fn check_counts(book: &Book) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for row in check_rows(book) {
        let kind = match row["touch_only"].as_bool() {
            Some(true) => "TouchingOnly",
            Some(false) => "Overlapping",
            None => row["kind"].as_str().unwrap_or("unknown"),
        };
        *counts.entry(kind.to_string()).or_default() += 1;
    }
    counts
}

/// Holes, length, checks, and shortest hole of a book.
pub(super) fn summary(book: &Book) -> Value {
    let shortest = book.holes().into_iter().map(|(_, hole)| hole.length).min();
    json!({
        "holes": book.hole_count(),
        "length_us": book.length_us().0,
        "checks": check_counts(book),
        "shortest_hole_mm": shortest
            .map(|length| (book.scale().time_to_mm(length).0 * 10.0).round() / 10.0),
    })
}

/// Holes without their ids, in one order, to tell whether an edit did anything.
pub(super) fn rows(book: &Book) -> Vec<(u16, i64, i64)> {
    let mut rows: Vec<_> = book
        .holes()
        .into_iter()
        .map(|(_, hole)| (hole.track.0, hole.start.0, hole.length.0))
        .collect();
    rows.sort_unstable();
    rows
}

#[cfg(test)]
mod tests {
    use super::{check_counts, check_rows, reports_book};
    use aprint_host::command_known;
    use aprint_kernel::{Book, Hole, Mm, Scale, TimeUs, TrackDef, TrackIndex};

    fn book(holes: &[(i64, i64)]) -> Book {
        let scale = Scale::builder("one")
            .width(Mm(100.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(50.0)
            .tracks(vec![TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            }])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "one");
        for (start, length) in holes {
            book.add_hole(Hole::new(TrackIndex(0), TimeUs(*start), TimeUs(*length)))
                .expect("hole");
        }
        book
    }

    #[test]
    fn notes_that_meet_are_not_counted_as_notes_that_overlap() {
        let meet = check_counts(&book(&[(0, 300_000), (300_000, 300_000)]));
        assert_eq!(meet.get("TouchingOnly"), Some(&2));
        assert_eq!(meet.get("Overlapping"), None);
        let cover = check_counts(&book(&[(0, 300_000), (200_000, 300_000)]));
        assert_eq!(cover.get("Overlapping"), Some(&2));
        assert_eq!(cover.get("TouchingOnly"), None);
    }

    #[test]
    fn a_finding_names_its_note_and_its_time() {
        let rows = check_rows(&book(&[(100_000, 300_000), (200_000, 300_000)]));
        assert_eq!(rows[0]["kind"], "OverlappingHole");
        assert_eq!(rows[0]["midi"], 60);
        assert_eq!(rows[0]["start_us"], 100_000);
    }

    #[test]
    fn reported_edits_are_in_the_catalog() {
        for id in ["edit.delete", "edit.merge", "hole.add_many"] {
            assert!(command_known(id) && reports_book(id), "{id}");
        }
        assert!(!reports_book("edit.select"));
    }
}
