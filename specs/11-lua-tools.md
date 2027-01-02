# Lua tools

How the book window loads a canvas tool written in Lua. The interpreter is [Script engine](05-script-engine.md). Batch transformations stay [Book scripts](07-book-scripts.md). The Java studio installed a Groovy class that extended `Tool` and received mouse, key, and paint events. This studio keeps that job, in Lua, without Swing.

## Decision

A Lua tool is Lua 5.4, through the same `mlua` state as a book script. The engine stays in `aprint-pipeline`. The book window edits the files and forwards canvas events. A tool never receives an egui context.

The files are `tools/*.lua` in the repository that already holds the instruments. Book scripts stay in `scripts/*.lua`. A tool file is not listed as a script, and a script file is not listed as a tool.

The Lua state stays alive while the tool is loaded. Locals such as a punch width survive from one pointer event to the next. The hole, book, and scale values stay read-only. A callback returns an edit. The session applies a successful edit on the UI thread as one undo step. A callback that fails leaves the book as it was.

The shipped example is `data/repository/tools/Punch.lua`. Left click punches, right click fills, plus and minus change the width.

## Where the files live

```text
repository/
  scripts/*.lua
  tools/
    Punch.lua
```

| Path | What it is |
|---|---|
| `tools/*.lua` | Canvas tools. The Tools window lists these. UTF-8. The name in the list is the file stem. |
| `scripts/*.lua` | Book scripts. Unchanged. |

A name is the file stem: letters, digits, spaces, and hyphens. Save creates `tools/`. Overwriting asks first. Delete asks, then removes that file.

## What the book window shows

**Tools → Lua tools** opens the editor. The source is what you see first. The saved-tool list is a narrow column on the side.

| Order | What | Role |
|---|---|---|
| 1 | Source | The Lua you are editing. Lines stay intact. The box scrolls down and across. The hint names the canvas callbacks. |
| 2 | Use, then Check, then Save | Use is the filled action. It loads the text in the editor onto the open book. |
| 3 | Error plate | When compile or a callback failed. The typed source stays. |

Each saved tool also appears as a mode on the editing toolbar. Clicking the active tool again returns to Create. Clicking a built-in tool unloads the Lua tool.

## The tool

The engine loads the chunk once. It then calls the functions below on that same state. A missing function is a no-op.

| Function | When |
|---|---|
| `title()` | Heading. Optional. |
| `activated()` | The tool becomes the current canvas tool. |
| `unactivated()` | Another tool is chosen. |
| `mouse_moved(event)` | The pointer moved on the book. |
| `mouse_pressed(event)` | A button went down. |
| `mouse_dragged(event)` | The pointer moved with a button down. |
| `mouse_released(event)` | A button went up. |
| `key_typed(event)` | A key was typed. `event.key` is the character, including `+` and `-`. |
| `paint()` | Overlay for this frame. Returns an array of shapes. |

A pointer event is a table:

| Field | Value |
|---|---|
| `x_mm`, `y_mm` | Pointer on the book, in millimetres. |
| `track` | Track under the pointer, or `nil`. Track 0 is the first track. |
| `start_us` | Time at `x_mm`, in microseconds, or `nil`. |
| `button` | `"left"`, `"right"`, `"middle"`, or `nil`. |
| `shift`, `ctrl`, `alt` | Modifiers. |

While a callback runs, `book`, `selection`, and `instrument` are set, as for a book script. The session copies the open book and the scales already loaded in the studio. It does not read the instrument bundles again on each pointer move. `mouse_moved` runs when the pointer on the book changes.

### What a callback may return

At most one of these keys. A second key is an error and the book stays unchanged. No table, or an empty table, leaves the book unchanged.

| Key | Effect |
|---|---|
| `add_and_merge` | Punch those holes, merging overlaps on the same track. One undo. |
| `cut` | Fill those spans. One undo. |
| `replace_holes` | Replace every hole. One undo. |
| `replace_selection` | Replace the selection. One undo. |
| `select` | Select the book holes that match those track, start, and length values. |
| `status` | Status line. Optional, and may sit beside an edit. |

### What `paint` may return

| `kind` | Fields |
|---|---|
| `hole` | `track`, `start_us`, `length_us`, optional `label`. Drawn as a contour on that track. |
| `label` | `x_mm`, `y_mm`, `text`. |
| `line` | `x1_mm`, `y1_mm`, `x2_mm`, `y2_mm`. |
| `rect` | `x_mm`, `y_mm`, `w_mm`, `h_mm`. Width and height are greater than 0. |
| `circle` | `x_mm`, `y_mm`, `r_mm`. The radius is greater than 0. |

## Time

Each callback has a 50 millisecond budget. A loop that runs longer is an error. The book stays unchanged.

The sandbox is the one in [Script engine](05-script-engine.md): no `io`, `os`, `package`, or `debug`.
