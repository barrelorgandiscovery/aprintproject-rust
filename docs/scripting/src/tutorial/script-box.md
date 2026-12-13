# A script box

This is the smallest box that runs. Fill template in the script dialog inserts a close relative of it.

```lua
function label()
    return "Script Box"
end

function ports()
    return {
        { name = "in", direction = "in", type = "book", optional = false },
        { name = "out", direction = "out", type = "holes", optional = true },
    }
end

function run(inputs)
    print("holes", inputs["in"]:hole_count())
    return { out = book_holes(inputs["in"]) }
end
```

`ports()` returns a Lua array. The first port is index 1. A table written as `{ file = { ... }, book = { ... } }` produces no ports, because those keys are names, not `1` and `2`.

Each port table has:

| Field | Meaning |
|---|---|
| `name` | The key in `inputs`, and the key you return. Required. |
| `direction` | `"in"` or `"out"`. |
| `type` | One of the [port types](../reference/types.md). |
| `optional` | Defaults to false on an input and true on an output. |
| `label` | Text drawn on the pin. Defaults to `name`. |

Apply writes the source onto the box and rebuilds the pins. A script that does not load, or whose `ports()` fails, does not run. The dialog keeps the text and shows the error.

`run` receives only the inputs that are connected and carry a value. A missing input is `nil`. Check it before you call a method:

```lua
function run(inputs)
    if inputs["in"] == nil then
        print("no book")
        return {}
    end
    return { out = book_holes(inputs["in"]) }
end
```

Return a table of output name to value. An optional output may be left out. A required output that is missing fails the box. A box with no outputs may return nothing.

Methods use a colon. `inputs["in"]:hole_count()` is the book’s method. `inputs["in"].hole_count()` is not.

What a failure does to the graph, and the messages a call can raise, are in [Errors](errors.md).
