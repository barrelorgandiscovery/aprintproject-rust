# Agent access

How an outside program, and a later in-studio chat, reach the running studio. The observable results are [F-57](functionnalities/agent.md) and [F-58](functionnalities/agent.md). Binding choices are in [Rules](00-rules.md).

## Decision

An LLM host helps the person who is using the studio. It reads the session and the desk, runs the same commands as the menus, and points at a window or a control. The person still sees the studio.

The Java server published 33 tools, including a Swing walk and two Groovy doors. This server publishes three tools. The catalog of command ids carries every studio operation. Widget paths, control properties, and pixel clicks stay out.

A picture of a named window is allowed. It confirms what the person sees. Hole data, checks, and edits come from the session, not from that picture.

## Surfaces

| Surface | What it is |
|---|---|
| Session | Open books, paths, dirty flags, undo, the active instrument, playback position |
| Desk | Named windows, focus, active tool, selection with its time, bars, tracks, and dragged range, playhead, layers, status line, open dialogs |
| Command catalog | Stable ids the menus, keys, Lua, and MCP all call |
| Resources | Reads that need no filter: session, desk, one book, the library, the catalog, short help |
| Prompts | Guided turns: explain the desk, check a book, import MIDI, edit the selection |

Window ids are stable names: `studio`, `new-book`, `instrument`, `scripts`, `model`, `recognition`, `capture`, `preferences`, `export-pdf`, `export-movie`. A window that is closed is absent from the desk. A tool that this build does not open is absent from the catalog.

## Three tools

| Tool | Job |
|---|---|
| `query` | A filtered read: session, book, holes in a time range, music (tempo, time signature, estimated key, chord of each bar), checks, tuning of an instrument, library, catalog, help. A book read includes the title, the metadata, and the scale profile |
| `command` | Run one catalog id with JSON arguments. An edit is one undo step. The reply carries the new desk summary and any report |
| `view` | Visual help. Optional PNG of a named window, scroll to a time or a hole, highlight a named control or hole |

`run_script`, `play.start`, `book.save`, and `window.scripts` are command ids. They are not extra tools.

`chord.voice` and `play.preview` never change the book. `chord.voice` returns holes that `hole.add_many` can write. `play.preview` plays them.

A missing book, a missing instrument, or an unknown command id is an MCP error. A dirty close, an overwrite, or a library write returns `needs_confirm` unless the call sets `confirm`.

## Command catalog

Each user-facing operation has one id. The studio menu calls that id. MCP `command` calls the same id.

| Group | Examples |
|---|---|
| Books | `book.new`, `book.open`, `book.save`, `book.save_as`, `book.save_2010`, `book.close`, `book.activate` |
| Edit | `edit.undo`, `edit.redo`, `edit.select`, `edit.copy`, `edit.paste`, `edit.delete`, `hole.add`, `hole.move`, `chord.voice`, `edit.merge`, `edit.transpose`, `edit.octave_up`, `edit.octave_down`, `edit.pick`, `edit.ligature` |
| View | `view.fit`, `view.zoom`, `view.scroll`, `view.tool`, `view.layer`, `view.playhead`, `view.score` |
| Hear and export | `play.start`, `play.stop`, `play.rewind`, `play.preview`, `export.wav`, `export.ogg`, `export.midi`, `export.pdf`, `export.movie`, `job.cancel` |
| Library | `library.open`, `instrument.open`, `scale.open` |
| Tools | `window.scripts`, `window.model`, `window.recognition`, `window.capture`, `script.run`, `midi.import` |
| Guide | `window.focus`, `guide.highlight`, `guide.clear` |

Search and punch join the catalog when those crates exist. A command whose crate is absent is absent from `aprint://commands`.

## Help loop

1. Read `aprint://desk`, or `query` the session.
2. `command` the operation the person asked for. The window, the undo stack, and the status line change on the UI thread.
3. `view` or `guide.highlight` opens or focuses the window, scrolls to the hole or the error, and marks the named control. The person can finish the gesture.

## Crates and transport

`aprint-mcp` is the adapter. It depends on `aprint-host` and a desk trait. It does not import egui. `aprint-studio` implements the desk, the window focus, and the highlight overlay. `aprint-app` links the feature and starts the listener only when asked.

The listener binds `127.0.0.1` on port **9090**. The port can be changed with a switch. Streamable HTTP is the HTTP transport. Stdio is the second transport, for a host that launches the process. Both call the same handlers. `--mcp-stdio` runs the session without a window: `view` and the commands of the window, the guide, the picture, and playback are errors there, and the preferences are read and never written. HTTP+SSE from the Java server is not kept.

Calls arrive on a worker thread. Each call is posted to the UI thread, applied, then answered. egui stays single-threaded.

Two kinds of call finish elsewhere. A `query` that names its books by `path` or `files` is answered by a worker and opens nothing. An export is a job on a worker, with a copy of the book: a list answers with the job number, the open book answers when its file is written or after 45 seconds. `query` `jobs` follows them. Each row of a sound export says whether the recordings or plain tones were played.

`play.start` answers at once while the sound is prepared on a worker. The desk and the session then say `preparing_audio: true`, and `playing` turns true when the sound starts. An error appears in the desk `status`. `play.stop` cancels the preparation.

The default build links the crate once it exists. With the flag unset and the `mcp_enabled` preference off, which is the default, nothing listens. The menus stay available while the server is on.

An in-studio chat, when it is added, talks to the same catalog. MCP remains the plug for an outside host. The first MCP cut does not embed a model SDK.
