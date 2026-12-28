//! Small lexical RAG over the APrint domain corpus shipped with this crate.

/// One retrieved passage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Passage {
    pub source: &'static str,
    pub text: &'static str,
}

const DOCS: &[Passage] = &[
    Passage {
        source: "vocabulary",
        text: include_str!("../corpus/vocabulary.md"),
    },
    Passage {
        source: "relations",
        text: include_str!("../corpus/relations.md"),
    },
    Passage {
        source: "rules",
        text: include_str!("../corpus/rules.md"),
    },
    Passage {
        source: "software",
        text: include_str!("../corpus/software.md"),
    },
    Passage {
        source: "instruments",
        text: include_str!("../corpus/instruments.md"),
    },
];

/// Returns the passages that share the most tokens with `query`, best first.
///
/// An empty query returns every passage, in corpus order. At most `limit` items.
pub fn retrieve(query: &str, limit: usize) -> Vec<Passage> {
    let tokens = tokens(query);
    let mut scored: Vec<(usize, Passage)> = DOCS
        .iter()
        .copied()
        .map(|passage| (score(&tokens, passage.text), passage))
        .collect();
    if tokens.is_empty() {
        return DOCS.iter().copied().take(limit).collect();
    }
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
    let hits = retrieve(query, 5);
    let hits = if hits.is_empty() { DOCS.to_vec() } else { hits };
    let mut out = String::from("APrint domain notes:\n");
    for passage in hits {
        out.push_str("\n## ");
        out.push_str(passage.source);
        out.push('\n');
        out.push_str(passage.text);
        out.push('\n');
    }
    out
}

fn tokens(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|part| part.len() > 2)
        .map(|part| part.to_lowercase())
        .collect()
}

fn score(query: &[String], text: &str) -> usize {
    if query.is_empty() {
        return 0;
    }
    let hay = text.to_lowercase();
    query
        .iter()
        .filter(|token| hay.contains(token.as_str()))
        .count()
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
}
