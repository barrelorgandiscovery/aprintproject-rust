# Conception rules

These rules are binding. They record the choices made after the first review. The other documents in this folder describe the product and the plan. When they disagree with this file, this file wins.

## First cut

The first implementation follows the phases in [Implementation steps](04-implementation-steps.md) through the studio, and stops once Cargo features can include an extension.

In that cut the program can:

- read and write `.gamme` and book XML;
- import and export MIDI;
- play a book and export WAV from the command line;
- show the book, edit it with undo, check it, and save it;
- open a personal folder of scales and instruments.

The cut ends when `aprint-host` has an extension registry and `aprint-app` loads extensions with Cargo features. No extension crate is created in that cut.

Scripts, search, punch, MCP, scan, recognition, the model editor, video, and the online warehouse stay later work. Each one starts by adding its crate under the rules below.

## Extensions

Loading is compile-time only.

- An extension is a crate that implements the `Extension` trait in `aprint-host`.
- The crate is added when that extension is implemented, and not before. The first cut ships the registry and the feature hook, with an empty feature list.
- `aprint-app` is the only crate that names extensions. It registers each one under `#[cfg(feature = "...")]`.
- Each extension is its own Cargo feature, and that feature is an optional dependency on the extension crate.
- Every extension feature that exists is part of the default feature set. A normal build links all of them. `--no-default-features` builds the studio with the registry empty.
- The kernel, the formats, playback, the repository, and the studio do not depend on an extension crate.
- There is no runtime discovery: no jar, no `dlopen`, no Wasm loader. A dynamic loader would be a new conception, written here before any code.

The trait carries ids and labels. It does not receive an egui context. A screen an extension needs is a `Panel` implemented in `aprint-app`, beside the `cfg` that registers the extension. The extension crate itself stays free of egui, so the command-line tool can call it.

Linking a feature and starting a service are separate. When the MCP crate exists, the default build includes it. The listener still binds only when the process is asked to, on `127.0.0.1`, on the single port recorded in [Crates](03-crates.md).

## Agent access

The MCP server exposes the open session and the studio desk. The desk is the named windows, the focused window, the active tool, the selection, the playhead, the status line, and the open dialogs. The server lists those names, focuses a window, scrolls the book, highlights a named control or hole, and can return a picture of a named window. It does not walk widgets, read control properties, or click by pixel.

Operations go through the same command ids the menus call. The tool list stays three names: `query`, `command`, and `view`. A new window adds command ids. It does not add a tool. Reads that need no filter are MCP resources. The longer layout is [Agent access](09-agent-access.md).

## Checkers

The kernel checkers match the Java checkers in `aprint-core`.

Units follow `Scale.mmToTime` and `Scale.timeToMM`:

- millimetres to microseconds: `(mm / speed_mm_s * 1_000_000)` truncated toward zero, the same cast as Java `(long)`;
- microseconds to millimetres: `time_us as f64 * speed_mm_s / 1_000_000`.

**Hole too short.** `time_to_mm(hole.length) < minimum`. The minimum comes from `ConstraintMinimumHoleLength` and is in millimetres. Equal to the minimum is allowed.

**Gap too short.** Let `min` be `ConstraintMinimumInterHoleLength` in millimetres. The window length is `mm_to_time(min - min * 0.01)`, the 1% shortening in `InterHoleMinLength`. The search window starts one microsecond after the hole ends, on that hole’s track only. Any hole that intersects the window is reported together with the hole under test.

**Overlap.** Same rule as `Hole.isIntersect`. Two holes overlap when they share a track and it is false that `a.start > b.start + b.length` or `a.start + a.length < b.start`. A hole that ends on the same microsecond the next one starts overlaps. `OverlappingHole` reports a hole when the search on its own track and its own time span returns more than the hole itself.

Checkers are pure functions of a book. They return the hole ids and the time of the issue.

## Files

Writing a scale always emits `.gamme` version 6. Reading accepts versions 0 through 6.

The note name in the file is an octave away from the MIDI number stored on the track, from version 2 onward (`ScaleParserV6` adds 12 on read, `ScaleIO.writeGamme` writes `midiLibelle(note - 12)`):

| File version | MIDI number stored on the track |
|---|---|
| 0 and 1 | `midiCode(label)` |
| 2, 3, 4, 5, 6 | `midiCode(label) + 12` |

`midiCode` / `midiLibelle` follow `MidiHelper`: C is 0, octave is `code / 12`, so MIDI 60 is the label `C5`.

Book XML read accepts the 2010, 2012, 2014, and 2016 namespaces. The normal save writes 2016. “Save as old version” writes 2010. A round-trip test compares holes, events, and scale fields. It does not compare XML bytes.

Note colors from the shipped “Ajouter des Couleurs” script are a display overlay, one layer per pitch name. They are not stored on the hole and they are not written into the book file.

## Model

- A hole is immutable: track, start, length. The book owns it under a `HoleId`.
- Changing an event’s time removes it from the ordered map and inserts it at the new time.
- `Scale` and `Book` compare by value.
- Undo stores commands that apply and revert. It does not snapshot the whole book.
- Playback stop is a flag. The audio thread publishes a position. The studio reads that position on its own frame and hit-tests there.
