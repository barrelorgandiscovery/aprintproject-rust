---
name: scripting-docs
description: >-
  Keeps the APrint scripting reference and tutorial aligned with the Lua
  names registered in aprint-pipeline. Use when adding, renaming, or removing
  a script function, userdata method, or port type, or when editing script.rs,
  a model-editor script box, a book script, mlua bindings, or docs/scripting.
---

# Scripting docs

The site source is `docs/scripting`. Search is mdBook’s search. The tutorial is `docs/scripting/src/tutorial`. The reference is `docs/scripting/src/reference`.

Bound names live in two pages, as headings `` ## `name` `` or `` ### `name` ``:

- `reference/functions.md` — globals registered with `create_function` in `crates/aprint-pipeline/src/script.rs`
- `reference/objects.md` — `add_method` names on hole, holes, book, and scale

Port types live in `reference/types.md`, one heading per `DataType::parse` arm in `crates/aprint-pipeline/src/model.rs`.

The book console contract lives in `reference/book-console.md`. Those headings are not required to be registered yet.

## When the binding changes

1. Update the heading and the paragraph under it in the same change as `script.rs` or `DataType::parse`.
2. Update the tutorial page that calls the name, when the call shape or the return value changed.
3. A name that moves from the book console into `script.rs` gets a heading in `functions.md` or `objects.md`. Leave the console page if the book dock still needs it.
4. Run:

```bash
cargo test -p aprint-pipeline --test script_reference
```

The test fails when a bound name has no heading, when a heading on those two pages is not bound, or when a port type heading drifted.

5. Say in the page whether a script box can call it today. `book_holes` returns a holes value with `count()` only. Walking holes is `book:holes()`, and that method is registered for a script box. `replace_holes` is a book-script return key. A script box does not apply it.

## Read the site

```bash
mdbook serve docs/scripting
```

`mdbook build docs/scripting` writes `docs/scripting/book/`. Do not commit that directory.
