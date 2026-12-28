---
name: scripting-docs
description: >-
  Keeps the APrint scripting reference and tutorial aligned with the Lua
  names registered in aprint-pipeline. Use when adding, renaming, or removing
  a script function, userdata method, or port type, or when editing script.rs,
  a model-editor script box, a book script, mlua bindings, or docs/scripting.
---

# Scripting docs

The English book is `docs/scripting`. The binding test reads its reference headings. French, German, and Dutch are `docs/l10n/fr`, `docs/l10n/de`, and `docs/l10n/nl`. The published site opens the French book. English, German, and Dutch follow, in that order.

Search is mdBook’s search. The tutorial is `src/tutorial` in each book. The reference is `src/reference`.

Bound names live in two pages, as headings `` ## `name` `` or `` ### `name` ``:

- `reference/functions.md` — globals registered with `create_function` in `crates/aprint-pipeline/src/script.rs`
- `reference/objects.md` — `add_method` names on hole, holes, book, and scale

Port types live in `reference/types.md`, one heading per `DataType::parse` arm in `crates/aprint-pipeline/src/model.rs`.

The book console contract lives in `reference/book-console.md`. Those headings are not required to be registered yet.

## When the binding changes

1. Update the heading and the paragraph under it in the English book, and the same heading’s paragraph in French, German, and Dutch, in the same change as `script.rs` or `DataType::parse`. Lua names, error sentences in backticks, and fenced code stay as they are. Prose uses the studio words from the i18n skill.
2. Update the tutorial page that calls the name, in each language, when the call shape or the return value changed.
3. A name that moves from the book console into `script.rs` gets a heading in `functions.md` or `objects.md`. Leave the console page if the book dock still needs it.
4. Run:

```bash
cargo test -p aprint-pipeline --test script_reference
```

The test fails when a bound name has no heading, when a heading on those two pages is not bound, or when a port type heading drifted.

5. Say in the page whether a script box can call it today. `book_holes` returns a holes value with `count()` only. Walking holes is `book:holes()`, and that method is registered for a script box. `replace_holes` is a book-script return key. A script box does not apply it.

## The assistant's notes

`crates/aprint-assistant/corpus/scripting.md` gives the assistant the script rules, the functions, and tested scripts. When a name or a return key changes, update that page too, then run:

```bash
cargo test -p aprint-assistant --test scripting_notes
```

The test runs every Lua block and builds the JSON graph of the page.

## Read the site

```bash
mdbook serve docs/l10n/fr
mdbook serve docs/scripting
```

`scripts/build-docs-site.sh` writes the published site to `site/`. French is `site/scripting`. English is `site/en/scripting`. German is `site/de/scripting`. Dutch is `site/nl/scripting`. Do not commit `site/` or an mdBook `book/` directory.
