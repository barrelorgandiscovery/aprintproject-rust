//! The scripting reference headings are the Lua names `script.rs` registers.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

#[test]
fn reference_headings_match_the_bound_names() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let script =
        fs::read_to_string(root.join("crates/aprint-pipeline/src/script.rs")).expect("script.rs");
    let model =
        fs::read_to_string(root.join("crates/aprint-pipeline/src/model.rs")).expect("model.rs");
    let reference = root.join("docs/scripting/src/reference");
    let functions = fs::read_to_string(reference.join("functions.md")).expect("functions.md");
    let objects = fs::read_to_string(reference.join("objects.md")).expect("objects.md");
    let types = fs::read_to_string(reference.join("types.md")).expect("types.md");

    let bound = bound_names(&script);
    let documented = headings(&functions)
        .union(&headings(&objects))
        .cloned()
        .collect();
    assert_eq!(
        bound,
        documented,
        "bound names and reference headings diverged.\n\
         in script.rs only: {}\n\
         in functions.md or objects.md only: {}",
        only(&bound, &documented),
        only(&documented, &bound),
    );

    let port_types = data_type_names(&model);
    let type_headings = headings(&types);
    assert_eq!(
        port_types,
        type_headings,
        "port types and reference/types.md diverged.\n\
         in DataType::parse only: {}\n\
         in types.md only: {}",
        only(&port_types, &type_headings),
        only(&type_headings, &port_types),
    );

    for lang in ["fr", "de", "nl"] {
        let translated = root.join("docs/l10n").join(lang).join("src/reference");
        for page in ["functions.md", "objects.md", "types.md"] {
            let text = fs::read_to_string(translated.join(page))
                .unwrap_or_else(|_| panic!("{lang} reference/{page}"));
            let english = match page {
                "functions.md" => &functions,
                "objects.md" => &objects,
                "types.md" => &types,
                _ => unreachable!(),
            };
            let left = headings(english);
            let right = headings(&text);
            assert_eq!(
                left,
                right,
                "{lang} reference/{page} headings diverged from the English book.\n\
                 in English only: {}\n\
                 in {lang} only: {}",
                only(&left, &right),
                only(&right, &left),
            );
        }
    }
}

/// Globals registered with `create_function`, and userdata `add_method` names.
fn bound_names(source: &str) -> BTreeSet<String> {
    let lines: Vec<&str> = source.lines().collect();
    let mut names = BTreeSet::new();
    for (index, line) in lines.iter().enumerate() {
        if let Some(name) = standalone_string(line) {
            let window = lines
                .iter()
                .skip(index)
                .take(5)
                .copied()
                .collect::<Vec<_>>()
                .join("\n");
            if window.contains("create_function") {
                names.insert(name);
            }
        }
        if let Some(name) = method_name(line) {
            names.insert(name);
        } else if line.trim_start().starts_with("methods.add_method(") {
            for follow in lines.iter().skip(index + 1).take(3) {
                if let Some(name) = standalone_string(follow) {
                    names.insert(name);
                    break;
                }
            }
        }
    }
    names
}

fn standalone_string(line: &str) -> Option<String> {
    let line = line.trim().strip_suffix(',')?.trim();
    let name = line.strip_prefix('"')?.strip_suffix('"')?;
    if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !name.is_empty() {
        Some(name.to_string())
    } else {
        None
    }
}

fn method_name(line: &str) -> Option<String> {
    let line = line.trim();
    let rest = line.split("add_method(\"").nth(1)?;
    let name = rest.split('"').next()?;
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

fn data_type_names(source: &str) -> BTreeSet<String> {
    source
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let rest = line.strip_prefix('"')?;
            let (name, after) = rest.split_once('"')?;
            after
                .trim_start()
                .starts_with("=> Self::")
                .then(|| name.to_string())
        })
        .collect()
}

/// Headings written as `## \`name\`` or `### \`name\``.
fn headings(markdown: &str) -> BTreeSet<String> {
    markdown
        .lines()
        .filter_map(|line| {
            let rest = line.trim().trim_start_matches('#').trim_start();
            if line.trim_start().starts_with('#') {
                let name = rest.strip_prefix('`')?.split('`').next()?;
                if name.is_empty() {
                    None
                } else {
                    Some(name.to_string())
                }
            } else {
                None
            }
        })
        .collect()
}

fn only(left: &BTreeSet<String>, right: &BTreeSet<String>) -> String {
    left.difference(right)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ")
}
