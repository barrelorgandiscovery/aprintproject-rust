//! Short forms of long studio answers.
//!
//! A dense book has thousands of holes. The model gets them in time order, one
//! short line each, so the melody is there next to the bass. When a page is
//! full it learns where the next one starts and what the rest looks like.

use std::collections::BTreeMap;

use serde_json::{json, Value};

/// Holes in one answer.
const HOLE_PAGE: usize = 400;

/// Checker findings given one by one.
const LISTED_ISSUES: usize = 8;

/// Most time slices in a count of findings.
const SLICES: i64 = 24;

/// Shortest time slice.
const SLICE_US: i64 = 10_000_000;

/// Selected holes given one by one.
const LISTED_SELECTION: usize = 40;

struct Row {
    id: u64,
    track: u64,
    midi: Option<u64>,
    start: i64,
    length: i64,
    group: String,
    selected: bool,
}

impl Row {
    fn read(value: &Value) -> Option<Self> {
        Some(Self {
            id: value.get("id")?.as_u64()?,
            track: value.get("track")?.as_u64()?,
            midi: value.get("midi").and_then(Value::as_u64),
            start: value.get("start_us")?.as_i64()?,
            length: value.get("length_us")?.as_i64()?,
            group: match (
                value.get("group").and_then(Value::as_str),
                value.get("midi"),
            ) {
                (Some(group), _) => group.to_string(),
                (None, Some(_)) => "no group".into(),
                (None, None) => "registers".into(),
            },
            selected: value.get("selected").and_then(Value::as_bool) == Some(true),
        })
    }

    fn end(&self) -> i64 {
        self.start.saturating_add(self.length)
    }
}

/// Rows of `query holes`, first by time and then by track.
fn read_rows(value: &Value) -> Option<Vec<Row>> {
    let mut rows: Vec<Row> = value
        .get("holes")?
        .as_array()?
        .iter()
        .filter_map(Row::read)
        .collect();
    rows.sort_by_key(|row| (row.start, row.track));
    Some(rows)
}

/// One page of holes, with the groups of the whole answer when it is cut.
pub fn holes(value: &Value) -> Value {
    let Some(rows) = read_rows(value) else {
        return value.clone();
    };
    let page = &rows[..rows.len().min(HOLE_PAGE)];
    let lines: Vec<String> = page
        .iter()
        .map(|row| {
            let note = row.midi.map_or("- -".to_string(), |midi| {
                format!("{midi} {}", note_name(midi))
            });
            format!(
                "{} {} {note} {} {}",
                row.id, row.track, row.start, row.length
            )
        })
        .collect();
    let mut body = json!({
        "hole_count": rows.len(),
        "columns": "id track midi name start_us length_us",
        "rows": lines.join("\n"),
        "truncated": rows.len() > page.len(),
    });
    let Some(object) = body.as_object_mut() else {
        return body;
    };
    let selected: Vec<u64> = page
        .iter()
        .filter(|row| row.selected)
        .map(|row| row.id)
        .collect();
    if !selected.is_empty() {
        object.insert("selected".into(), selection(&selected));
    }
    if let Some(next) = rows.get(page.len()) {
        object.insert("next_start_us".into(), json!(next.start));
        object.insert("groups".into(), groups(&rows));
        object.insert(
            "note".into(),
            json!("Only the first part is listed, in time order. Query again with start_us next_start_us, or with group. groups counts every hole asked for."),
        );
    }
    body
}

/// What the whole book holds, without its holes.
pub fn overview(value: &Value) -> Value {
    match read_rows(value) {
        Some(rows) => json!({ "groups": groups(&rows) }),
        None => value.clone(),
    }
}

/// Per group: notes, range, attacks, most notes at once, and usual length.
fn groups(rows: &[Row]) -> Value {
    let mut by_group: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    for row in rows {
        by_group.entry(&row.group).or_default().push(row);
    }
    by_group
        .into_iter()
        .map(|(name, rows)| {
            let mut lengths: Vec<i64> = rows.iter().map(|row| row.length).collect();
            lengths.sort_unstable();
            let mut starts: Vec<i64> = rows.iter().map(|row| row.start).collect();
            starts.dedup();
            let pitch = |midi: Option<u64>| midi.map(|midi| format!("{midi} {}", note_name(midi)));
            json!({
                "group": name,
                "holes": rows.len(),
                "lowest": pitch(rows.iter().filter_map(|row| row.midi).min()),
                "highest": pitch(rows.iter().filter_map(|row| row.midi).max()),
                "attacks": starts.len(),
                "most_at_once": most_at_once(&rows),
                "median_length_ms": lengths[lengths.len() / 2] / 1000,
            })
        })
        .collect()
}

/// The name the studio shows, `C5` for 60. A model that works it out from the
/// number changes octave from one reply to the next.
fn note_name(midi: u64) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", NAMES[(midi % 12) as usize], midi / 12)
}

fn most_at_once(rows: &[&Row]) -> usize {
    // An end comes before a start at the same time: notes that touch are not together.
    let mut edges: Vec<(i64, bool)> = rows
        .iter()
        .flat_map(|row| [(row.start, true), (row.end(), false)])
        .collect();
    edges.sort_unstable();
    let (mut now, mut most) = (0_usize, 0);
    for (_, starts) in edges {
        now = if starts {
            now + 1
        } else {
            now.saturating_sub(1)
        };
        most = most.max(now);
    }
    most
}

/// Findings per kind and per time slice, then the first ones in full.
pub fn checks(value: &Value) -> Value {
    let Some(issues) = value.get("issues").and_then(Value::as_array) else {
        return value.clone();
    };
    let start = |issue: &Value| issue.get("start_us").and_then(Value::as_i64);
    let last = issues.iter().filter_map(start).max().unwrap_or(0);
    let length = value.get("length_us").and_then(Value::as_i64).unwrap_or(0);
    let slice = (length.max(last) / SLICES + 1).max(SLICE_US);
    let slice = (slice + 999_999) / 1_000_000 * 1_000_000;
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    let mut slices: BTreeMap<i64, usize> = BTreeMap::new();
    for issue in issues {
        let kind = match issue.get("touch_only").and_then(Value::as_bool) {
            Some(true) => "TouchingOnly",
            Some(false) => "Overlapping",
            None => issue
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("unknown"),
        };
        *kinds.entry(kind).or_default() += 1;
        if let Some(start) = start(issue) {
            *slices.entry(start.max(0) / slice).or_default() += 1;
        }
    }
    let by_time: serde_json::Map<String, Value> = slices
        .into_iter()
        .map(|(index, count)| {
            let from = index * slice / 1_000_000;
            (format!("{}:{:02}", from / 60, from % 60), json!(count))
        })
        .collect();
    json!({
        "issue_count": issues.len(),
        "kinds": kinds,
        "slice_seconds": slice / 1_000_000,
        "issues_from": by_time,
        "first": issues.iter().take(LISTED_ISSUES).map(named).collect::<Vec<_>>(),
    })
}

fn named(issue: &Value) -> Value {
    let mut issue = issue.clone();
    if let Some(midi) = issue.get("midi").and_then(Value::as_u64) {
        issue["name"] = json!(note_name(midi));
    }
    issue
}

/// Shortens the selection of a desk, alone or inside a command result.
pub fn desk(mut value: Value) -> Value {
    shorten_selection(&mut value);
    if let Some(desk) = value.get_mut("desk") {
        shorten_selection(desk);
    }
    value
}

fn shorten_selection(desk: &mut Value) {
    let ids: Vec<u64> = match desk.get("selection").and_then(Value::as_array) {
        Some(ids) if ids.len() > LISTED_SELECTION => ids.iter().filter_map(Value::as_u64).collect(),
        _ => return,
    };
    desk["selection"] = selection(&ids);
}

fn selection(ids: &[u64]) -> Value {
    if ids.len() <= LISTED_SELECTION {
        return json!(ids);
    }
    json!({ "count": ids.len(), "first": ids[..LISTED_SELECTION] })
}

#[cfg(test)]
mod tests {
    use super::{checks, desk, holes, note_name, overview, HOLE_PAGE};
    use serde_json::{json, Value};

    /// Bass tracks come first, as the studio lists them.
    fn dense(per_group: usize) -> Value {
        let rows = |group: &str, track: u64, midi: u64, id: usize| {
            json!({
                "id": id, "track": track, "midi": midi, "group": group,
                "start_us": (id % per_group) as i64 * 100_000, "length_us": 100_000,
                "selected": false,
            })
        };
        let bass = (0..per_group).map(|id| rows("BASS", 0, 48, id));
        let chant = (per_group..2 * per_group).map(|id| rows("CHANT", 20, 72, id));
        json!({ "holes": bass.chain(chant).collect::<Vec<_>>() })
    }

    #[test]
    fn a_page_of_a_dense_book_has_the_melody_beside_the_bass() {
        let page = holes(&dense(1_000));
        let rows: Vec<&str> = page["rows"].as_str().unwrap().lines().collect();
        assert_eq!(rows.len(), HOLE_PAGE);
        assert_eq!(rows[0], "0 0 48 C4 0 100000");
        assert_eq!(rows[1], "1000 20 72 C6 0 100000");
        assert_eq!(page["hole_count"], 2_000);
        assert_eq!(page["next_start_us"], 20_000_000);
        assert_eq!(page["groups"][1]["group"], "CHANT");
        assert_eq!(page["groups"][1]["holes"], 1_000);
    }

    #[test]
    fn notes_have_the_names_of_the_studio() {
        for midi in 0..=127 {
            assert_eq!(note_name(midi), aprint_kernel::midi_label(midi as i32));
        }
    }

    #[test]
    fn a_short_answer_is_whole() {
        let page = holes(&dense(10));
        assert_eq!(page["truncated"], false);
        assert!(page.get("next_start_us").is_none());
    }

    #[test]
    fn notes_that_touch_do_not_sound_together() {
        let groups = &overview(&dense(10))["groups"];
        assert_eq!(groups[0]["most_at_once"], 1);
        assert_eq!(groups[0]["attacks"], 10);
        assert_eq!(groups[0]["lowest"], "48 C4");
    }

    #[test]
    fn findings_are_placed_in_time() {
        let issue = |start: i64, touch: bool| {
            json!({
                "kind": "OverlappingHole", "holes": [1],
                "start_us": start, "touch_only": touch,
            })
        };
        let digest = checks(&json!({
            "length_us": 100_000_000,
            "issues": [issue(1_000_000, true), issue(75_000_000, false), issue(76_000_000, true)],
        }));
        assert_eq!(digest["kinds"]["TouchingOnly"], 2);
        assert_eq!(digest["kinds"]["Overlapping"], 1);
        assert_eq!(digest["issues_from"]["0:00"], 1);
        assert_eq!(digest["issues_from"]["1:10"], 2);
    }

    #[test]
    fn a_long_selection_is_counted() {
        let ids: Vec<u64> = (0..5_000).collect();
        let short = desk(json!({ "changed": true, "desk": { "selection": ids } }));
        assert_eq!(short["desk"]["selection"]["count"], 5_000);
        assert_eq!(short["changed"], true);
    }
}
