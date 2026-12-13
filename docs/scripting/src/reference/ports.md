# Ports and run

A script box learns its pins from `ports()`. The model editor does not invent pins for a script. The book console does not use `ports()`. Its fields come from `parameters()`, documented in [Book console](book-console.md).

## `ports`

```lua
function ports()
    return {
        {
            name = "file",
            direction = "in",
            type = "file",
            optional = false,
            label = "Book file",
        },
        {
            name = "book",
            direction = "out",
            type = "book",
            optional = false,
        },
    }
end
```

| Field | Required | Values |
|---|---|---|
| `name` | yes | Input key and output key. |
| `direction` | yes | `in` or `out`. Anything else is `unknown port direction`. |
| `type` | yes | A [port type](types.md). An unknown type is `unknown port type on {name}`. |
| `optional` | no | Input defaults to required. Output defaults to optional. |
| `label` | no | Pin caption. Defaults to `name`. |

The return value is a Lua array. The first port is index 1.

`ports()` runs in its own Lua state, before `run`. It may call the host functions. It usually should not. A failure here means the box does not run.

## `label`

```lua
function label()
    return "Read book"
end
```

Optional. The string is the box title. Missing, empty, or a failure leaves the title "Script Box". `label` runs in its own state.

## `run`

```lua
function run(inputs)
    local book = book_read(inputs.file)
    return { book = book }
end
```

`inputs` is a table. Each connected input that carries a value is `inputs[name]`. Use `inputs["in"]` when the name is a Lua keyword or you prefer the bracket form. A missing key is `nil`.

The return value is a table of output name to value. Names that are not outputs are ignored. An optional output may be absent or `nil`. A required output that is absent fails with `output {name} was not returned`.

A box with no outputs may return nothing, or a table. A box that has outputs must return a table. Otherwise the error is `run must return a table of output names`.

A fresh state is built for `run`. Globals assigned in `ports()` are not visible. `inputs` is the only table the engine fills in before your function body, apart from the [functions](functions.md).

## Order

The graph runs a box after the boxes that feed it. A script with inputs and no outputs is a sink: the graph runs it for the `print` and the `window_open` calls. A script that nothing leads to, and that leads nowhere, is skipped. That skip is not an error.

## Errors the box shows

| Situation | Message |
|---|---|
| Empty source | `the script is empty` |
| No `ports` | `the script does not define ports()` |
| No `run` | `the script does not define run()` |
| Lua error | The Lua message, including the script name `script` |

The typed source stays in the dialog. Apply is what writes it onto the box. Play of a box whose `ports()` fails does not start the graph: the console says the step is not configured, and the ports sentence stays on the dialog. A failure inside `run`, and the messages a call can raise, are in [Errors](../tutorial/errors.md).
