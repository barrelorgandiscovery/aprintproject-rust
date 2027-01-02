# Book tools

The Lua tools window edits `tools/*.lua` from the instrument repository. This page is that contract. A book script still lives in `scripts/*.lua` and still uses `run(book, parameters)`. A script box does not receive these callbacks.

The functions and methods in [Functions](functions.md) and [Objects](objects.md) stay available. This page is what a canvas tool adds.

## Entry

The engine loads the chunk once and keeps that state while the tool is the current canvas tool. Locals survive from one event to the next.

| Function | Required | Result |
|---|---|---|
| [`title`](#title) | no | Heading. Missing or empty uses the file name without `.lua`. |
| [`activated`](#activated) | no | Called when the tool becomes current. |
| [`unactivated`](#unactivated) | no | Called when another tool is chosen. |
| [`mouse_moved`](#mouse_moved) | no | Pointer moved. |
| [`mouse_pressed`](#mouse_pressed) | no | Button down. |
| [`mouse_dragged`](#mouse_dragged) | no | Pointer moved with a button down. |
| [`mouse_released`](#mouse_released) | no | Button up. A punch tool usually edits here. |
| [`key_typed`](#key_typed) | no | A key. `event.key` is the character. |
| [`paint`](#paint) | no | Overlay shapes for this frame. |

## `title`

```lua
function title()
    return "Punch"
end
```

Optional. The string is the heading of the open tool.

## Pointer event

`mouse_moved`, `mouse_pressed`, `mouse_dragged`, and `mouse_released` receive one table.

| Field | Meaning |
|---|---|
| `x_mm` | Pointer along the book, in millimetres. |
| `y_mm` | Pointer across the book, in millimetres. |
| `track` | Track under the pointer. Track 0 is the first track. `nil` when the pointer is off the tracks. |
| `start_us` | Time at `x_mm`, in microseconds. |
| `button` | `"left"`, `"right"`, `"middle"`, or `nil` on a move. |
| `shift`, `ctrl`, `alt` | `true` or `false`. |

## `key_typed`

```lua
function key_typed(event)
    if event.key == "+" then
        size_mm = size_mm + 1
    end
end
```

`event.key` is the typed character. Plus and minus are `"+"` and `"-"`.

## Return keys

A callback may return a table with at most one edit key.

| Key | Effect |
|---|---|
| `add_and_merge` | Array of holes, or a holes value. Punches and merges overlaps. One undo. |
| `cut` | Array of holes, or a holes value. Fills those spans. One undo. |
| `replace_holes` | Replaces every hole. One undo. |
| `replace_selection` | Replaces the selection. One undo. |
| `select` | Selects the matching holes already on the book. |
| `status` | Status line. May sit beside an edit. |

No table, or an empty table, leaves the book unchanged.

## `paint`

```lua
function paint()
    return {
        { kind = "hole", track = 0, start_us = 0, length_us = 50000, label = "5 mm" },
    }
end
```

Returns an array. A `hole` overlay needs `track`, `start_us`, and `length_us`. A `label` overlay needs `kind = "label"`, `x_mm`, `y_mm`, and `text`. A `line` overlay needs `x1_mm`, `y1_mm`, `x2_mm`, and `y2_mm`. A `rect` overlay needs `x_mm`, `y_mm`, `w_mm`, and `h_mm`. A `circle` overlay needs `x_mm`, `y_mm`, and `r_mm`. Millimetres follow the book: `x` along the strip, `y` across it. The canvas draws the overlay as a contour. The tool does not receive a graphics context.

## Names set during a callback

| Name | Value |
|---|---|
| `book` | The open book. |
| `selection` | Array of the selected holes. |
| `instrument` | Instrument name, or `nil`. |

## Time

A callback that runs for more than 50 milliseconds is stopped. The book stays unchanged.

## Example

The file `data/repository/tools/Punch.lua` is a punch die. Left click punches. Right click fills. Plus and minus change the width.
