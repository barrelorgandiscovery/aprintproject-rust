//! Small lexical RAG over the APrint domain corpus shipped with this crate.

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
];

const RETRIEVE_LIMIT: usize = 8;

/// Returns the passages that share the most tokens with `query`, best first.
///
/// An empty query returns every passage, in corpus order. At most `limit` items.
pub fn retrieve(query: &str, limit: usize) -> Vec<Passage> {
    let passages = all_passages();
    let tokens = tokens(query);
    if tokens.is_empty() {
        return passages.into_iter().take(limit).collect();
    }
    let mut scored: Vec<(usize, Passage)> = passages
        .into_iter()
        .map(|passage| (score(&tokens, &passage), passage))
        .collect();
    scored.sort_by_key(|item| std::cmp::Reverse(item.0));
    scored
        .into_iter()
        .filter(|(score, _)| *score > 0)
        .map(|(_, passage)| passage)
        .take(limit)
        .collect()
}

/// Joins retrieved passages for the system prompt.
pub fn context_block(query: &str) -> String {
    let mut hits = retrieve(query, RETRIEVE_LIMIT);
    if hits.is_empty() {
        hits = all_passages();
    }
    prepend_act(&mut hits);
    let mut out = String::from("APrint domain notes:\n");
    for passage in hits {
        out.push_str("\n## ");
        out.push_str(passage.source);
        out.push('\n');
        out.push_str(&passage.text);
        out.push('\n');
    }
    out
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

fn tokens(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|part| part.len() > 2 || part.chars().all(|ch| ch.is_ascii_digit()))
        .filter(|part| !part.is_empty())
        .map(|part| part.to_lowercase())
        .collect()
}

fn score(query: &[String], passage: &Passage) -> usize {
    if query.is_empty() {
        return 0;
    }
    let hay = passage.text.to_lowercase();
    let mut score = query
        .iter()
        .filter(|token| hay.contains(token.as_str()))
        .count();
    if passage.source == "scenarios" && score > 0 {
        score += 2;
    }
    score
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
    fn empty_query_returns_the_corpus() {
        assert_eq!(retrieve("", 5).len(), 5);
        assert!(context_block("gamme piste").contains("scale"));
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
        let block = context_block("je souhaite créer un carton pour 52 limonaire");
        assert!(block.contains("book.new"), "{block}");
        assert!(block.contains("stop calling tools"), "{block}");
    }

    #[test]
    fn chord_question_hits_the_analysis_scenario() {
        let hits = retrieve("analyse la fondamentale et ajoute les bons accords", 4);
        assert!(
            hits.iter().any(|passage| {
                passage.source == "scenarios" && passage.text.contains("query` target `scale`")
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
}
