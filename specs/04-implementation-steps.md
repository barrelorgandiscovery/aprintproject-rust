# Implementation steps

Binding choices are in [Rules](00-rules.md). Checkers use the Java 1% gap and treat an endpoint touch as an overlap. Extensions are Cargo features, on by default, and the first cut does not add an extension crate.

Each phase ends with a command that passes or a window that does the thing named in its exit line. A later phase can start only when the previous exit is true. Crates are added in the phase that first needs them, not all on day one.

The first cut is phases 0 through 8, then the feature hook below. Phases 9 and after start when an extension is actually implemented.

The Java tree stays the reference for file bytes and for behavior. When a rule is unclear, a fixture from `aprint-core` wins over a guess.

## Phase 0 — workspace

Create the Cargo workspace, `aprint-kernel` with empty modules, `tracing` and `thiserror` at the workspace level, and a CI entry that runs `cargo test --workspace`. No GUI.

**Exit.** `cargo test --workspace` passes.

## Phase 1 — kernel

Implement `units`, `scale`, `book`, `check`, `command`, `geom` as in [Crates](03-crates.md).

Tests, all in `aprint-kernel`:

- add and remove holes, order on a track, query by time range, query by point;
- shift an event and find it at the new time;
- `Book` equality after a clone;
- checkers: hole shorter than the scale minimum, gap shorter than the minimum, two holes overlapping on one track;
- `time_to_mm` / `mm_to_time` on a scale whose speed is not 1.

**Exit.** Those tests pass. Nothing in the crate opens a file.

## Phase 2 — formats

Add `aprint-formats`. Read and write `.gamme` v6. Read v0 through v5 with one fixture each (a minimal file per version is enough; full libraries are unnecessary). Read book XML for all four namespaces, write 2016, write 2010.

Tests load a fixture, write it back, read it again, and compare the `Book`. One test opens the 2016 writer’s output with the field list from `VirtualBook2016.xsd` (namespace, holes, events, embedded scale).

**Exit.** Round-trip tests pass for gamme v6 and for book XML 2016 and 2010. Older gamme and XML fixtures load without error.

## Phase 3 — MIDI

`midi::import` and `midi::export` in `aprint-formats`.

Import takes a transposition, builds holes on the scale’s note tracks, and returns notes that hit no track. Tempo and time-signature meta events become `Event::Tempo` and `Event::Signature`. KAR lyric events are ignored.

A small MIDI fixture with two notes, one of them outside the scale, is the test.

**Exit.** Import then export then import yields the same holes for the notes that had a track.

## Phase 4 — play from the command line

Add `aprint-playback` and `aprint-cli`.

```
aprint play book.xml --instrument path/to/instrument
aprint check book.xml
aprint export-wav book.xml out.wav
aprint export-midi book.xml out.mid
```

`play` uses the SoundFont backend, prints the position, and stops on the flag. `export-wav` renders the same backend into `hound` without opening a device, so the test can run headless: a short book produces a WAV whose duration matches the last hole and whose peak is non-zero.

The MIDI-port backend is the same trait with `midir`. It is wired in this phase behind `--midi-port`, and covered by a test that uses a virtual port when the OS provides one. The SoundFont test is the one that must pass in CI.

**Exit.** `aprint check` reports a known short hole. `aprint export-wav` writes a non-silent file from a fixture. `cargo test --workspace` still has no display and no audio device.

## Phase 5 — see the book

Add `aprint-studio` and `aprint-app`. Open one book. Draw tracks and holes from `geom` and the visible-range query. Pan, zoom, fit, time ruler in minutes and seconds. Play and stop call the `Player` from phase 4. The playhead reads `position()` on the UI frame.

**Exit.** A book opened from the CLI fixture is visible, and play moves the playhead. This is checked by running the app on a fixture and using it: open, zoom, play, stop.

## Phase 6 — edit

Selection, select all, copy, paste, delete. Commands from phase 1 go through the undo stack. Transpose. Overlap search and the checkers populate an error list; choosing an error selects the hole and scrolls it into view. Save writes 2016. Save-as-2010 calls `write_2010`.

Dirty state is a non-empty undo change since the last save.

**Exit.** Edit a hole, undo, save, and `aprint check` on the saved file sees the edit. Reload in the sense of the phase 2 round-trip.

## Phase 7 — scales and instruments

Add `aprint-repository`. First launch asks for the personal folder (or accepts the folder flag). List the instruments in that folder, filter by name, and open a book on a chosen instrument so phase 4 playback has the SoundFont built from its bundle. A scale viewer shows tracks, pipe stops, and constraints. Editing a scale writes `.gamme` version 6.

Shipped scales are a directory of `.gamme` files copied into the repo and installed beside the binary. “Restore shipped scales” copies that directory back into the personal folder.

**Exit.** The CLI `play` command accepts `--folder` and an instrument name, and resolves the SoundFont built from that instrument’s bundle. The studio lists the same instruments.

## Phase 8 — book commands

Implement the operations that the shipped scripts perform.

Three of them change the book and are `Command` values, with a kernel test each:

- set a tempo event;
- convert holes onto another scale (notes with no target track are reported, same rule as MIDI import);
- merge overlapping holes on a track.

The color script does not change the book. It paints one overlay per pitch name. The studio computes that overlay from `TrackDef::Note` and draws it. A test checks that a MIDI note 60 (C4) lands on the C layer. The book bytes are unchanged.

Menu entries call these operations. No script engine yet.

**Exit.** The three command tests pass. The studio runs merge-overlaps on a fixture and undo restores the two holes. Toggling note colors leaves the saved file identical.

## Feature hook — end of the first cut

Add the extension registry on `aprint-host` and `load_extensions` on `aprint-app`.

`load_extensions` is a function of `#[cfg(feature = "...")]` lines. With no extension crate yet, the default feature set is empty and the function registers nothing. A test registers a fake extension through the host API and reads it back, which is the loading path the real crates will use.

When the first real extension arrives, its feature is added to `default` in the same change as the crate.

**Exit.** `cargo test --workspace` passes. The studio runs with an empty registry. The test shows a registered extension id.

## Phase 9 — book scripts

After the first cut. Follow [Book scripts](07-book-scripts.md). Add `aprint-script` only in that work, and add its feature to `default` in the same change.

The engine is the Lua state already in `aprint-pipeline` ([Script engine](05-script-engine.md)). A book script is `scripts/*.lua` in the repository that holds the instruments. The book dock edits and runs the text on a copy of the open book. A successful `replace_holes` or `replace_selection` is one undo step on the session thread. `window_open` queues a new book and leaves this window unchanged unless the script also returned a replace. A script that fails, times out at 5 seconds, or is stopped leaves the book unchanged.

The three example files (`Shift holes.lua`, `Short holes.lua`, `Merge overlaps.lua`) are committed under `data/repository/scripts/`.

**Exit.** `aprint script` on `Merge overlaps.lua` and a two-hole fixture matches the phase 8 merge test. Undo in the book window restores the holes after Shift holes.

## Phase 10 — search

Add `aprint-search`. Index the work folder’s books (name, notes, metadata, instrument name). The welcome screen queries the index. Rebuild the index off the UI thread and publish the table on the UI thread.

**Exit.** A fixture folder with two books returns the one whose name matches the query, from a test that does not open a window.

## Phase 11 — punch

Add `aprint-punch`.

1. Build a punch plan from a book and machine parameters. Visitors for range and statistics, ported in behavior from the Java plan types (`PunchPlan`, `PunchCommand`, `DisplacementCommand`, `CutToCommand`, `HomingCommand`).
2. Write laser G-code and a CAD export to files. Tests compare text against fixtures lifted from `aprint-machine-control` tests.
3. Show the trajectory on the book view.
4. Open a serial port and stream GRBL, with the status parser covered by the same cases as the Java GRBL tests.
5. A `perfo` binary does steps 1–4 without the studio, which is what `PerfoCommander` is.

**Exit.** G-code fixture test passes before any serial port is opened. The serial step is done when the status parser tests pass; a physical machine is not part of the exit.

## Phase 12 — MCP

Add `aprint-mcp` with the three tools in [Agent access](09-agent-access.md). Default off. Bind `127.0.0.1` and port 9090. Stdio transport uses the same handlers.

The studio first grows a command catalog and a desk snapshot, so the menus and MCP call the same ids. Then the crate is added.

Tests: with the flag unset, nothing listens; `query` with no open book is an error; `command` with `edit.merge` changes the session book and undo restores it; `query` of the desk names the open windows; `view` of `studio` returns the desk, and with `include_image` a PNG of that window; shutdown closes the port.

**Exit.** Those tests pass. The studio launched with the flag answers `query` of the library on loopback.

## Phase 13 — after the studio

Taken one crate at a time, each with its own exit test, in the order a user asks for them:

1. **Warehouse** — download and update instruments into the personal folder.
2. **Pipeline** — a graph of the functions already in the kernel and formats (MIDI in, mux, demux, script, open document).
3. **Paper** — `aprint-print` writes a PDF of the printed book, one page per slice, at 100% (`export-pdf` and File → Export PDF). A wider carton is refused.
4. **Audio files beyond WAV** — Ogg Vorbis is in place (`export-ogg`, BSD-3 `vorbis-enc`). MP3 still waits on the LAME license line in [Libraries](02-libraries.md).
5. **Scan** — folder of images, then a camera, merge into one strip.
6. **Recognition** — follow [Recognition](functionnalities/recognition.md). The kernel imagery types, the `.bookimage` reader and writer, native H.264 frames, and [F-78](functionnalities/recognition.md) are in place: Tools → Book image writes a strip and opens an empty book with that strip behind the tracks. Still ahead are a command that attaches any existing `.bookimage`, WebCodecs for the wasm studio, hole recognition on the strip [F-78](functionnalities/recognition.md) wrote, and the `aprint-recognition` crate. That crate starts only after the bake-off gate in the recognition document accepts a method. The standalone trainer is already a binary of the studio. Contribution files under `~/aprint_contributions` are opt-in through `APRINT_CONTRIBUTIONS` and are not copied into the repository. The check is a book opened in the phase 5 view, with the photograph or the straightened video behind the holes and those holes still editable.
7. **Video** — a movie of playback is in place (`export-movie` and File → Export movie). The picture is the scrolling book at 25 frames per second for the book length plus 3 seconds. A `.mp4` is AV1 and Opus. A `.mov` is JPEG frames and the WAV audio.

## Working agreements

- Domain changes land with a test in the same phase.
- A fixture that encodes a file format lives in `aprint-formats` and is read in CI. No absolute path under a home directory.
- The GUI phase is verified by using the window (open, edit, play, save), not by a screenshot alone.
- `cargo test --workspace` stays free of a display, a sound card, and a serial port. Device tests are marked and skipped when the device is absent.
- The kernel’s public types stay free of egui, cpal, and tokio. If a phase seems to need one of those inside `aprint-kernel`, the type belongs in a crate further out.
