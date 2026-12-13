# Book console

The Scripts dock runs `scripts/*.lua` from the instrument repository. This page is that contract. `book:holes()`, `book:scale()`, the scale methods, and `holes_merge` are registered, so a script box can call them. `title()`, `parameters()`, `selection`, `instrument`, and the return keys `replace_holes` and `replace_selection` belong to this console. A script box does not receive them. The tutorial [Transform a book](../tutorial/transform.md) shows a box you can run now and the file the console will run.

The functions and methods in [Functions](functions.md) and [Objects](objects.md) stay available. This page is what the console adds.

## Entry

A new state is built for `title()`, for `parameters()`, and again for `run()`.

| Function | Required | Result |
|---|---|---|
| [`title`](#title) | no | Heading. Missing or empty uses the file name without `.lua`. |
| [`parameters`](#parameters) | no | Array of parameter tables. Missing means no fields. |
| `run(book, parameters)` | yes | A result table, or nothing when the script only prints or only calls `window_open`. |

## `title`

```lua
function title()
    return "Shift holes"
end
```

Optional. The string is the heading of the open script. A missing function, or an empty string, uses the file name without `.lua`.

## `parameters`

```lua
function parameters()
    return {
        { name = "shift_us", label = "Shift", type = "integer", default = 1000000 },
    }
end
```

Optional. Returns the fields the dock shows. A missing function means the dock shows no fields. The return value is a Lua array. Index 1 is the first field. A table of named keys produces no fields.

`run` is always called as `run(book, parameters)`. A function written `function run(book)` still runs. `parameters` is an empty table when the script declares none.

### Parameter table

| Field | Meaning |
|---|---|
| `name` | Key in the `parameters` table. |
| `type` | `integer`, `decimal`, `text`, `bool`, or `instrument`. |
| `default` | Starting value. |
| `label` | Field caption. Defaults to `name`. |

`parameters()` returns a Lua array. Index 1 is the first field.

`instrument` is a name chosen from the repository. An unknown default is shown empty. Run with that field still empty fails before `run`.

When the declared fields change, the first Run rebuilds them and does not touch the book. The next Run uses the fields.

## Names set for `run`

| Name | Value |
|---|---|
| `book` | The open book. Same value as the first argument. |
| `parameters` | The field values. Same table as the second argument. |
| `selection` | Lua array of the selected holes, ordered by track, then start. Empty when nothing is selected. |
| `instrument` | The instrument name bound to this window, or `nil`. |

A script box does not see `selection` or `instrument`.

## Methods on the book and the scale

These sit on the wrappers from [Objects](objects.md). They only read. A script box can call them.

### `holes`

```lua
book:holes()
```

Returns a Lua array of hole values, index 1 first, ordered by track, then start, then id. This is the list a transformation walks with `ipairs`. It is not the holes value from `book_holes`, which only has `count()`.

### `scale`

```lua
book:scale()
```

Returns the book’s scale. The scale methods already bound, and the two below, apply to it.

### `track`

```lua
scale:track(index)
```

`index` is the kernel track index, from 0. Returns a table.

| Field | Value |
|---|---|
| `kind` | `silent`, `note`, `percussion`, `register_start`, or `register_reset` |
| `midi` | MIDI number, or `nil` when the track has none |
| `group` | Pipe-stop group, or `nil` |
| `stop` | Register stop, or `nil` |

An index outside the scale fails the call.

### `mm_to_time`

```lua
scale:mm_to_time(mm)
```

`mm` is a number of millimetres. Returns microseconds as an integer. The conversion truncates toward zero.

### `time_to_mm`

```lua
scale:time_to_mm(us)
```

`us` is microseconds. Returns millimetres.

`note:track()`, `note:start()`, and `note:length()` are the hole methods already bound. `book:holes()` is what makes them reachable for holes that already exist.

## `holes_merge`

```lua
holes_merge(book:holes())
```

Accepts a holes value or a Lua array of holes. Returns a holes value. On each track, holes that overlap or touch become one hole from the earliest start to the latest end. Other tracks stay separate. The open book is unchanged until the script returns that value as `replace_holes`.

## Return keys

The table has at most one of these keys. A second key is an error. No table, or an empty table, leaves the book unchanged. `print` is kept either way.

## `replace_holes`

A Lua array of holes, or a holes value. Replaces every hole. Events, the title, and the metadata stay. The selection is cleared. One undo step.

## `replace_selection`

A Lua array of holes, or a holes value. Removes the holes selected at the start of the run and adds these. Other holes stay. The new holes become the selection. One undo step. An empty selection is an error and the book stays unchanged.

Each hole is checked before any edit. A track outside the book’s scale, or a length below 1 microsecond, rejects the whole result. The start may be negative.

`window_open(holes, instrument)` still asks for a new book. The window that ran the script stays as it was, unless the script also returned a replace. A failed run discards `window_open` calls made during that run. The messages, and what a script box does with the same failure, are in [Errors](../tutorial/errors.md).

## Files

`scripts/*.lua` in the repository that holds the instrument bundles. Save creates the folder. The name is the file stem: letters, digits, spaces, and hyphens. A name that leaves `scripts/` is refused.

The product rules for the dock, the undo step, and the three example files are in `specs/07-book-scripts.md`.
