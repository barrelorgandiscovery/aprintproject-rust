//! Small lexical RAG over the APrint domain corpus shipped with this crate.

use crate::{knowledge, words};

/// One retrieved passage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    pub source: &'static str,
    pub text: String,
}

struct Document {
    source: &'static str,
    text: &'static str,
}

const DOCS: &[Document] = &[
    Document {
        source: "vocabulary",
        text: include_str!("../corpus/vocabulary.md"),
    },
    Document {
        source: "relations",
        text: include_str!("../corpus/relations.md"),
    },
    Document {
        source: "rules",
        text: include_str!("../corpus/rules.md"),
    },
    Document {
        source: "software",
        text: include_str!("../corpus/software.md"),
    },
    Document {
        source: "instruments",
        text: include_str!("../corpus/instruments.md"),
    },
    Document {
        source: "scenarios",
        text: include_str!("../corpus/scenarios.md"),
    },
    Document {
        source: "harmony",
        text: include_str!("../corpus/harmony.md"),
    },
    Document {
        source: "scripting",
        text: scripting_notes(),
    },
];

/// The script rules, the functions, and the tested scripts, as one page.
pub const fn scripting_notes() -> &'static str {
    include_str!("../corpus/scripting.md")
}

/// Heading of the passage every script needs.
const SCRIPT_RULES: &str = "## Write a book script";

const RETRIEVE_LIMIT: usize = 8;

/// Scenarios say which command to call, so they win a close match.
const SCENARIO_FACTOR: f64 = 1.5;

/// A request with fewer subject words than this leans on an earlier one.
const ENOUGH_TERMS: usize = 3;

/// Returns the passages that share the rarest words with `query`, best first.
///
/// A query without a known word returns nothing.
pub fn retrieve(query: &str, limit: usize) -> Vec<Passage> {
    let passages = all_passages();
    let texts: Vec<_> = passages
        .iter()
        .map(|passage| words::terms(&passage.text))
        .collect();
    let weights = words::weights(&words::terms(query), &texts);
    let mut scored: Vec<(f64, Passage)> = passages
        .into_iter()
        .zip(&texts)
        .map(|(passage, text)| {
            let score = words::score(&weights, text);
            if passage.source == "scenarios" {
                (score * SCENARIO_FACTOR, passage)
            } else {
                (score, passage)
            }
        })
        .filter(|(score, _)| *score > 0.0)
        .collect();
    scored.sort_by(|left, right| right.0.total_cmp(&left.0));
    scored
        .into_iter()
        .map(|(_, passage)| passage)
        .take(limit)
        .collect()
}

/// Joins the retrieved studio notes and organ knowledge for the system prompt.
///
/// `history` holds the earlier `(role, text)` lines, oldest first. `organ` is
/// the instrument and scale name of the open book, or an empty text.
pub fn context_block(user: &str, history: &[(String, String)], organ: &str) -> String {
    let topic = topic(user, history);
    let mut hits = retrieve(&topic, RETRIEVE_LIMIT);
    add_script_rules(&mut hits);
    prepend_act(&mut hits);
    let mut out = String::from("APrint domain notes:\n");
    for passage in hits {
        out.push_str("\n## ");
        out.push_str(passage.source);
        out.push('\n');
        out.push_str(&passage.text);
        out.push('\n');
    }
    out.push_str(&knowledge::block(&topic, organ));
    out
}

/// The request, with the last earlier request that has a subject when this one
/// is short. `oui` alone says nothing about what was accepted.
fn topic(user: &str, history: &[(String, String)]) -> String {
    let has_subject = |text: &str| words::terms(text).len() >= ENOUGH_TERMS;
    if has_subject(user) {
        return user.to_string();
    }
    history
        .iter()
        .rev()
        .filter(|(role, _)| role == "user")
        .find(|(_, text)| has_subject(text))
        .map_or_else(|| user.to_string(), |(_, text)| format!("{user}\n{text}"))
}

fn all_passages() -> Vec<Passage> {
    DOCS.iter().flat_map(split_document).collect()
}

fn split_document(document: &Document) -> Vec<Passage> {
    let mut passages = Vec::new();
    let mut current = String::new();
    for line in document.text.lines() {
        if line.starts_with("## ") && !current.trim().is_empty() {
            passages.push(Passage {
                source: document.source,
                text: current.trim().to_string(),
            });
            current.clear();
        }
        current.push_str(line);
        current.push('\n');
    }
    if !current.trim().is_empty() {
        passages.push(Passage {
            source: document.source,
            text: current.trim().to_string(),
        });
    }
    passages
}

/// A tested script is of no use without the way to run it.
fn add_script_rules(hits: &mut Vec<Passage>) {
    let is_rules = |passage: &Passage| passage.text.starts_with(SCRIPT_RULES);
    if !hits.iter().any(|passage| passage.source == "scripting") || hits.iter().any(is_rules) {
        return;
    }
    if let Some(rules) = all_passages().into_iter().find(is_rules) {
        hits.insert(0, rules);
    }
}

fn prepend_act(hits: &mut Vec<Passage>) {
    let Some(act) = all_passages()
        .into_iter()
        .find(|passage| passage.source == "scenarios" && passage.text.starts_with("# Scenarios"))
    else {
        return;
    };
    if hits.iter().any(|passage| passage.text == act.text) {
        return;
    }
    hits.insert(0, act);
}

#[cfg(test)]
mod tests {
    use super::{context_block, retrieve};

    #[test]
    fn overlap_question_hits_the_rules() {
        let hits = retrieve("hole too short overlap gap punch", 4);
        assert!(
            hits.iter().any(|passage| passage.source == "rules"),
            "{hits:?}"
        );
    }

    #[test]
    fn a_query_without_subject_returns_nothing() {
        assert!(retrieve("", 5).is_empty());
        assert!(retrieve("oui", 5).is_empty());
        assert!(context_block("gamme piste", &[], "").contains("scale"));
        let hits = retrieve("WAV sample uncovered notes pipe stop", 3);
        assert!(
            hits.iter().any(|passage| passage.source == "instruments"),
            "{hits:?}"
        );
    }

    #[test]
    fn create_book_question_hits_the_scenario() {
        let hits = retrieve("je souhaite créer un carton pour 52 limonaire", 4);
        assert!(
            hits.iter().any(|passage| {
                passage.source == "scenarios" && passage.text.contains("book.new")
            }),
            "{hits:?}"
        );
        let block = context_block("je souhaite créer un carton pour 52 limonaire", &[], "");
        assert!(block.contains("book.new"), "{block}");
        assert!(block.contains("stop calling tools"), "{block}");
    }

    #[test]
    fn midi_question_hits_the_import_scenario() {
        let hits = retrieve("importe ce fichier MIDI et propose la transposition", 6);
        assert!(
            hits.iter().any(|passage| {
                passage.text.contains("midi.fit") || passage.source == "harmony"
            }),
            "{hits:?}"
        );
    }

    #[test]
    fn chord_question_hits_the_analysis_scenario() {
        let hits = retrieve("analyse la fondamentale et ajoute les bons accords", 4);
        assert!(
            hits.iter().any(|passage| {
                (passage.source == "scenarios" && passage.text.contains("query` target `music`"))
                    || passage.source == "harmony"
            }),
            "{hits:?}"
        );
    }

    #[test]
    fn merge_question_hits_the_repair_scenario() {
        let hits = retrieve("fusionne les chevauchements", 4);
        assert!(
            hits.iter().any(|passage| {
                passage.source == "scenarios" && passage.text.contains("edit.merge")
            }),
            "{hits:?}"
        );
    }

    #[test]
    fn a_change_of_holes_brings_the_script_and_its_rules() {
        for (question, heading) in [
            (
                "allège cet arrangement, garde la mélodie et la basse",
                "## Script: thin out",
            ),
            (
                "raccourcis les notes répétées pour les détacher",
                "## Script: detach",
            ),
            ("étale les attaques des accords", "## Script: soften"),
            (
                "remove notes from the chords, it is too heavy",
                "## Script: thin out",
            ),
            ("corrige mon script lua", "## Mistakes in a Lua"),
            (
                "fais une transformation dans l'éditeur de modèle",
                "## Transform a book in the model editor",
            ),
            (
                "transform the book with a graph in the model editor",
                "## Transform a book in the model editor",
            ),
        ] {
            let block = context_block(question, &[], "");
            assert!(block.contains(heading), "{question}: {block}");
            assert!(block.contains(super::SCRIPT_RULES), "{question}");
        }
    }

    #[test]
    fn a_short_answer_keeps_the_subject_of_the_request() {
        let history = [
            (
                "user".to_string(),
                "importe ce fichier MIDI pour cet orgue de danse".to_string(),
            ),
            (
                "assistant".to_string(),
                "Je propose +2 demi-tons.".to_string(),
            ),
        ];
        let block = context_block("oui", &history, "");
        assert!(block.contains("midi.import"), "{block}");
        assert!(block.contains("### orgues-de-danse ("), "{block}");
    }

    #[test]
    fn a_choice_keeps_the_subject_of_the_request() {
        let history = [(
            "user".to_string(),
            "C'est trop chargé. Propose-moi comment alléger le carton.".to_string(),
        )];
        for choice in [
            "Je prends ta première option, écris-la dans le carton.",
            "Write the first option in the book.",
        ] {
            let block = context_block(choice, &history, "");
            assert!(block.contains("## Script: thin out"), "{choice}: {block}");
        }
    }

    #[test]
    fn a_short_answer_alone_stays_small() {
        let block = context_block("oui", &[], "");
        assert!(block.contains("stop calling tools"), "{block}");
        assert!(block.len() < 1_000, "{}", block.len());
    }
}
