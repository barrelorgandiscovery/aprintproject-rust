# Crate layout

Workspace members live under `crates/`. Dependencies point inward: a crate may use the ones above it in the list below, and the kernel uses none of the others.

The first cut builds every crate in the first diagram, including the studio and the empty feature hook in `aprint-app`. The crates in the second diagram are added later, one when that extension is implemented, as default features of `aprint-app`. See [Rules](00-rules.md).

```
aprint-app            feature hook and, later, the only crate that names extensions
  aprint-studio       egui book canvas, editors, options
  aprint-cli          check, play, export wav, ogg, midi, a movie, and a PDF of the printed book
  aprint-playback     SoundFont and MIDI-port players
  aprint-repository   personal folder of scales and instruments
  aprint-formats      .gamme, book XML, MIDI files
aprint-host           open documents, undo, extension registry, Player trait
aprint-kernel         scale, book, holes, events, checkers, instrument description
```

Later extension crates, each a default feature once it exists:

```
aprint-script         Lua console, over the engine in aprint-pipeline
aprint-search         tantivy index
aprint-punch          punch plan, G-code, CAD, serial
aprint-mcp            rmcp server over the session and the desk
```

Also named here. `aprint-scan` and `aprint-frames` are workspace crates now. The native studio depends on them directly, and they are not features of `aprint-app`. The others stay later: own crate, default feature, registered by `aprint-app`.

| Crate | Contents |
|---|---|
| `aprint-scan` | In place for a video: warp the capture window, average the overlap, and write the capture file. No egui. Camera capture and folder merge are still [F-53](functionnalities/machines.md) and [F-54](functionnalities/machines.md) |
| `aprint-frames` | In place. MP4 demux (`mp4`) and, on native, H.264 through `openh264` built from source. Returns frames. Does not depend on the kernel. Wasm parses the container and does not decode. WebCodecs is the browser decoder and is not linked yet |
| `aprint-recognition` | Disk unwrap, book-edge warp, threshold and the accepted hole model. Calls the kernel reader. `aprint-recognize` scores a strip in the terminal. `aprint-recognize-gui`, a binary of the studio crate, paints labels and fits a pixel network on those tiles. The strip image is kernel geometry plus a `.bookimage` reader in `aprint-formats`. See [Recognition](functionnalities/recognition.md) |
| `aprint-pipeline` | The model editor, over functions that already exist |
| `aprint-warehouse` | HTTP sync of the instrument folder |
| `aprint-video` | In place. Scrolling-book movie export: 25 frames per second, book length plus 3 seconds. A `.mov` is JPEG pictures and the WAV samples. A `.mp4` is AV1 and Opus |
| `aprint-print` | In place. PDF of the printed book, one page per slice, at 100%. A wider carton is refused. Also the one-page PDF of a scale drawing, at 100%. No egui. The studio, `aprint export-pdf`, and `aprint export-scale-pdf` call it |
| staff score | Later. Book to a staff model, then paint in `aprint-studio`. No GUIDOLib. The conception is [Staff score](10-staff-score.md) |

`aprint-cli` is a binary crate so a book can be played and checked before `eframe` is linked. `aprint-app` is the studio binary and can depend on `aprint-cli`’s library code only if that code is split out; otherwise both binaries call `aprint-host`. Prefer one library (`aprint-host`) and two binaries over sharing between binaries.

## Kernel (`aprint-kernel`)

No `egui`, no `cpal`, no `std::fs` in the domain types, no `tokio`. Paths are passed by callers at the edge (`aprint-formats`, `aprint-repository`).

Modules:

| Module | Types |
|---|---|
| `units` | `TimeUs(i64)`, `Mm(f64)`, `TrackIndex(u16)` |
| `scale` | `Scale`, `TrackDef`, `PipeStopGroup`, `Constraint`, view flags, properties |
| `book` | `Book`, `Hole`, `HoleId`, `Event`, per-track index, time tiles |
| `instrument` | `Instrument` { name, scale, soundfont handle, description } |
| `check` | minimum length, minimum gap, overlap. Returns issues with a hole id and a time |
| `command` | `Command` values the undo stack stores: add, remove, move, resize, paste, transpose, set tempo, merge overlaps |
| `geom` | `Scale::time_to_mm`, `mm_to_time`, track axis from index. Punch and the canvas both call these |
| `imagery` | `StripGeometry`, edge polylines, `CaptureWindow`, training samples, `ColumnReader`, `keep_long_enough`, `replace_all_holes`. Holes from the reader are the holes the editor already draws. No pixels, no files. See [Recognition](functionnalities/recognition.md) |

`TrackDef` is an enum:

- `Note { midi: u8, pipe_stop_group: String }`
- `Percussion { midi: u8, delay: Mm, length: Mm }`
- `RegisterStart { group: String, stop: String, length: Mm, delay: Mm }`
- `RegisterReset { group: String, length: Mm, delay: Mm }`

`Event` is an enum, addressed by `EventId`:

- `Marker { name: String }`
- `Tempo { crotchet: TimeUs }`
- `Signature { numerator: u8, denominator: u8 }`

`Hole` is immutable: `track`, `start`, `length`. The book owns holes in a slot map keyed by `HoleId`. Each track keeps hole ids ordered by start time. A second index buckets ids into 3-second tiles, which is the job of `HoleSpatialIndex`. Queries the editor needs: holes on a track in a time range, hole under a point, pairs that overlap.

Mutating a hole replaces the value and updates both indexes inside the same method. Events live in a `BTreeMap<(TimeUs, EventId), Event>`. A time change is a remove and an insert.

`Scale` is immutable after construction. The book holds it by value (or `Arc<Scale>` when an instrument and a book share one). Equality is by value for `Scale`, `Hole`, `Event`, and `Book`.

`Instrument` does not decode the SoundFont and does not draw. The soundfont handle is an opaque id. The repository resolves it to the SoundFont built from the bundle and stored in the cache. Playback opens those bytes with `fluidsynth-rs`.

Checkers are pure functions of `&Book`. They are the tests that the Java core does not have.

## Host (`aprint-host`)

The session the studio, the CLI, and MCP share. The studio desk — named windows, focus, tool, selection, playhead — is owned by `aprint-studio` and read by MCP through a trait. See [Agent access](09-agent-access.md).

- documents: each open book, its path, its dirty flag, its undo stack of `Command`;
- current instrument, and the selected `Player`;
- `Player` trait: `play(&Book, &Instrument, from: TimeUs)`, `stop`, `seek`, `position() -> TimeUs`;
- extension registry.

```rust
pub trait Extension {
    fn id(&self) -> &'static str;
    fn book_commands(&self) -> Vec<BookCommandDesc>;
    fn welcome_actions(&self) -> Vec<WelcomeActionDesc>;
}

pub struct BookCommandDesc {
    pub id: &'static str,
    pub label: &'static str,
    pub run: fn(&mut Session) -> Result<()>,
}
```

Descriptions carry ids and labels. The studio turns them into menu entries. The extension trait does not receive an egui context, and `aprint-punch` does not depend on `aprint-studio`.

A screen such as the punch wizard is a panel trait defined in `aprint-studio`:

```rust
pub trait Panel {
    fn id(&self) -> &'static str;
    fn ui(&mut self, ui: &mut egui::Ui, session: &mut Session);
}
```

`aprint-app` implements that trait in its own module: the module depends on `aprint-punch` for the plan and on `aprint-studio` for `Panel`. `aprint-punch` itself only builds the plan and the G-code text, so `aprint-cli` can emit G-code with no egui import. The studio stores `Box<dyn Panel>` keyed by id and shows the one the user picked.

Undo is a `Vec<Command>` plus a redo stack. A command knows how to apply and revert on a `&mut Book`. The script console pushes the same `Command` values, so one undo entry type covers the editor and the scripts. The Java code uses two callers and one heavy snapshot; here there is one command type.

## Formats (`aprint-formats`)

Depends on the kernel and `quick-xml` / `midly`.

- `gamme::read` accepts versions 0–6, `gamme::write` emits version 6;
- `bookxml::read` switches on the namespace, `bookxml::write` emits 2016, `bookxml::write_2010` is the old-version save;
- `midi::import` returns a book plus the list of notes that matched no track;
- `midi::export` writes one tempo map and the notes.

Fixtures are small files committed under `crates/aprint-formats/tests/fixtures/`, copied from real books only when their license is the project’s. Synthetic fixtures cover the edges (empty book, one hole per track kind, each XML namespace). A compatibility test that needs a private library path is not committed; the Java `TestBookimageIO` hardcodes `/home/use/aprint_contributions/` and is the case to avoid.

## Playback, repository, studio

`aprint-playback` implements `Player`. The SoundFont backend renders on a thread it owns (`Preparation` in the studio, while `play` blocks for the command line), publishes position with an atomic, and stops by clearing a flag. The audio callback does not call into the book to hit-test holes. The studio reads `position()` on its own frame and does the highlight. That split is the one the Java playhead misses: `informCurrentPlayPosition` waits on the UI thread and hit-tests there.

`aprint-repository` reads the personal folder: `.instrumentbundle` files and standalone `.gamme` files. The catalog — names, descriptions, and scales — is loaded into memory when the repository is opened. Samples, pictures, and the SoundFont are read for one instrument when playback, a picture, or the instrument editor asks. The loading strategy is [Repository catalog](08-repository-catalog.md). Filtering the instrument list is a function over that catalog. A bundle whose scale cannot be read is left out of the list.

`aprint-studio` owns windows: one studio frame, one document view per open book (egui tabs or windows; the Java app uses one `JFrame` per book, and a single process with tabs is enough if the session already isolates documents). Panels: book canvas, transport, error list (double-click seeks and selects), hole inspector. Scale drawing for the instrument list lives here.

The canvas asks the kernel for holes in the visible time range and draws rectangles. Track colors come from the pipe-stop group on `TrackDef`. Selection is a `HashSet<HoleId>` in the document, not a parallel list of holes.

## Extension crates

These crates are not part of the first cut. The host registry is. When a crate is added, it depends on `aprint-host` and the kernel, and `aprint-app` gains a feature that is included in `default`.

| Crate | Registers | Keeps out of the kernel |
|---|---|---|
| `aprint-script` | The `script` extension id and `aprint script file.lua book.xml`. The book dock lives in the studio and calls the pipeline. Files are `scripts/*.lua` in the instrument repository. See [Book scripts](07-book-scripts.md) | Lua, same engine as the model editor |
| `aprint-search` | A search field on the welcome screen | Tantivy |
| `aprint-punch` | A book command “prepare punch” and a standalone `perfo` binary | Plans, G-code, `serialport` |
| `aprint-mcp` | Nothing visible. Starts when the flag is set | `rmcp`, `tokio`, HTTP. Desk trait implemented by the studio |

`aprint-app` is the only crate that names every extension. Adding punch to a build is a line in `aprint-app`, plus the dependency. The kernel does not change.

MCP publishes three tools: `query`, `command`, and `view`. The catalog, the desk, and the resources are in [Agent access](09-agent-access.md). Widget listing, control properties, and pixel clicks are Java-server tools and have no counterpart. A picture of a named window is `view`, and it confirms the desk. A missing book or instrument is an MCP error, which is the correction already written up against the Java handlers that return success with an `error` field in the JSON.

The server binds `127.0.0.1` on port **9090**. The port can be changed with a switch. Streamable HTTP is the HTTP transport. Stdio is a second transport for agents that launch the process. Both transports call the same handlers. The server starts only with an explicit flag, matching `-Daprint.mcp.enabled=true`.

## What does not become a crate

Abeille `.jfrm` forms, `SwingIntrospectionHelper`, Gervill sources (`aprint-gervill`), Commons VFS, the vendored MCP Java SDK, and Fiji. Their jobs are covered above by egui, `fluidsynth-rs`, `std::fs`, and `rmcp`.
