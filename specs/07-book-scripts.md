# Book scripts

How the book window runs a Lua script on the open book. The observable results of the four shipped commands stay in [Scripts and search](functionnalities/scripts.md) (F-42 through F-45). The interpreter they share with the model editor is [Script engine](05-script-engine.md). This document is the book-view console: where the files live, what a script is allowed to do, and the order of the work. The scripting site in `docs/scripting` is the reference and the tutorial for both the model editor and this console. Search is the mdBook search box.

## Decision

A book script is Lua 5.4, through the same `mlua` state as a model-editor script box. The engine stays in `aprint-pipeline`. The book window edits and runs the files. A script never receives an egui context.

The files are `scripts/*.lua` in the repository that already holds the instruments. A personal folder and `data/repository` use that same relative path. Saving a script creates the folder.

The script reads a copy of the open book. It returns a result, or it asks `window_open` for a new book. The session applies a successful result on the UI thread as one undo step. A script that fails, times out, or is stopped leaves the book as it was. The hole, book, and scale values passed into Lua stay read-only.

The four shipped commands stay menu commands. Color by pitch is the view layer in [F-25](functionnalities/book.md). A person can still write those transformations as scripts, and the three examples below are committed so the pattern is visible. Groovy source is not executed.

## Where the files live

The repository root is the folder [F-14](functionnalities/workstation.md) remembers. Instrument bundles sit in that folder. Book scripts sit beside them:

```text
repository/
  52_limonaire_fournier_-226381177.instrumentbundle
  scripts/
    Shift holes.lua
    Short holes.lua
    Merge overlaps.lua
  transformations/          scale-to-scale process files, unchanged
  instruments/<name>/       directory instruments, when the folder uses them
  scales/*.gamme
```

| Path | What it is |
|---|---|
| `scripts/*.lua` | Book scripts. The dock lists these. UTF-8. The name in the list is the file stem. |
| `scripts/` other files | Listed by the library with the process files. The dock skips them. |
| `transformations/` | Scale-to-scale process files. The dock does not run them. |
| Inside a `.instrumentbundle` | The instrument’s MIDI import and export scripts. A different store. This console does not open them. |
| Application-folder `quickscripts/` | Where the Java studio kept `.aprintbookgroovyscript` files. This studio does not read that folder. |

`Library::read` lists `scripts/*.lua` when the directory exists and does not create it. The first Save creates `scripts/` and writes the file, including on a flat bundle folder such as `data/repository`.

A name is the file stem: letters, digits, spaces, and hyphens. A name that contains a path separator, or that would leave `scripts/`, is refused. Overwriting an existing file asks first. Delete asks, then removes that file.

The examples for this project are committed under `data/repository/scripts/`. A personal repository uses the same `scripts/` place and starts empty until someone saves a script.

The welcome list titled Scripts and transformations keeps showing file names from `scripts/` and `transformations/`. Choosing a name there does not run it. Running happens on a book window.

## What the book window shows

The book stays the main surface. Script on the editing toolbar opens a dock along the bottom of that window. Closing the dock leaves the book, the selection, and the undo stack as they are.

Inside the dock, the source is what you see first. The saved-script list is a narrow column on the side, so loading a file does not push the source down. An empty repository says that no scripts are stored yet.

| Order | What | Role |
|---|---|---|
| 1 | Source | The script you are editing. The hint under the Script label is one sentence and names `run(book, parameters)`. |
| 2 | Parameter fields | Only when `parameters()` returns some. They sit with the source. |
| 3 | Run, then Save, then New | Run is the filled action. Save and New sit on that row, after Run. |
| 4 | Output | After a gap. `print` lines, then the error plate when the run failed. The typed source stays. |

Delete sits with the selected file, off the Run row, and uses the danger button. While a script is running, Stop is the filled action and Run is disabled. With no book open, Run stays disabled and the hint says to open a book.

Run executes the text in the editor, including edits that are not saved yet. Save writes that text to `scripts/<name>.lua`. New clears the editor, the parameters, and the output, and leaves the files on disk alone.

Labels of the dock go through the studio translations (English, French, Dutch, German). Sentences the pipeline reports stay English in the pipeline and are translated in the studio, the same split as the model editor.

## The script

A new Lua state is built for `title()`, for `parameters()`, and again for `run()`. A global set in `parameters()` is not visible in `run()`. The engine always calls `run(book, parameters)`. A script that declares `function run(book)` still runs; Lua ignores the extra argument. `parameters` is an empty table when the script declares none.

```lua
function title()
    return "Shift holes"
end

function parameters()
    return {
        { name = "shift_us", label = "Shift", type = "integer", default = 1000000 },
    }
end

function run(book, parameters)
    local shifted = {}
    for _, note in ipairs(book:holes()) do
        shifted[#shifted + 1] = hole(
            note:track(),
            note:start() + parameters.shift_us,
            note:length()
        )
    end
    return { replace_holes = shifted }
end
```

| Function | Required | Result |
|---|---|---|
| `title()` | No | Heading of the open script. Missing or empty uses the file stem. |
| `parameters()` | No | Array of parameter tables. Missing means the dock shows no fields. |
| `run(book, parameters)` | Yes, when the script runs | A result table, or nothing when the script only prints or only calls `window_open`. |

A parameter table has `name`, `type`, and `default`. `label` is the field caption; it defaults to `name`. `parameters()` returns a Lua array. A map written with names instead of `1, 2, 3` produces no fields.

| Type | Field | Value in `parameters` |
|---|---|---|
| `integer` | A number | integer |
| `decimal` | A number | number |
| `text` | One line | string |
| `bool` | A checkbox | `true` or `false` |
| `instrument` | A name from the repository | string |

An `instrument` default that is not a repository name is shown empty. Run with that field still empty fails before `run` and leaves the book unchanged.

The dock evaluates `parameters()` when a file is loaded and at the start of Run. When the declared names or types differ from the fields on screen, Run rebuilds the fields, keeps values whose names still match, and does not touch the book. The status says the fields changed. The next Run uses those fields.

### What `run` may return

The table has at most one of these keys. A second key is an error and the book stays unchanged. No table, or an empty table, leaves the book unchanged. `print` output is kept either way.

| Key | Effect |
|---|---|
| `replace_holes` | A Lua array of holes, index 1 first, or a holes value. Replaces every hole. Events, the title, and the metadata stay. The selection is cleared. One undo step. |
| `replace_selection` | A Lua array of holes, or a holes value. Removes the holes that were selected when the run started and adds these. Other holes stay. Events stay. The new holes become the selection. One undo step. An empty selection is an error and the book stays unchanged. |

`window_open(holes, instrument)` asks for a new book on that instrument, as it does from a graph script. The window that ran the script stays as it was, unless the script also returned a replace. A script may do both: the current book gets one undo, and a new book is queued.

Each returned hole is checked before any edit. A track outside the book’s scale, or a length below 1 microsecond, rejects the whole result. The start may be negative. Events are not part of either replace.

### Names set for `run`

These exist only for that call. A graph script box does not see them.

| Name | Value |
|---|---|
| `book` | The open book, also passed as the first argument. |
| `parameters` | The field values, also passed as the second argument. |
| `selection` | Lua array of the selected holes, ordered by track, then start. Empty when nothing is selected. |
| `instrument` | The instrument name bound to this window, or `nil` when none is chosen. |

## Values the script can read

The wrappers from [Script engine](05-script-engine.md) stay. A book script adds the methods below. They only read. Track numbers are the kernel index: track 0 is the first track. The book window’s tooltip shows that same track as 1.

| Value | Methods |
|---|---|
| hole | `track()`, `start()`, `length()`. Start and length are microseconds. |
| book | `title()`, `hole_count()`, `holes()`, `scale()`. `holes()` is a Lua array in track, then start, then id order. |
| scale | `name()`, `track_count()`, `track(index)`, `mm_to_time(mm)`, `time_to_mm(us)`. |

`scale:track(index)` returns a table. `kind` is `silent`, `note`, `percussion`, `register_start`, or `register_reset`. `midi` is the MIDI number, or `nil` when the track has none. `group` is the pipe-stop group, or `nil`. `stop` is the register stop, or `nil`. An index outside the scale is an error. `mm_to_time` truncates toward zero, the same conversion as the kernel.

`holes_merge(holes)` accepts a holes value or a Lua array of holes, and returns a holes value. On each track, holes that overlap or touch become one hole from the earliest start to the latest end. Other tracks stay separate. It does not change the open book. The script returns that value as `replace_holes` when it wants the merge applied.

The host functions already registered for the graph stay available: repository scales and instruments, `book_read`, `book_active`, `book_holes`, `hole`, `holes`, and `window_open`. `book_active()` is the same snapshot `run` received.

## What a run does

The dock copies the book, the selected hole ids, the instrument name, and the parameter values, then hands that copy to a worker. The worker builds a fresh Lua state, loads the editor text, and calls `run`. Host calls lock, copy, and unlock, the same rule as the graph. The worker does not apply the edit.

```mermaid
sequenceDiagram
  participant Dock
  participant Worker
  participant Lua
  participant Session

  Dock->>Worker: book copy, selection ids, parameters, source
  Worker->>Lua: new state, load, run(book, parameters)
  Lua-->>Worker: result, print lines, or an error
  Worker-->>Dock: outcome
  Dock->>Session: one edit, or queue window_open
```

The session applies `replace_holes` with the existing replace-all edit, so undo restores the previous holes and leaves events alone. `replace_selection` is one batch: remove the snapshotted ids, then add the returned holes. Redo restores that result. A new edit clears the redo stack, as every other book edit does.

A Lua error, a rejected result, or a missing `run` prints on the error plate and applies nothing. `window_open` calls made before the error are discarded with the failed run. A successful run that called `window_open` queues those books after the edit is applied.

The state uses the sandbox in [Script engine](05-script-engine.md): `table`, `string`, `math`, and `utf8`, no `io`, `os`, `package`, or `debug`, and no `dofile` or `loadfile`. A script cannot write the repository. Save is the dock action.

An instruction hook checks a cancel flag. Stop sets the flag. The run also stops when it has been in Lua for 5 seconds. Either one is an error, and the book stays unchanged. The hook is required here because a book script is the whole run, with no later box to cancel between.

## Examples

These three files are the ones committed under `data/repository/scripts/`. Each one is a transformation the old quick scripts performed on the holes.

**Shift holes.** Moves every start by an integer number of microseconds. The default is one second. Lengths stay.

```lua
function title()
    return "Shift holes"
end

function parameters()
    return {
        { name = "shift_us", label = "Shift", type = "integer", default = 1000000 },
    }
end

function run(book, parameters)
    local shifted = {}
    for _, note in ipairs(book:holes()) do
        shifted[#shifted + 1] = hole(
            note:track(),
            note:start() + parameters.shift_us,
            note:length()
        )
    end
    return { replace_holes = shifted }
end
```

**Short holes.** Holes shorter than a length in millimetres are rewritten to that length. The default is 3. Longer holes are copied. The scale’s `mm_to_time` decides the cutoff.

```lua
function title()
    return "Short holes"
end

function parameters()
    return {
        { name = "mm", label = "Minimum", type = "decimal", default = 3 },
    }
end

function run(book, parameters)
    local scale = book:scale()
    local minimum = scale:mm_to_time(parameters.mm)
    local rewritten = {}
    for _, note in ipairs(book:holes()) do
        local length = note:length()
        if length < minimum then
            length = minimum
        end
        rewritten[#rewritten + 1] = hole(note:track(), note:start(), length)
    end
    return { replace_holes = rewritten }
end
```

**Merge overlaps.** The same rule as the merge command. Events stay because `replace_holes` does not touch them.

```lua
function title()
    return "Merge overlaps"
end

function run(book)
    return { replace_holes = holes_merge(book:holes()) }
end
```

A script that should open a new book instead of editing this one calls `window_open` and returns nothing. Scale time is that shape: a decimal factor, holes scaled in microseconds, opened on the instrument bound to the window. The original window is unchanged. The menu command for tempo keeps its own slider. This script is not one of the three committed examples; it shows the other result.

```lua
function title()
    return "Scale time"
end

function parameters()
    return {
        { name = "factor", label = "Factor", type = "decimal", default = 1 },
    }
end

function run(book, parameters)
    local factor = parameters.factor
    local scaled = {}
    for _, note in ipairs(book:holes()) do
        scaled[#scaled + 1] = hole(
            note:track(),
            math.floor(note:start() * factor),
            math.max(1, math.floor(note:length() * factor))
        )
    end
    window_open(holes(scaled), instrument)
end
```

## Plan

The work starts after the first cut, as phase 9. Each step leaves a test. The studio step is verified on the book window: open a book, run a script, undo it.

1. **Store the files in `aprint-repository`.** List `scripts/*.lua`, read one by stem, and write one. Writing creates the directory. A stem that escapes `scripts/` fails. A test uses a temporary flat folder of bundles, writes `Shift holes.lua`, and reads it back. `data/repository` gains the three example files in the same change.

2. **Run a book script in `aprint-pipeline`.** Add `execute_book_script`. It returns the result table, the `window_open` requests, and the print lines, or one error. Register the new methods and `holes_merge` in `script.rs`. The crate still has no widgets. Tests: the shift script moves a hole by the parameter; a missing `run` errors; a script that throws applies no result; the instruction hook aborts a loop. `SessionBinding` and `FolderHost` both still serve the graph.

3. **Turn a result into one edit.** `replace_holes` uses the kernel replace-all edit. `replace_selection` is one batch from the snapshotted ids. A rejected hole fails before `apply`. A test runs the merge script against a two-hole fixture and matches `merge_overlaps`. A second test fails the script and shows the book bytes unchanged.

4. **Add `aprint-script` and the CLI.** The crate has no egui. It calls `execute_book_script` and applies the edit. `aprint-app` gains a `script` feature, listed in `default`, and registers the extension id `script`. `aprint script <file.lua> <book.xml>` prints the resulting hole count, or the error. The merge script on a fixture matches the phase 8 merge test. `--no-default-features` leaves the extension out. The studio does not depend on this crate.

5. **Dock on the book window, in `aprint-studio`.** The studio calls `aprint-pipeline` and `aprint-repository`, and applies the edit through the session host it already uses. The button is Script on the editing toolbar. The layout is the order in [What the book window shows](#what-the-book-window-shows). Follow the design-system skill for the dock chrome and the i18n skill for every new label. Run the shift script, undo back to the original hole, save a new script into the open repository, and reload it from the list.

The graph script box is unchanged: `label`, `ports`, and `run(inputs)` stay the model-editor entry point. A book script that also defines `ports()` can be pasted into a script box; the book dock ignores `ports()`.

## Later than this slice

- Copying events onto a book opened with `window_open`. F-44 still copies events as a command.
- A parameter that picks a file. The way to read a book file remains `book_read`.
- Whether `load` stays in the base library. That decision is shared with the graph and stays in the script-engine notes.
- Running a name from the welcome list. The list stays a list of files.
