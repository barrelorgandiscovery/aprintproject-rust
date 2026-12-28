//! What really happened during a turn, read from the command results.
//!
//! The person sees it under the reply, and the model reads it in later turns.
//! Neither depends on what the model says it did.

use serde_json::{json, Value};

/// One command that had an effect worth telling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub done: Done,
    /// The command and its numbers, for the model.
    pub log: String,
}

/// The effect, for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    /// The open book changed.
    Edited { before: u64, after: u64 },
    /// A book is now open. The hole count is known when it was just made.
    Opened { title: String, holes: Option<u64> },
    /// A file was written.
    Written { path: String },
}

/// Whether a command result means that the command did its work. A refusal, a
/// question to the person, a dry run, or an edit without effect does not.
pub fn acted(result: &Value) -> bool {
    let is = |key: &str, wanted: bool| result.get(key).and_then(Value::as_bool) == Some(wanted);
    result.get("error").is_none()
        && !is("needs_confirm", true)
        && !is("dry_run", true)
        && !is("changed", false)
}

/// The effects told by the result of the command `id`.
pub fn read(id: &str, result: &Value) -> Vec<Fact> {
    if !acted(result) {
        return Vec::new();
    }
    let text =
        |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
    let holes = |value: &Value| value.get("holes").and_then(Value::as_u64);
    match id {
        "midi.import" => opened(id, result).into_iter().collect(),
        "model.run" => result
            .get("opened_books")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|book| opened(id, book))
            .collect(),
        "book.new" | "book.open" => active_book(result)
            .and_then(|book| text(book, "title"))
            .map(|title| Fact {
                log: format!("{id}: opened \"{title}\""),
                done: Done::Opened { title, holes: None },
            })
            .into_iter()
            .collect(),
        "book.save" | "book.save_as" | "book.save_2010" => active_book(result)
            .and_then(|book| text(book, "path"))
            .map(|path| written(id, path))
            .into_iter()
            .collect(),
        _ if id.starts_with("export.") => text(result, "path")
            .map(|path| written(id, path))
            .into_iter()
            .collect(),
        _ => result
            .get("before")
            .zip(result.get("after"))
            .and_then(|(before, after)| {
                Some(Fact {
                    done: Done::Edited {
                        before: holes(before)?,
                        after: holes(after)?,
                    },
                    log: format!("{id}: before {before}, after {after}"),
                })
            })
            .into_iter()
            .collect(),
    }
}

fn opened(id: &str, book: &Value) -> Option<Fact> {
    let title = book.get("title")?.as_str()?.to_string();
    let holes = book.get("holes").and_then(Value::as_u64);
    let unmatched = book.get("unmatched").unwrap_or(&Value::Null);
    let numbers = json!({ "holes": holes, "unmatched": unmatched });
    Some(Fact {
        log: format!("{id}: made and opened \"{title}\", {numbers}"),
        done: Done::Opened { title, holes },
    })
}

fn written(id: &str, path: String) -> Fact {
    Fact {
        log: format!("{id}: wrote {path}"),
        done: Done::Written { path },
    }
}

/// The active book of a session.
fn active_book(session: &Value) -> Option<&Value> {
    session
        .get("books")?
        .as_array()?
        .iter()
        .find(|book| book.get("active").and_then(Value::as_bool) == Some(true))
}

#[cfg(test)]
mod tests {
    use super::{acted, read, Done};
    use serde_json::json;

    #[test]
    fn a_question_a_dry_run_or_a_refusal_is_not_an_action() {
        for result in [
            json!({ "needs_confirm": true, "holes": 12, "title": "Valse" }),
            json!({ "dry_run": true, "changed": true, "before": {"holes": 3}, "after": {"holes": 2} }),
            json!({ "changed": false }),
            json!({ "error": "no active book" }),
        ] {
            assert!(!acted(&result), "{result}");
            assert!(read("midi.import", &result).is_empty(), "{result}");
        }
        assert!(acted(&json!({ "playing": true })));
    }

    #[test]
    fn an_edit_tells_the_holes_before_and_after() {
        let result = json!({ "changed": true, "before": {"holes": 1614}, "after": {"holes": 885} });
        let facts = read("script.run", &result);
        let done = Done::Edited {
            before: 1614,
            after: 885,
        };
        assert_eq!(facts[0].done, done);
        assert!(facts[0].log.starts_with("script.run"), "{}", facts[0].log);
    }

    #[test]
    fn an_import_and_a_saved_book_are_named() {
        let import = json!({ "imported": true, "title": "Valse", "holes": 12, "unmatched": 1 });
        let done = Done::Opened {
            title: "Valse".into(),
            holes: Some(12),
        };
        assert_eq!(read("midi.import", &import)[0].done, done);
        let session = json!({ "books": [
            { "title": "a", "active": false, "path": null },
            { "title": "b", "active": true, "path": "/b.book" },
        ]});
        let done = Done::Written {
            path: "/b.book".into(),
        };
        assert_eq!(read("book.save", &session)[0].done, done);
    }
}
