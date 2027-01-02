# Help the studio with an LLM

The user article, in French, is [Utiliser MCP](utilisateur.md). To connect the in-studio assistant, see [Configurer l’assistant](../assistant/configuration.md).

APrint Studio NG can open a local MCP server. An LLM host such as Cursor, Claude Desktop, or another MCP client then reads the open books and windows, runs the same commands as the menus, and points at a control so the person at the desk can follow.

The server stays off until you ask for it: `--mcp` for one session, or **File → Preferences… → Assistant → Start the MCP server with the studio** for every session. It listens on `127.0.0.1` port **9090**. Without either, nothing listens. When the port is taken, the preferences and the status line say so and the studio stays open; `--mcp` stops the launch instead.

## Start the studio

From a build of this repository:

```bash
cargo run -p aprint-studio -- --mcp --repository data/repository --language en
```

Or, with a book already open:

```bash
aprint-studio --mcp --repository data/repository path/to/tune.book
```

`--mcp-port 9091` changes the port, for the flag and for the preference. The menus stay available while the server is on.

The endpoint is Streamable HTTP:

```text
http://127.0.0.1:9090/mcp
```

This project already points Cursor at that address in [`.cursor/mcp.json`](../../.cursor/mcp.json). Start the studio with `--mcp` first, then enable the `aprint-studio` server in Cursor. The host then sees three tools: `query`, `command`, and `view`.

### Without a window

`--mcp-stdio` serves the same three tools on standard input and output, for a host that starts the process itself:

```json
{ "mcpServers": { "aprint-files": { "command": "aprint-studio", "args": ["--mcp-stdio", "--repository", "data/repository"] } } }
```

No window opens and no port is used, so it can run beside an open studio. `view`, `window.*`, `guide.*`, `view.*`, and `play.*` answer with an error. The saved settings are read and never written. Closing standard input stops the process, and the exports still running with it.

## What the model can do

The model does not walk widgets and does not click pixels. It uses:

| Surface | Role |
|---|---|
| `query` | Read the session, desk, book, holes, checks, library, MIDI fit, export jobs, catalog, or help |
| `command` | Run one catalog id, for example `edit.merge` or `window.scripts` |
| `view` | Show the desk, optionally with a PNG of a named window, and highlight a control |
| Resources | `aprint://session`, `aprint://desk`, `aprint://library`, `aprint://commands`, `aprint://docs/help` |
| Prompts | `explain-desk`, `check-book`, `import-midi`, `edit-selection`, `create-book`, `open-library`, `import-midi-fit`, `export-book`, `arrange-under-scale` |

A missing book is an error. A dirty close or an overwrite returns `needs_confirm` unless the call sets `confirm`.

## First look

Ask the host:

> Read the APrint desk. Which window is focused, which tool is active, and is a book open?

The model should call `query` with `target: "desk"` or read `aprint://desk`. On a fresh studio with `Book 2014` open, the desk names the `studio` window, the Create tool, and one hole.

![Studio book window captured by MCP view](../images/mcp/01-studio-book.png)

Then:

> Show me the studio window.

`view` with `include_image: true` returns that picture. Hole counts and checks still come from `query`, not from the pixels.

## Objectives and prompts

Each objective is a job a person can give an LLM. The prompt is what you type. The model should use the three tools, then tell you what changed on screen.

### 1. Explain the open windows

**Objective.** Know where you are before editing.

**Prompt.**

> Look at the APrint desk. List the open windows, the active tool, the selection, and the status line. Tell me the next useful step. Do not change the book.

**What to expect.** A short description. No hole is added.

### 2. Open the library and a book

**Objective.** Get a carton on screen.

**Prompt.**

> Open the instrument folder `data/repository`. List the instruments. Open `/tmp/aprint-mcp-docs/demo.book` if no book is open. Then show the studio window.

**Commands.** `library.open`, `query` library, `book.open`, `view`.

### 3. Add a hole, then undo

**Objective.** Edit with the same undo stack as the toolbar.

**Prompt.**

> Add a hole on track 0 at 2 seconds, length 0.4 seconds. Show the book. Then undo and confirm the hole count is back.

**Commands.** `hole.add`, `view`, `edit.undo`, `query` holes.

![Guide banner after the agent highlighted the Create tool](../images/mcp/02-guide-highlight.png)

The banner **Guide: Create tool** is the visual help. The person still sees the studio.

### 4. Check the book

**Objective.** Find short holes, short gaps, and overlaps.

**Prompt.**

> Run the checkers on the open book. If there is an issue, scroll to that hole, highlight it, and explain the constraint. If the book is clean, say so.

**Commands.** `query` checks, `view.scroll`, `guide.highlight`.

### 5. Merge overlaps

**Objective.** Repair a track, with undo.

**Prompt.**

> Merge overlapping holes on the open book. Tell me the hole count before and after. Remind me that Undo restores the previous holes.

**Commands.** `query` book, `edit.merge`, `edit.undo`.

### 6. Open the scripts window

**Objective.** See the Lua files that belong to the repository.

**Prompt.**

> Open the scripts window. Show me that window. List the script names you can see. Do not run a script unless I ask.

**Commands.** `window.scripts`, `view` with `window: "scripts"`.

![Scripts window captured by MCP view](../images/mcp/03-scripts-window.png)

### 7. Open the model editor

**Objective.** Reach the graph of MIDI, books, and scripts.

**Prompt.**

> Open the model editor and show that window. Describe the standard blocks on the left. Do not run the graph.

**Commands.** `window.model`, `view` with `window: "model"`.

![Model editor captured by MCP view](../images/mcp/04-model-editor.png)

### 8. Play and stop

**Objective.** Hear the book, then leave the playhead where it stopped.

**Prompt.**

> Play the open book from the playhead. Wait a moment, then stop. Tell me the playhead time. Do not rewind unless I ask.

**Commands.** `play.start`, `play.stop`, `query` session.

Hearing needs an instrument. The fixture book used for the pictures names no instrument, so playback stays silent.

### 9. Point, then let the person finish

**Objective.** Teach a gesture without taking the mouse.

**Prompt.**

> I want to draw a hole myself. Highlight the Create tool, leave the book unchanged, and tell me how to drag on a track.

**Commands.** `guide.highlight` with `name: "Create tool"`. Then `guide.clear` when the person is done.

## Catalog ids used above

| Id | What it does |
|---|---|
| `book.open` | Open a `.book` path. A file that cannot be read is an error |
| `book.close` | Close the book on screen, or `book`, its index |
| `book.save_2010` | Write the open book in the 2010 format, or convert `files` into `folder` |
| `book.new` | New book for an instrument name |
| `book.save` | Write the current path, or `path` |
| `book.save_as` | Write the current format to `path` |
| `hole.add` | Add one hole: `track`, `start_us`, `length_us` |
| `edit.merge` | Merge overlapping holes, one undo step |
| `edit.undo` / `edit.redo` | Undo stack |
| `edit.select_all` | Select every hole. `query` `desk` answers `selected`: holes, time, bars, tracks, groups, and in `dragged` the passage or the tracks that were dragged. `query` `holes` with `selected: true` lists only these holes |
| `view.fit` | Fit the paper height |
| `view.tool` | `create`, `select`, `select_time`, `select_tracks`, `pan`, … |
| `play.start` / `play.stop` | Transport. `play.start` answers at once with `preparing_audio: true`. `playing` turns true when the sound starts, and an error appears in `status`. `play.stop` also cancels the preparation |
| `play.preview` | Play `chords` or `holes` that are not in the book, 30 seconds at most. `with_book` adds the book under them, `stops` chooses the registers. Writes nothing |
| `window.scripts` / `window.model` | Open those windows |
| `guide.highlight` | Banner naming a control |
| `script.run` | Run a Lua script on the open book, from the library by `name`, or from `source`. `parameters` is an object, `hole_ids` sets the selection, and `dry_run` counts without editing. The reply gives holes and checks before and after, and `changed` |
| `model.build` | Open a new model editor on a graph of `boxes` and `links` |
| `model.script` | Replace the source of a script box: `box` is an id from `query` `model`, with `source` |
| `model.run` | Run the graph of the editor opened last. The result opens as a new book |
| `midi.scan` / `midi.fit` / `midi.import` | Read a MIDI file, rank transpositions, import after confirm |
| `export.wav` / `export.ogg` / `export.midi` / `export.pdf` / `export.movie` | Write the open book, or each of `files` |
| `job.cancel` | Stop the export `job`. The files already written stay |
| `hole.add_many` | Add several holes as one undo step |

Each edit of the open book (`edit.*`, `hole.*`) also returns `changed`, `before`, and `after`, with the holes, the checks, and the shortest hole. When nothing changed, `changed` is false and `note` says why. `edit.delete`, `edit.copy`, `edit.ligature`, `edit.pick`, and the octave commands take `hole_ids`, which sets the selection first.

`query` `holes` takes `start_us`, `end_us`, and `group`. `query` `checks` gives the track, the MIDI note, and the time of each finding. The checker counts two holes that meet end to end as an overlap; `touch_only` tells them from holes that cover each other.
| `chord.voice` | Place chord symbols such as `Dm7` on existing tracks. Returns `holes` and the tones the scale leaves out. Writes nothing |

`query` with `target: "catalog"` returns the full list.

## Work on files, and follow the exports

`query` `book`, `scale`, `holes`, `music`, and `checks` take `path`, one `.book` file. The book is read and not opened: the tabs stay as they are. `checks` also takes `files`, a list of `.book` files or folders, and gives one row for each: title, holes, length, findings by kind, shortest hole, or the reason it could not be read.

The exports take `files` in the same way. Each result sits beside its book, or in `folder`. `book.save_2010` needs `folder`, and never replaces its source. When results already exist, the reply is `needs_confirm` with their list and nothing is written until `confirm` is true. A file that cannot be read does not stop the others.

```json
{ "id": "export.ogg", "args": { "files": ["evals/classic/cartons"], "folder": "/tmp/sound" } }
```

A list answers at once with a `job` number. `query` `jobs` lists the jobs; with `job` it gives one row for each file. An export of the open book answers when its file is written, or after 45 seconds with `running: true` and the job number. `background: true` answers at once.

For WAV, Ogg, and movies, `sound.source` is `recordings`, with the instrument, or `plain tones`, with `why`: the book names no instrument, the open folder does not hold it, or it has no recordings.

The 2010 books open in APrint Java, which reads drums by name. They keep the tempo and the markers, and they do not pass a strict check against the 2010 XML schema.

## Validate the server

With the studio running and `--mcp` set:

```bash
python3 docs/mcp/validate.py
```

The script lists the three tools, reads the desk, opens the scripts and model windows, captures PNGs through `view`, adds a hole, undoes it, and writes the pictures under `docs/images/mcp/`.

A missing book on `query` `target: "book"` is an error. Start without `--mcp`, with the preference off, and nothing listens on port 9090.

## Limits

- The browser studio has no agent port.
- Search and punch join the catalog when those crates exist.
- A picture confirms the window. It is not the source of hole data.
- The optional in-studio assistant uses the same `query`, `command`, and `view` tools. See the [assistant guide](../assistant/README.md). MCP remains available for Cursor and other hosts.
