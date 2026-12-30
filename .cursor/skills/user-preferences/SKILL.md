---
name: user-preferences
description: >-
  Keeps APrint Studio settings in one preferences document that survives added
  fields and newer schemas. Use when adding, reading, or saving a user
  preference in aprint-studio, or when changing --language, the saved
  interface language, or the preferences file.
---

# User preferences

Saved settings live in `crates/aprint-studio/src/preferences.rs`. The book window and a standalone instrument editor each call `preferences::begin_session` before the first frame. An instrument editor opened inside the studio uses that same session.

The interface language is the first setting. `--language en|fr|nl|de` overrides the saved language for that launch and is written back. The language menu calls `i18n::set_language`, which saves the same way. On the desktop, with no file and no flag, the language is English. In the browser, with no saved language, the studio follows `navigator.languages`. A detected language is not written until the person chooses one in the Language menu.

## Where it is stored

Native: `$XDG_CONFIG_HOME/aprint-studio/preferences.json`. When `XDG_CONFIG_HOME` is unset or empty, `$HOME/.config/aprint-studio/preferences.json`.

Web: `localStorage` key `aprint-studio.preferences`. Same JSON.

The directory is created on the first save. A launch that changes nothing does not write the file.

## Document

A single JSON object:

```json
{
  "aprint.chrome_labels": "1,1",
  "language": "fr",
  "schema": 1
}
```

`schema` is the count of migrations this document has been through. `SCHEMA` in `preferences.rs` is the count this build knows. `language` is `en`, `fr`, `nl`, or `de`, the same codes as `Language::code`. The in-memory enum number stays in the process and is never written.

`aprint.chrome_labels` is command labels, then tool labels, each `1` or `0`. `ChromeLabels::parse` is the reader. A missing or unreadable value keeps both labels visible.

`reference_edge` is whether the book draws the reference edge at the start of the strip. A missing or unreadable value keeps the mark shown.

`toolbar_exports` is whether Export Ogg, Export movie, and Export PDF sit on the book toolbar. A missing or unreadable value keeps them shown. The File menu keeps those commands either way.

`recent_books`, `recent_instrument_folders`, and `recent_instruments` are arrays of path strings, newest first, at most ten. A missing or unreadable value is an empty list. A successful open or save on the desktop puts that path at the front.

`last_book_folder`, `last_midi_folder`, and `last_export_folder` are the folders of the last book opened or saved, the last MIDI file imported, and the last WAV, Ogg, movie, or PDF exported through the desktop file window, as path strings. A missing or unreadable value, or a folder that is gone, lets the system pick the starting folder.

`ai_max_steps` is how many tool rounds the assistant may take before it must answer. A missing or unreadable value is 24. The stored number is clamped to 4 through 64.

`assistant_shown` is whether the assistant panel is open. A missing or unreadable value keeps the panel shown. The panel still stays closed at startup while the assistant is off.

`reload_last_instrument_folder` is whether the desktop studio reopens the newest recent instrument folder at startup. A missing or unreadable value keeps the reload on. `--repository` still wins for that launch.

`mcp_enabled` is whether the desktop studio starts the MCP listener by itself. A missing or unreadable value keeps it off. `--mcp` still starts it for one session. A run with `--mcp-stdio` reads the settings and never writes them.

## Rules

- Read a known key with its own function. A missing key or a value of the wrong shape returns that setting's default. Leave the stored value as it is until a setter replaces it.
- Insert only the key you set. Leave every other key, including keys this build does not know, in the object and write them back.
- Leave a `schema` greater than `SCHEMA` at that number.
- Leave a `schema` that is not an integer as it is. Still read the known keys you understand.
- Leave a file that is not a JSON object, or that cannot be read, untouched. The session uses defaults. Startup continues.
- Add a setting by adding a key with a default. That does not bump `SCHEMA`.
- Bump `SCHEMA` by one only when an old shape cannot be read by the new reader. Append one function to `MIGRATIONS`. The function reads schema `n` and moves data. The loader writes the new `schema` number. Copy a renamed value and leave the old key in place.
- Store stable codes. Adding a language means a new entry in `Language::code`, `Language::from_code_str`, `Language::CODES`, and `Language::ALL`, plus the four catalog columns. Do not persist the enum discriminant.
- Change a setting through `Preferences` and `preferences::update` (or `i18n::set_language` for the language). A widget does not write the file itself.

`MIGRATIONS.len()` is asserted equal to `SCHEMA`. Adding a step without bumping, or bumping without a step, fails to compile.

## Tests for a new setting

Add them next to the language tests in `preferences.rs`:

- Absent key returns the default and does not insert the key.
- A wrong JSON type returns the default, and the stored value remains until the setter runs.
- After the setter, a sibling unknown key is still present.
- A document with `schema` greater than `SCHEMA` still has that schema and its unknown keys after the setter and a save.

```bash
cargo test -p aprint-studio --lib preferences::
cargo test -p aprint-studio --bin aprint-studio language_flag
```
