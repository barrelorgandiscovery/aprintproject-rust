# Transform a book

A transformation reads holes and writes other holes. A script box can read them with `book:holes()` and can build a new list. Writing that list back onto the open book is the book console: the return keys below are not applied by a script box.

## What a script box can do now

Build a new list from numbers you already have, then hand it on. This box turns a count and a gap into a row of holes on track 0. It does not look at an existing book.

```lua
function label()
    return "Row of holes"
end

function ports()
    return {
        { name = "count", direction = "in", type = "integer", optional = false },
        { name = "gap_us", direction = "in", type = "integer", optional = false },
        { name = "out", direction = "out", type = "holes", optional = false },
    }
end

function run(inputs)
    local made = {}
    for i = 1, inputs.count do
        local start = (i - 1) * inputs.gap_us
        made[i] = hole(0, start, math.floor(inputs.gap_us / 2))
    end
    return { out = holes(made) }
end
```

`math` is available. `math.floor` truncates toward minus infinity, which for these positive lengths is the integer you want.

Counting an existing book is the other half of what works today. See [Read a book](read-a-book.md). `book_holes` does not yield holes to `ipairs`.

## What the Scripts dock runs

A book script is a file such as `scripts/Shift holes.lua`. The dock passes the open book and the parameter fields. The script returns `replace_holes`. The session applies that list as one undo. Events, the title, and the metadata stay.

This file is the shift transformation. Check compiles it and names the line when Lua rejects it. Run applies it. The engine accepts the return, as [Errors](errors.md) describes.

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

`book:holes()` is a Lua array ordered by track, then start. Each element is a hole, so `:track()`, `:start()`, and `:length()` are the methods on that value. The new hole is a new value. The old one is unchanged.

Two other shapes belong to the same console:

- `return { replace_selection = shifted }` replaces the holes that were selected when the run started. `selection` is that list. An empty selection is an error and the book stays as it was.
- `window_open(holes(shifted), instrument)` opens a new book and leaves the current window unchanged. `instrument` is the name bound to the window.

A script that fails does not apply. The full return rules, the parameter types, and `holes_merge` are in the [book console reference](../reference/book-console.md).

Merge, written the same way:

```lua
function title()
    return "Merge overlaps"
end

function run(book)
    return { replace_holes = holes_merge(book:holes()) }
end
```

On each track, holes that overlap or touch become one hole from the earliest start to the latest end. `holes_merge` returns the list. It does not edit the book. Returning it as `replace_holes` is the edit.
