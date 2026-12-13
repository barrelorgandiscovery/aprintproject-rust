# Errors

A call that cannot do its job raises. It does not return `nil` plus a message. `error("...")` raises in the same way. The console and the dialog show one string. What that string does to the book, the graph, and `print` depends on whether you catch it, and on which function was running.

## The shape of the message

Three shapes show up.

A sentence from the engine, with no traceback. `ports()`, `parameters()`, and the check of a return value use this shape. `output count was not returned` is one.

`runtime error:` followed by the sentence, then `stack traceback:`. A host refusal is the sentence alone:

```text
runtime error: no active book
stack traceback:
	[C]: in function 'book_active'
	[string "script"]:1: in function 'run'
```

`error("nope")` and a Lua mistake add the chunk and the line: `runtime error: [string "script"]:1: nope`. The chunk name is `script` for every script.

A conversion failure, with a traceback and without the `runtime error:` prefix. `bad argument #1: error converting Lua string to i64 (expected number or string coercible to number)`. A value of the wrong kind names the wrapper: `LuaHole` is a hole, `LuaBook` is a book, `LuaScale` is a scale. `error converting Lua string to userdata (expected userdata of type 'LuaHole')` means `holes` was given a string.

`pcall` catches all three. The first result is `false`. The second is that whole string, traceback included. Search it for the sentence. The text is longer than `no active book` on its own.

## Catching one

Catch a failure you can continue past: a missing file, a studio with no open book, a scale name that is not in the repository. Leave a failure uncaught when the box should stop. The console then shows the original message, at the line that raised.

```lua
function ports()
    return {
        { name = "file", direction = "in", type = "file", optional = true },
        { name = "count", direction = "out", type = "integer", optional = true },
    }
end

function run(inputs)
    if inputs.file == nil or inputs.file == "" then
        print("no file")
        return {}
    end
    local ok, book = pcall(book_read, inputs.file)
    if not ok then
        print(book)
        return {}
    end
    return { count = book:hole_count() }
end
```

`count` is optional, so `{}` is a valid return. A required output that you leave out still fails the box, with `output count was not returned`, after you caught the read. Catching keeps this `run` alive. The ports stay in force.

A missing input is `nil` until you use it. `book:title()` on `nil` is `attempt to index a nil value`. Test for `nil` before the call, as in [A script box](script-box.md).

Methods take a colon. `book.hole_count()` fails with `bad argument self to LuaBook.hole_count`, because the book was not passed as `self`.

`window_open` asks the host when the call returns. A later error, caught or not, does not take that request back.

`error("count must be at least 1")` stops the run with your sentence. Calling `error` on a string you already caught from `pcall` wraps it a second time, so the console shows your new line and the original text under it.

`string`, `pcall`, and `error` are in the [sandbox](../reference/sandbox.md). A missing file is the message from `book_read`.

## A script box

| Function | When it raises |
|---|---|
| `label()` | The title becomes "Script Box". The box can still run. |
| The chunk, or `ports()` | Apply keeps the source and shows this message. Play does not start the graph. The console says `Step {title} is not configured`. The sentence from `ports()` stays on the dialog. |
| `run()` | The execution console shows the message and the graph stops. Later boxes do not run. Boxes that already finished stay finished, including a window they opened. This box produces no outputs. `print` lines from this call are dropped. The studio book stays as it was: a script box does not edit it. |

Stop in the model editor is checked between boxes. A `run` that has started runs until it returns or raises. A script box has no time limit. A box that nothing leads to is skipped, and that skip is not an error. Both are in [Ports and run](../reference/ports.md) and [Sandbox](../reference/sandbox.md).

A box with no outputs may return nothing. A box with outputs must return a table. Those checks run after `run` returns, and they stop the graph the same way a Lua error does.

## A book script

The session writes holes only when `run` returns a result it accepts. An error, a rejected result, or a missing `run` leaves the book as it was. Every returned hole is checked before any hole is written, so a bad track or a short length rejects the whole list. `print` from a failed call is dropped with the error. `print` from a call that returns is kept, including when the return changes nothing.

Returning nothing, or `{}`, is success and changes nothing. Returning a number or a string is `run must return a table`.

`title()` that raises becomes an empty title. The check still succeeds, and an empty title uses the file name. `parameters()` that raises fails the check, so the script does not run.

The [book console](../reference/book-console.md) drops `window_open` requests from a failed run. A script box keeps a request that already returned. The five-second limit and Stop inside a book script are specified and are not active in the engine today.

Returning `replace_selection` when nothing was selected succeeds in the engine today. The book console contract treats that case as an error and leaves the book unchanged.

## Messages

The sentence in the middle of the string is the part worth matching. The wrapper and the traceback change with the shape above.

### Loading a script box

| Message | Cause |
|---|---|
| `the script is empty` | The source is blank. |
| `syntax error: [string "script"]:…` | The chunk did not compile. The line number is in the message. |
| `the script does not define ports()` | No `ports`. |
| `port is missing name` | The same form for `direction` and `type`. |
| `unknown port direction …` | The direction is neither `in` nor `out`. |
| `unknown port type on {name}` | The type is not a [port type](../reference/types.md). |

### Loading a book script

| Message | Cause |
|---|---|
| `the script is empty` | The source is blank. |
| `syntax error: [string "script"]:…` | The chunk did not compile. |
| `the script does not define run()` | No `run`. |
| `a parameter is missing name` | A parameter table has no `name`. |
| `unknown parameter type …` | The type is not `integer`, `decimal`, `text`, `bool`, or `instrument`. |
| `a bool parameter default must be true or false` | The default is some other value. |
| `a text parameter default must be a string` | A `text` or `instrument` default is not a string. A number is accepted and stored as text. |
| `runtime error: expected an integer` | An `integer` default is not a whole number. No traceback: the default is checked after `parameters()` returns. |
| `runtime error: expected a number` | A `decimal` default is not a number. Same timing. |

### Calls

These are raised inside the call, so the string has a traceback.

| Sentence | Call |
|---|---|
| `no active book` | `book_active()` with no studio book. That is the usual case in the standalone model editor. |
| `scale {name} not found` | `repository_scale`. |
| `instrument {name} not found` | `repository_instrument_scale`, and `window_open` with a name the repository does not have. |
| `no instrument selected` | `window_open` with an empty instrument name. |
| `Could not read {path}: …` | `book_read` or `midi_read` could not open the path. The system text follows the colon. |
| `Could not write {path}: …` | `midi_write` could not write the path. |
| `SMPTE MIDI timing is not supported` | `midi_read`. The file uses SMPTE time. |
| `midi pulses per quarter is 0` | `midi_read`. |
| `midi tempo is 0` | `midi_read`. |
| `semitones do not fit` | `midi_holes`. The shift does not fit in a 32-bit integer. |
| `lyric list has {n} lines and the file has {m}` | `midi_lyrics`. The array length is not `lyric_count()`. |
| `track does not fit` | `hole`: the track is negative or does not fit in an unsigned 16-bit number. |
| `window_open expects a book or holes` | The first argument is neither. |
| `track {index} is outside the scale` | `scale:track`. The index starts at 0. |
| `expected a number` | `scale:mm_to_time`. |
| `expected an integer` | `scale:time_to_mm`. A whole number written as a float is accepted. `1.5` is not. |

A file that opens and is not a book fails with the reader's sentence, still under `runtime error:`. Two of them are `root element is not virtualBook` and `book is missing scale`.

`repository_scales()` and `repository_instruments()` return an empty array when the host has nothing. That is not an error.

`window_open` skips a hole whose track is outside the instrument's scale. An empty holes value opens no window. Neither case raises.

`book:holes()`, `book:scale()`, `scale:track`, `scale:mm_to_time`, and `scale:time_to_mm` are on the values a script box already holds, so those track and number errors can happen in a script box as well as in a book script.

A wrong argument type is a conversion error. `hole` wants three numbers. `holes` wants a Lua array of hole values. `book_holes` wants a book. `scale_name` wants a scale. `midi_holes` wants a midi value, a scale, and an integer. The userdata name in the message is `LuaHole`, `LuaBook`, `LuaScale`, or `LuaMidi`.

### What a script box returns

Checked after `run` returns. No traceback. The graph stops as it does for a Lua error.

| Message | Cause |
|---|---|
| `run must return a table of output names` | The box has outputs, and `run` returned something other than a table, including nothing. |
| `output {name} was not returned` | A required output is missing or `nil`. An optional output may be missing. |
| `returned value is not {type}` | The value does not match the port. `{type}` is `text`, `integer`, `decimal`, `bool`, `file`, `scale`, `book`, `holes`, `midi`, or `book_or_holes`. A float is not an integer. An integer is a valid decimal. `1` and `0` are not booleans. A `midi` output wants the value from `midi_read`, `midi_lyrics`, or a `midi` input. |

A box with no outputs ignores whatever `run` returns. A `run` that raises still fails.

### What a book script returns

Checked after `run` returns. No traceback. The book stays unchanged.

| Message | Cause |
|---|---|
| `run must return a table` | The return is neither a table nor `nil`. |
| `run returned both replace_holes and replace_selection` | The table has both keys. One key is the edit. |
| `returned value is not holes` | The value is neither a holes value nor an array of holes. |
| `track {n} is outside the scale` | One hole's track is not on this book. The whole list is rejected. |
| `a hole length must be at least 1 microsecond` | A length is 0 or negative. The start may be negative. `hole` itself accepts a short length; this check is what rejects it. |

`hole` with a track of `70000` or `-1` never reaches that table. It raises `track does not fit` first.
