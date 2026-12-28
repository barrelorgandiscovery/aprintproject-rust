//! Word matching shared by the software notes and the organ knowledge pages.
//!
//! The notes are in English and French. A person writes in French, English,
//! Dutch, or German. Trade words are mapped to one form so a German question
//! reaches a French page.

use std::collections::{HashMap, HashSet};

/// Words that carry no subject, already folded and stemmed by [`stem`].
const STOP_WORDS: &str = "\
    le la les un une des du de et ou en dans sur sous par pour avec sans que qui quoi quel quelle \
    est sont etre ai as avon avez ont je tu il elle on nous vou ils mon ton son mes tes ses notre \
    votre leur ce cet cette ces mai donc pas plus tres tout tou toute bien peux peut peu veux \
    veut souhait faire fait comment quand oui non merci stp svp ici cela alor aussi comm \
    the and for with without from this that thes what which how can could would should you your \
    are was not but all any his her its our their have has into only then than when please yes \
    het een van met zonder voor dat deze dit die wat welk hoe kan kun jij mijn niet maar ook wel \
    naar ben zijn wil graag nee dank moet ik je \
    der die das den dem ein ein ich mein dein ist sind und oder mit ohne fur wie was welch kann \
    nicht aber auch bitt nein auf von zum zur soll \
    prend prends choisi choisis choix premier premiere deuxieme second seconde troisieme option \
    ecri ecris ecrire applique first third take choose write apply eerste tweede derde optie neem \
    kies schrijf erste zweite dritte nehme wahle schreib";

/// Trade words by meaning. The first word is the form both sides use.
/// `methode` is the heading of the arranging steps on each family page.
const SAME_MEANING: &[&str] = &[
    "contrechant contrechamp countermelody tegenzang tegenmelodie gegenmelodie",
    "accompagnement accompaniment begeleiding begleitung",
    "basse bass bas basslinie baslijn",
    "melodie melody zang chant",
    "percussion drum drums slagwerk schlagzeug schlagwerk trommel tambour batterie",
    "registre register registers registration registratie registrierung jeu jeux",
    "tonalite key keys tonart toonsoort toonaard",
    "transposition transpose transposer transposing transponieren transponeren",
    "arrangement arrange arranger arranging arrangeren arrangieren bewerking bewerken bearbeitung \
     bearbeiten methode method",
    "gamme scale skala gamma toonladder tonleiter",
    "orgue organ organs orgel orgels orgeln",
    "foire fair fairground kermis kermisorgel kermisorgels jahrmarkt jahrmarktsorgel \
     jahrmarktorgel kirmes kirmesorgel karussellorgel",
    "danse dance dansorgel dansorgels tanz tanzorgel tanzorgeln",
    "rue street straat straatorgel straatorgels pierement strasse",
    "ornement ornament versiering verzierung fioriture trille trill triller",
    "repetition repeter repete repeat repeating herhaling herhalen wiederholung wiederholen",
    "absente absent manque manquante manquent missing ontbreekt ontbrekend ontbrekende fehlt \
     fehlend fehlende",
    "accord chord chords akkoord akkoorden akkord akkorde",
    "carton book boek buch livre",
    "trou hole holes gat gaten loch locher",
    "valse waltz wals walzer",
    "marche march mars marsch",
    "attaque attack attacks aanslag aanslagen anschlag anschlage",
    "adoucir adouci adoucie adoucissement soften softer softening verzachten zachter weicher",
    "script scripts lua skript skripten programme",
    "modele modeles model models modell graphe graph graaf box boite boites",
    "transformer transforme transformation transform transformeren umwandeln umwandlung",
    "alleger allege allegement alleg thin lighten lighter heavy charge verlichten uitdunnen \
     ausdunnen erleichtern",
    "supprimer supprime retirer retire enlever enleve remove delete verwijder verwijderen \
     entfernen loschen",
    "raccourcir raccourci raccourcis shorten shorter inkorten verkorten kurzen verkurzen",
    "detacher detache detaches detach staccato losmaken trennen",
    "decaler decale etaler etale shift stagger spread verschuiven verschieben",
    "oreille ear ears oor oren ohr ohren",
];

/// Folds case and accents, joins the hyphenated trade words, and keeps the
/// subject words in their shared form. Repeats are kept, in order.
pub(crate) fn terms(text: &str) -> Vec<String> {
    let same = same_meaning();
    let stops = stop_words();
    let folded = join_trade_words(&fold(text));
    folded
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| word.len() > 2 || is_number(word))
        .map(stem)
        .filter(|word| !stops.contains(word.as_str()))
        .map(|word| same.get(word.as_str()).cloned().unwrap_or(word))
        .collect()
}

/// Whether two stemmed words are the same word, or share a long beginning.
pub(crate) fn matches(left: &str, right: &str) -> bool {
    const SHARED_START: usize = 7;
    left == right
        || (left.len() >= SHARED_START
            && right.len() >= SHARED_START
            && left
                .chars()
                .zip(right.chars())
                .take_while(|(a, b)| a == b)
                .count()
                >= SHARED_START)
}

/// Weight of each distinct query word: a word found in few texts counts more.
/// A word found in no text is left out.
pub(crate) fn weights(query: &[String], texts: &[Vec<String>]) -> Vec<(String, f64)> {
    let mut seen = HashSet::new();
    query
        .iter()
        .filter(|word| seen.insert(word.as_str()))
        .filter_map(|word| {
            let count = texts
                .iter()
                .filter(|text| text.iter().any(|other| matches(word, other)))
                .count();
            (count > 0).then(|| {
                let rarity = (1.0 + texts.len() as f64 / count as f64).ln();
                (word.clone(), rarity)
            })
        })
        .collect()
}

/// Sum of the weights of the query words found in `text`.
pub(crate) fn score(weights: &[(String, f64)], text: &[String]) -> f64 {
    weights
        .iter()
        .filter(|(word, _)| text.iter().any(|other| matches(word, other)))
        .map(|(_, weight)| weight)
        .sum()
}

/// Lower case without accents.
pub(crate) fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars().flat_map(char::to_lowercase) {
        match ch {
            'à' | 'á' | 'â' | 'ä' => out.push('a'),
            'ç' => out.push('c'),
            'è' | 'é' | 'ê' | 'ë' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' => out.push('i'),
            'ò' | 'ó' | 'ô' | 'ö' => out.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => out.push('u'),
            'œ' => out.push_str("oe"),
            'ß' => out.push_str("ss"),
            _ => out.push(ch),
        }
    }
    out
}

fn join_trade_words(folded: &str) -> String {
    [
        ("contre-chant", "contrechant"),
        ("contre chant", "contrechant"),
        ("counter-melod", "countermelod"),
        ("counter melod", "countermelod"),
        ("psycho-a", "psychoa"),
        ("psycho a", "psychoa"),
    ]
    .iter()
    .fold(folded.to_string(), |text, (from, to)| {
        text.replace(from, to)
    })
}

fn is_number(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|ch| ch.is_ascii_digit())
}

/// Drops a plural mark, then a final `er` or `e`, so that `registres` and
/// `registre`, or `importe` and `importer`, become one word.
fn stem(word: &str) -> String {
    const SHORTEST: usize = 4;
    if is_number(word) {
        return word.to_string();
    }
    let mut stem = word;
    if stem.len() >= SHORTEST && !stem.ends_with("ss") {
        stem = stem.strip_suffix(['s', 'x']).unwrap_or(stem);
    }
    for ending in ["er", "e"] {
        if let Some(short) = stem.strip_suffix(ending) {
            if short.len() >= SHORTEST {
                return short.to_string();
            }
        }
    }
    stem.to_string()
}

fn stop_words() -> HashSet<String> {
    STOP_WORDS.split_whitespace().map(stem).collect()
}

fn same_meaning() -> HashMap<String, String> {
    let mut map = HashMap::new();
    for group in SAME_MEANING {
        let mut words = group.split_whitespace();
        let Some(shared) = words.next().map(stem) else {
            continue;
        };
        for word in words {
            map.insert(stem(word), shared.clone());
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::{matches, terms};

    #[test]
    fn trade_words_meet_across_languages() {
        for word in [
            "contre-chant",
            "contrechamp",
            "counter-melody",
            "tegenzang",
            "Gegenmelodie",
        ] {
            assert_eq!(terms(word), terms("contrechant"), "{word}");
        }
        assert_eq!(terms("Tonart"), terms("tonalité"));
        assert_eq!(
            terms("dance organs"),
            terms("orgues danse").into_iter().rev().collect::<Vec<_>>()
        );
    }

    #[test]
    fn small_talk_has_no_subject() {
        for text in ["oui", "non merci", "yes please", "ja, graag", "nein"] {
            assert!(terms(text).is_empty(), "{text}: {:?}", terms(text));
        }
    }

    #[test]
    fn a_shared_start_is_not_enough_when_short() {
        assert!(!matches("accord", "accordeon"));
        assert!(matches("arrangement", "arrangeur"));
    }
}
