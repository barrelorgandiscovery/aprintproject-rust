# Script engine

Working notes for the Lua interpreter and how the application maps it. The behavior of the model editor is in [Scripts and search](functionnalities/scripts.md) (F-48). This document is how we build and extend the engine.

## Decision

Scripts are Lua 5.4, through `mlua` 0.11 with the vendored Lua. One engine lives in `aprint-pipeline`, which has no widgets. The model editor uses it now. The book console uses the same engine and the same host trait. A script never receives an egui context. Where those book files live, and what `run(book, parameters)` may change, is [Book scripts](07-book-scripts.md). The callable names, the objects, and the tutorials are the mdBook in `docs/scripting` (`mdbook serve docs/scripting`). A test checks those reference headings against `script.rs`.

The kernel types `Book`, `Scale`, and `Hole` are not Lua types. The engine wraps each one before it crosses the boundary. The graph uses the methods listed below. The book console adds the methods in [Book scripts](07-book-scripts.md).

## Where the pieces sit

```mermaid
flowchart LR
  studio["aprint-studio"]
  editor["aprint-model-editor"]
  script["aprint-script"]
  pipeline["aprint-pipeline"]
  host["PipelineHost"]
  kernel["aprint-kernel"]

  studio --> editor
  studio --> pipeline
  studio --> host
  editor --> pipeline
  script --> pipeline
  pipeline --> host
  pipeline --> kernel
```

| Crate | Owns | Does not own |
|---|---|---|
| `aprint-pipeline` | Graph, processors, Lua state, `PipelineHost` | Windows, egui, the open session |
| `aprint-model-editor` | Graph window and the standalone binary | The interpreter, the book window |
| `aprint-studio` | Menu entry, `SessionBinding` refresh, opening a generated book, the book-script dock | Lua functions |
| `aprint-script` | Extension id `script`, and `aprint script file.lua book.xml` | Widgets, a second interpreter |

`aprint-app` registers the pipeline extension. The CLI and the kernel do not link egui. A non-GUI caller uses `aprint-pipeline` directly and supplies its own `PipelineHost`.

## Graph widget and the model file

The canvas is `egui-snarl`. It draws the boxes, the pins, and the wires, and it handles pan, zoom, and selection. The copies under `third_party/` are upstream 0.13.0 and `egui-scale` 0.7.0, pointed at egui 0.38. Replace them when upstream publishes that dependency.

Save and Open write our JSON, schema 1, with a `.model` extension. That file is the pipeline graph: boxes, positions, links, and configuration. It is not the Java studio's model file. An importer for those files can be added later, in front of `read_graph`, without changing the widget. Run converts the snarl graph into that same pipeline graph, so the interpreter never sees the widget. What a box stores, and what the canvas adds while it runs, is in [Graph blocks](06-graph-blocks.md).

## How a run reaches the book window

The studio keeps one `SessionBinding` behind a mutex. Each frame, before the editor draws, it copies the repository scales, the instruments, and the active book into that binding. Those scales and instruments are the in-memory catalog in [Repository catalog](08-repository-catalog.md). The editor's host is a bridge over the same mutex. A script calls the bridge. The bridge locks, copies what it needs, and releases the lock before Lua continues. The standalone editor loads the same catalog once into `InMemoryModel`.

```mermaid
sequenceDiagram
  participant Studio
  participant Editor
  participant Worker
  participant Lua
  participant Binding

  Studio->>Binding: sync scales, instruments, active book
  Editor->>Worker: Run
  Worker->>Lua: new state, load script, call run
  Lua->>Binding: repository_*, book_*, window_open
  Binding-->>Lua: values, or a queued book
  Worker-->>Editor: console lines
  Editor-->>Studio: take the queued books
  Studio->>Studio: open each book on its instrument
```

`window_open` does not open a window itself. It asks the host.

| Host | `open_book` result | What the user sees |
|---|---|---|
| Studio bridge | `Shown` | A new book window, on the named instrument |
| Standalone `FolderHost` | `Stored` | The console says no window is attached. The host keeps the book |

The worker must not hold the host mutex across a Lua call. Each host function locks, returns an owned value, and unlocks. The studio locks only the binding. It does not lock the handle the worker holds.

## The script

A new Lua state is built for `label()`, for `ports()`, and again for `run()`. A global set in `ports()` is not visible in `run()`.

```lua
function label()
    return "Read book"
end

function ports()
    return {
        { name = "file", direction = "in", type = "file", optional = false },
        { name = "book", direction = "out", type = "book", optional = false },
    }
end

function run(inputs)
    print("reading", inputs.file)
    return { book = book_read(inputs.file) }
end
```

| Function | Required | Result |
|---|---|---|
| `label()` | No | Box title. Missing or empty becomes "Script Box" |
| `ports()` | Yes | Array of port tables. This is how the box gets its ports |
| `run(inputs)` | Yes, when the box runs | Table of output name to value. A box with no outputs may return nothing |

A port table has `name`, `direction` (`"in"` or `"out"`), and `type`. `optional` defaults to true on an output and false on an input. `label` is the text drawn on the port; it defaults to `name`.

`ports()` returns a Lua array. The first port is index 1. A map written with names instead of `1, 2, 3` produces no ports.

A script that does not load, or whose `ports()` fails, does not run. The configuration window keeps the typed source and shows the error on that form.

## Values

| Port type | Lua value the script receives or returns |
|---|---|
| `text` | string |
| `integer` | integer |
| `decimal` | number, or an integer |
| `bool` | `true` or `false` only |
| `file` | string path |
| `scale` | scale userdata |
| `book` | book userdata |
| `holes` | holes userdata, or an array of hole userdata |
| `book_or_holes` | a book or holes |
| `midi` | midi userdata. `midi_read` produces it, and a script may return it |

An empty input is omitted, so the script sees `nil`. An optional output may be left out of the table. A required output that is missing fails the box.

`print` during `run` goes to the execution console. Arguments are joined with a tab, as Lua's `print` does. `print` during `ports()` or `label()` is discarded.

## Host functions

These are the only application services a script can call. Adding one that uses the open session is a method on `PipelineHost`, an implementation on `SessionBinding` and on `FolderHost`, then one Lua function in `script.rs`. The editor does not grow a second API. MIDI and KAR files do not use the host. The pipeline reads the path, as the MIDI file block does.

| Function | Returns |
|---|---|
| `repository_scales()` | array of scale names, index 1 first |
| `repository_scale(name)` | scale, or an error if the name is missing |
| `repository_instruments()` | array of instrument names |
| `repository_instrument_scale(name)` | that instrument's scale, or an error |
| `book_read(path)` | book read from that file |
| `book_active()` | the book open in the studio, or an error if none |
| `book_holes(book)` | holes copied from the book |
| `scale_name(scale)` | the scale's name |
| `hole(track, start, length)` | one hole. Track, start, and length are integers. Start and length are microseconds |
| `holes({ hole, ... })` | a holes value the graph can carry |
| `window_open(book_or_holes, instrument)` | asks the host to open a book on that instrument |
| `midi_read(path)` | a MIDI or KAR file. `.mid`, `.midi`, and `.kar` are the same container |
| `midi_holes(song, scale, semitones)` | holes placed on that scale, and the notes that matched no track |
| `midi_lyrics(song, texts)` | a new file with those lyric strings |
| `midi_write(song, path)` | writes the file. An unchanged file is the original bytes |

Reading a value you already hold:

| Value | Methods |
|---|---|
| hole | `track()`, `start()`, `length()` |
| holes | `count()` |
| book | `title()`, `hole_count()` |
| scale | `name()`, `track_count()` |
| midi | `title()`, `note_count()`, `lyric_count()`, `karaoke()`, `format()`, `track_count()`, `notes()`, `lyrics()`, `tempos()`, `signatures()` |

Methods use a colon: `note:start()`. None of them write. A script that should change the open book does not mutate this userdata. That work belongs to the later console, which returns commands and lets the session apply them as one undo step.

## What the state is allowed to do

`Lua::new_with` loads `table`, `string`, `math`, and `utf8`. The base library comes with every state, so `pairs`, `pcall`, `tostring`, and `load` are present. After that the engine removes `dofile` and `loadfile`.

Not loaded: `io`, `os`, `package`, `debug`. A script cannot read an arbitrary file, start a process, or load a C module. The way to read a book file is `book_read`. The way to read or write a MIDI or KAR file is `midi_read` and `midi_write`.

`load` of a Lua string is still available because it is part of the base library. Removing it is open, if we decide a script must not compile a second chunk.

There is no instruction limit yet. Stop cancels between boxes, not inside one script. The next hook is an instruction callback that checks the same cancel flag the worker already carries.

## Design guides

These are the rules for the next change. A change that needs a new rule should add it here before spreading a second pattern through the crates.

1. **The engine stays in `aprint-pipeline`.** GUI crates call `compile_script`, `label`, `ports`, `execute`, and `execute_book_script`. They do not register Lua functions and they do not construct a `Lua` state.
2. **One host trait.** A new capability that uses the open session is a method on `PipelineHost`, then one Lua name. `SessionBinding` and `FolderHost` both implement it. A standalone tool and the studio must keep working after the addition. Reading a MIDI or KAR file does not use the host.
3. **Kernel types stay on the Rust side of the boundary.** Expose a wrapper and the methods listed above. Do not implement `UserData` for `Book`, `Scale`, or `Hole`.
4. **A fresh state per call.** Do not store a `Lua` on the box. Do not rely on globals surviving from `ports()` to `run()`.
5. **Lock, copy, unlock.** A host function takes the mutex, clones the value it returns, and drops the guard before it returns to Lua. Do not call back into Lua while the guard is held.
6. **Ports come from the script.** The palette does not invent ports for a script box. A script with inputs and no outputs is a sink. A script that leads nowhere is unscheduled, and that is not an error.
7. **Types stay the graph's types.** A `midi` value is the file the MIDI reader parsed: notes, lyrics, and the original bytes. A script may receive it and return it. A `file` port is a path string. Booleans are `true` and `false`, not `1` and `0`.
8. **`window_open` asks.** The studio opens the window. The standalone editor stores the book. The script does not choose which of those happens.
9. **Edits of the open book go through commands.** When the console is built, a failing script leaves the book unchanged, and a script that changes it is one undo step. The userdata stays read-only.
10. **The sandbox does not grow `io`, `os`, `package`, or `debug`.** A file the product should read gets a function with an error the console can print. A book goes through the host. A MIDI or KAR file is `midi_read` and `midi_write`.
11. **English console lines stay in the pipeline `Display`.** The model editor translates them. Do not format a translated sentence inside `aprint-pipeline`.
12. **The script dialog shows the source first.** Apply is the one filled action. Fill template and Cancel sit on that same row, after Apply. A compile error uses the error plate under the editor, and the typed text stays.
13. **A book script is a second entry point.** `title`, `parameters`, and `run(book, parameters)`. The graph box keeps `label`, `ports`, and `run(inputs)`. The methods a book script adds are listed in [Book scripts](07-book-scripts.md) and registered in the same `script.rs`.
14. **A book script returns a result or calls `window_open`.** It does not mutate the userdata. The session applies one edit after a successful return. A failure applies nothing, including `window_open` calls from that run.
15. **Book-script files are `scripts/*.lua` in the instrument repository.** Save creates the folder. A name that leaves that folder is refused.
16. **The book dock shows the source first.** Run is the filled action. Save and New follow it. Delete is a danger button off that row. The book stays the main surface. While a script runs, Stop is the filled action.
17. **A canvas tool is a third entry point.** Files are `tools/*.lua`. The Lua state stays alive while the tool is current. Pointer, key, and paint callbacks are listed in [Lua tools](11-lua-tools.md). Book scripts stay `scripts/*.lua` and still return a result after one `run`.

## Script dialog

The source is what you see first. The hint under the "Script" label is one sentence and names `ports()` and `run(inputs)`. Apply writes the source onto the box and reloads the ports. Fill template replaces the source with `basic_script()` and clears the error. Cancel drops the draft.

```mermaid
flowchart TD
  open["Double-click the script box"]
  edit["Edit the Lua source"]
  apply["Apply"]
  fill["Fill template"]
  cancel["Cancel"]
  ports["ports rebuilds the box"]
  error["Error plate, source kept"]

  open --> edit
  edit --> apply
  edit --> fill
  edit --> cancel
  fill --> edit
  apply --> ports
  apply --> error
  cancel --> open
```

The graph window itself is unchanged by this document: the graph is what you see first, Run is the primary, and the console comes after a large gap. Remove stays a danger button off the Run row.

## Next work

- Instruction hook so Stop interrupts a long `run()`. The book console requires it, with a 5 second budget, as [Book scripts](07-book-scripts.md) specifies.
- Decide whether `load` stays in the base library.
- The book-script methods listed in that document, registered here when the console is built.
