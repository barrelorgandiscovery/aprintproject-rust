//! Organ families and arranging advice, read from `docs/connaissance`.
//!
//! The pages are the only copy: a correction there reaches the assistant at the
//! next build. A page counts as reviewed once its review line starts with
//! [`REVIEWED`].

use crate::words;

const REVIEW_LINE: &str = "Relecture :";
const REVIEWED: &str = "Relecture : faite";

/// Sections that only guide a reader through the pages.
const SKIPPED: &[&str] = &["État du dossier", "Où aller ensuite"];

const HEADING_LINK: &str = " › ";

const MAX_PASSAGES: usize = 5;
const MAX_CHARS: usize = 7_000;

/// A page of one family counts more when that family is the subject.
const FAMILY_FACTOR: f64 = 1.5;
/// A word in the heading counts this many times more than in the text.
const HEADING_FACTOR: f64 = 2.0;

/// The kinds of organ that need a different way of arranging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    Small,
    DutchStreet,
    Fairground,
    Dance,
}

impl Family {
    fn label(self) -> &'static str {
        match self {
            Self::Small => "small street organ (orgue de Barbarie)",
            Self::DutchStreet => "Dutch street organ (straatorgel)",
            Self::Fairground => "fairground organ (orgue de foire)",
            Self::Dance => "dance organ (orgue de danse)",
        }
    }
}

struct Page {
    name: &'static str,
    family: Option<Family>,
    text: &'static str,
}

const PAGES: &[Page] = &[
    Page {
        name: "familles",
        family: None,
        text: include_str!("../../../docs/connaissance/README.md"),
    },
    Page {
        name: "petits-orgues",
        family: Some(Family::Small),
        text: include_str!("../../../docs/connaissance/petits-orgues.md"),
    },
    Page {
        name: "orgue-de-rue-neerlandais",
        family: Some(Family::DutchStreet),
        text: include_str!("../../../docs/connaissance/orgue-de-rue-neerlandais.md"),
    },
    Page {
        name: "orgues-de-foire",
        family: Some(Family::Fairground),
        text: include_str!("../../../docs/connaissance/orgues-de-foire.md"),
    },
    Page {
        name: "orgues-de-danse",
        family: Some(Family::Dance),
        text: include_str!("../../../docs/connaissance/orgues-de-danse.md"),
    },
    Page {
        name: "techniques-communes",
        family: None,
        text: include_str!("../../../docs/connaissance/techniques-communes.md"),
    },
    Page {
        name: "psychoacoustique",
        family: None,
        text: include_str!("../../../docs/connaissance/psychoacoustique.md"),
    },
    Page {
        name: SCALES_PAGE,
        family: None,
        text: include_str!("../../../docs/connaissance/gammes-livrees.md"),
    },
    Page {
        name: "glossaire",
        family: None,
        text: include_str!("../../../docs/connaissance/glossaire.md"),
    },
];

const SCALES_PAGE: &str = "gammes-livrees";
/// Section of the scales page that lists the estimated scales.
const ESTIMATED_SCALES: &str = "Gammes à ne pas prendre pour référence";

/// Words that make a request about music or organs, in the shared form of
/// [`words::terms`]. Without one of them, the pages stay out of the prompt.
const SUBJECTS: &str = "\
    contrechant accompagnement basse melodie percussion registre tonalite transposition \
    arrangement orgue foire danse rue ornement repetition absente accord valse marche \
    midi harmonie harmony harmonisation noteur solo soliste introduction refrain couplet \
    bourdon trompette trombone violon saxophone xylophone clarinette piccolo celeste \
    pont annulation articulation barbarie drehorgel leierkasten draaiorgel foxtrot tango polka \
    attaque adoucir legato oreille masquage psychoacoustique";

struct Section {
    page: &'static str,
    family: Option<Family>,
    reviewed: bool,
    heading: String,
    body: String,
}

impl Section {
    /// The headings under the page title. The title says the same thing for
    /// every section of the page, so it must not rank them.
    fn own_heading(&self) -> &str {
        self.heading
            .split_once(HEADING_LINK)
            .map_or("", |(_, own)| own)
    }
}

/// Knowledge for the system prompt, or nothing when the request is not about
/// music or organs. `organ` is the instrument and scale name of the open book.
pub(crate) fn block(topic: &str, organ: &str) -> String {
    let query = words::terms(topic);
    let subjects = words::terms(SUBJECTS);
    if !query
        .iter()
        .any(|word| subjects.iter().any(|subject| words::matches(word, subject)))
    {
        return String::new();
    }
    let mut families = families_in_text(topic);
    let named = !families.is_empty();
    if !named {
        families.extend(family_of_organ(organ));
    }
    let picked = pick(&query, &families, organ);
    if picked.is_empty() {
        return String::new();
    }

    let mut out =
        String::from("\nOrgan and arranging knowledge, from the French pages docs/connaissance:\n");
    match families.as_slice() {
        [] => out.push_str(
            "The organ family is not known. If the advice depends on it, ask which organ it is.\n",
        ),
        found => {
            let labels: Vec<_> = found.iter().map(|family| family.label()).collect();
            out.push_str(if named {
                "Family in the request: "
            } else {
                "Family guessed from the instrument name, to confirm with its registers: "
            });
            out.push_str(&labels.join("; "));
            out.push_str(".\n");
        }
    }
    for section in picked {
        out.push_str("\n### ");
        out.push_str(section.page);
        out.push_str(if section.reviewed {
            " (reviewed): "
        } else {
            " (not reviewed): "
        });
        out.push_str(&section.heading);
        out.push('\n');
        out.push_str(&section.body);
        out.push('\n');
    }
    out
}

fn pick(query: &[String], families: &[Family], organ: &str) -> Vec<Section> {
    let sections: Vec<Section> = PAGES
        .iter()
        .flat_map(sections)
        .filter(|section| {
            families.is_empty()
                || section
                    .family
                    .is_none_or(|family| families.contains(&family))
        })
        .collect();
    let headings: Vec<_> = sections
        .iter()
        .map(|section| words::terms(section.own_heading()))
        .collect();
    let bodies: Vec<_> = sections
        .iter()
        .map(|section| words::terms(&section.body))
        .collect();
    let weights = words::weights(query, &bodies);
    let organ = words::terms(organ);

    let mut opened = Vec::new();
    let mut ranked: Vec<(f64, usize)> = Vec::new();
    for (index, section) in sections.iter().enumerate() {
        // What the instrument imposes comes first on each family page.
        let opens = section
            .family
            .is_some_and(|family| families.contains(&family) && !opened.contains(&section.page));
        if opens {
            opened.push(section.page);
        }
        let own_scale = section.page == SCALES_PAGE
            && if section.own_heading() == ESTIMATED_SCALES {
                shared(&organ, &bodies[index]) >= 3
            } else {
                shared(&organ, &headings[index]) >= 2
            };
        let mut score = words::score(&weights, &bodies[index])
            + HEADING_FACTOR * words::score(&weights, &headings[index]);
        if section.family.is_some() && !families.is_empty() {
            score *= FAMILY_FACTOR;
        }
        if opens || own_scale {
            score = f64::INFINITY;
        }
        if score > 0.0 {
            ranked.push((score, index));
        }
    }
    ranked.sort_by(|left, right| right.0.total_cmp(&left.0));

    let mut kept = Vec::new();
    let mut size = 0;
    for (_, index) in ranked {
        let length = sections[index].body.chars().count();
        if kept.len() == MAX_PASSAGES {
            break;
        }
        if size + length > MAX_CHARS {
            continue;
        }
        size += length;
        kept.push(index);
    }
    let mut sections: Vec<Option<Section>> = sections.into_iter().map(Some).collect();
    kept.into_iter()
        .filter_map(|index| sections[index].take())
        .collect()
}

/// How many distinct words of `organ` are in `text`.
fn shared(organ: &[String], text: &[String]) -> usize {
    let mut found: Vec<&String> = organ.iter().filter(|word| text.contains(word)).collect();
    found.sort_unstable();
    found.dedup();
    found.len()
}

/// Families the person names. The words of the trade win over a maker's name,
/// because one maker built several kinds of organ.
fn families_in_text(text: &str) -> Vec<Family> {
    let folded = words::fold(text);
    let has = |names: &[&str]| names.iter().any(|name| folded.contains(name));
    let mut found = Vec::new();
    if has(&[
        "barbarie",
        "petit orgue",
        "petits orgues",
        "drehorgel",
        "leierkasten",
        "crank organ",
        "monkey organ",
    ]) || small_note_count(&folded)
    {
        found.push(Family::Small);
    }
    if has(&[
        "neerlandais",
        "hollandais",
        "straatorgel",
        "pierement",
        "dutch street",
    ]) {
        found.push(Family::DutchStreet);
    }
    if has(&[
        "foire",
        "manege",
        "fairground",
        "fair organ",
        "band organ",
        "kermis",
        "jahrmarkt",
        "kirmes",
        "karussell",
    ]) {
        found.push(Family::Fairground);
    }
    if has(&[
        "orgue de danse",
        "orgues de danse",
        "de danse",
        "dansorgel",
        "tanzorgel",
        "dance organ",
    ]) {
        found.push(Family::Dance);
    }
    if found.is_empty() {
        found.extend(family_of_maker(&folded));
    }
    found
}

fn family_of_organ(organ: &str) -> Option<Family> {
    let folded = words::fold(organ);
    if folded.contains("jazzband") {
        return Some(Family::Dance);
    }
    family_of_maker(&folded).or_else(|| {
        let small = [
            "ariston",
            "componium",
            "odin",
            "john smith",
            "erman",
            "raffin",
        ]
        .iter()
        .any(|name| folded.contains(name))
            || folded
                .split(|ch: char| !ch.is_alphanumeric())
                .any(is_small_count);
        if small {
            Some(Family::Small)
        } else if folded.contains("limonaire") && folded.contains("49") {
            Some(Family::Fairground)
        } else {
            None
        }
    })
}

fn family_of_maker(folded: &str) -> Option<Family> {
    let has = |names: &[&str]| {
        folded
            .split(|ch: char| !ch.is_alphanumeric())
            .any(|word| names.contains(&word))
    };
    if has(&["mortier", "decap", "bursens", "fasano", "gaudin"]) {
        Some(Family::Dance)
    } else if has(&[
        "gavioli",
        "marenghi",
        "bruder",
        "ruth",
        "wurlitzer",
        "frati",
    ]) {
        Some(Family::Fairground)
    } else {
        None
    }
}

/// `27 touches`, `20 notes`, `20er`: a count only names an organ next to one of
/// these words. A bare number can be a time or a track.
fn small_note_count(folded: &str) -> bool {
    let words: Vec<&str> = folded
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words
        .iter()
        .any(|word| word.strip_suffix("er").is_some_and(is_small_count))
        || words.windows(2).any(|pair| {
            is_small_count(pair[0])
                && ["touche", "note", "key", "toets", "tonstufe"]
                    .iter()
                    .any(|unit| pair[1].starts_with(unit))
        })
}

fn is_small_count(word: &str) -> bool {
    ["20", "24", "26", "27", "29", "31", "33"].contains(&word)
}

/// Cuts a page at its headings. Each section keeps the path of its headings, so
/// `Méthode` still says which organ it is about.
fn sections(page: &Page) -> Vec<Section> {
    let reviewed = page.text.lines().any(|line| line.starts_with(REVIEWED));
    let mut path: Vec<String> = Vec::new();
    let mut body = String::new();
    let mut out = Vec::new();
    let mut close = |path: &[String], body: &mut String| {
        let text = body.trim();
        let skipped = path
            .iter()
            .any(|heading| SKIPPED.contains(&heading.as_str()));
        if path.len() > 1 && !text.is_empty() && !skipped {
            out.push(Section {
                page: page.name,
                family: page.family,
                reviewed,
                heading: path.join(HEADING_LINK),
                body: text.to_string(),
            });
        }
        body.clear();
    };
    for line in page.text.lines() {
        let depth = line.chars().take_while(|ch| *ch == '#').count();
        if (1..=3).contains(&depth) && line[depth..].starts_with(' ') {
            close(&path, &mut body);
            path.truncate(depth - 1);
            path.push(line[depth..].trim().to_string());
        } else if !line.starts_with(REVIEW_LINE) && !is_link_definition(line) {
            body.push_str(&without_links(line));
            body.push('\n');
        }
    }
    close(&path, &mut body);
    out
}

fn is_link_definition(line: &str) -> bool {
    line.starts_with('[') && line.contains("]: ")
}

/// Keeps the words of a Markdown link and drops its address.
fn without_links(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find('[') {
        let Some(end) = rest[start..].find(']').map(|at| start + at) else {
            break;
        };
        out.push_str(&rest[..start]);
        out.push_str(&rest[start + 1..end]);
        let after = &rest[end + 1..];
        rest = match after.chars().next() {
            Some('(') => after_closing(after, '(', ')'),
            Some('[') => after_closing(after, '[', ']'),
            _ => after,
        };
    }
    out.push_str(rest);
    out
}

fn after_closing(text: &str, open: char, close: char) -> &str {
    let mut depth = 0_usize;
    for (at, ch) in text.char_indices() {
        if ch == open {
            depth += 1;
        } else if ch == close {
            depth -= 1;
            if depth == 0 {
                return &text[at + ch.len_utf8()..];
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{block, sections, without_links, Family, MAX_CHARS, PAGES, REVIEW_LINE};

    fn has_page(text: &str, page: &str) -> bool {
        text.contains(&format!("### {page} ("))
    }

    #[test]
    fn every_page_has_sections_and_a_review_line() {
        for page in PAGES {
            assert!(
                page.text.lines().any(|line| line.starts_with(REVIEW_LINE)),
                "{}",
                page.name
            );
            let sections = sections(page);
            assert!(!sections.is_empty(), "{}", page.name);
            for section in sections {
                assert!(!section.body.contains("http"), "{}", section.heading);
                assert!(
                    section.body.chars().count() < MAX_CHARS / 2,
                    "{} is too long to retrieve",
                    section.heading
                );
            }
        }
    }

    #[test]
    fn each_family_gets_its_own_page_in_four_languages() {
        let cases = [
            (
                "arranger une valse pour un orgue de danse",
                "orgues-de-danse",
            ),
            ("arrange a waltz for a dance organ", "orgues-de-danse"),
            ("een wals arrangeren voor een dansorgel", "orgues-de-danse"),
            (
                "einen Walzer für eine Tanzorgel arrangieren",
                "orgues-de-danse",
            ),
            (
                "arranger une marche pour un orgue de foire",
                "orgues-de-foire",
            ),
            ("arrange a march for a fairground organ", "orgues-de-foire"),
            (
                "een mars arrangeren voor een kermisorgel",
                "orgues-de-foire",
            ),
            (
                "einen Marsch für eine Jahrmarktsorgel arrangieren",
                "orgues-de-foire",
            ),
            (
                "arranger pour un orgue de Barbarie 27 touches",
                "petits-orgues",
            ),
            ("arrange a tune for a 20 note crank organ", "petits-orgues"),
            (
                "Melodie für eine 20er Drehorgel arrangieren",
                "petits-orgues",
            ),
            ("tegenzang op een straatorgel", "orgue-de-rue-neerlandais"),
        ];
        for (question, page) in cases {
            let text = block(question, "");
            assert!(has_page(&text, page), "{question}\n{text}");
            for other in PAGES.iter().filter(|other| other.family.is_some()) {
                assert!(
                    other.name == page || !has_page(&text, other.name),
                    "{question} also got {}",
                    other.name
                );
            }
        }
    }

    #[test]
    fn the_open_organ_gives_the_family() {
        let text = block("propose un arrangement", "84 Limonaire Jazzbandophone");
        assert!(text.contains(Family::Dance.label()), "{text}");
        assert!(has_page(&text, "orgues-de-danse"), "{text}");
        assert!(text.contains("› 84 Limonaire Jazzbandophone"), "{text}");
        assert!(text.contains("› Méthode ›"), "{text}");

        let text = block("propose un arrangement", "27 / 29 Flutes");
        assert!(text.contains(Family::Small.label()), "{text}");
    }

    #[test]
    fn the_request_wins_over_the_open_organ() {
        let text = block(
            "comment arranger pour un orgue de foire ?",
            "27 / 29 Flutes",
        );
        assert!(text.contains(Family::Fairground.label()), "{text}");
        assert!(!has_page(&text, "petits-orgues"), "{text}");
    }

    #[test]
    fn an_ambiguous_organ_asks_for_the_family() {
        let text = block("propose un contre-chant", "52 Limonaire Fournier");
        assert!(text.contains("family is not known"), "{text}");
        assert!(text.contains("› 52 Limonaire Fournier"), "{text}");
    }

    #[test]
    fn an_estimated_scale_brings_its_warning() {
        for organ in [
            "89 Gavioli 9085 Concert 89 Gavioli",
            "112 Gavioli Preston Concert",
            "52 Bruder 107 Concert",
            "98 Marenghi Hollycombe Concert",
        ] {
            let text = block("propose un arrangement", organ);
            assert!(text.contains(super::ESTIMATED_SCALES), "{organ}\n{text}");
        }
        for organ in ["52 Limonaire Fournier", "49 Limonaire 49 Limonaire"] {
            let text = block("propose un arrangement", organ);
            assert!(!text.contains(super::ESTIMATED_SCALES), "{organ}\n{text}");
        }
    }

    #[test]
    fn a_comparison_gets_both_families() {
        let text = block(
            "quelle différence entre un orgue de foire et un orgue de danse ?",
            "",
        );
        assert!(has_page(&text, "orgues-de-foire"), "{text}");
        assert!(has_page(&text, "orgues-de-danse"), "{text}");
    }

    #[test]
    fn a_studio_operation_gets_no_page() {
        for question in [
            "exporte le carton en WAV",
            "ajoute un trou piste 0 à 20 secondes",
            "fusionne les chevauchements",
            "ouvre le carton 89 Gavioli",
            "liste les instruments",
            "oui",
        ] {
            assert_eq!(block(question, "89 Gavioli 9085 Concert"), "", "{question}");
        }
    }

    #[test]
    fn the_missing_note_question_reaches_the_table() {
        for question in [
            "que faire d'une note absente dans la mélodie ?",
            "a note is missing in the melody, what can I do?",
            "In der Melodie fehlt eine Note",
        ] {
            let text = block(question, "");
            assert!(
                text.contains("› Traiter une note absente"),
                "{question}\n{text}"
            );
        }
    }

    #[test]
    fn the_repetition_question_reaches_the_minima() {
        let text = block("à quelle vitesse puis-je répéter une note ?", "");
        assert!(text.contains("› Répétition et ponts"), "{text}");
    }

    #[test]
    fn the_attack_question_reaches_the_hearing_page() {
        for question in [
            "comment faire oublier les attaques franches ?",
            "how can I soften the attack of a chord?",
            "hoe kan ik de aanslag verzachten?",
            "Wie kann ich den Anschlag weicher machen?",
            "que dit la psycho-acoustique ?",
        ] {
            let text = block(question, "");
            assert!(has_page(&text, "psychoacoustique"), "{question}\n{text}");
        }
    }

    #[test]
    fn links_keep_their_words_only() {
        assert_eq!(
            without_links("selon [Müller][m] et [la page](a%20(b).md), fin"),
            "selon Müller et la page, fin"
        );
        assert_eq!(without_links("sans lien"), "sans lien");
    }
}
