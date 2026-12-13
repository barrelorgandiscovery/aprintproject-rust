# Create holes

A hole is three integers. The track is the kernel index: `0` is the first track. The book window’s tooltip shows that track as 1. Start and length are microseconds. A length of `1000000` is one second.

```lua
local note = hole(0, 0, 500000)
print(note:track(), note:start(), note:length())
```

`hole` returns one hole. `holes` collects an array of them into a holes value the graph can carry. The array is index 1 first. A hole that is not a hole value is an error.

```lua
function label()
    return "Four notes"
end

function ports()
    return {
        { name = "instrument", direction = "in", type = "text", optional = false },
        { name = "out", direction = "out", type = "holes", optional = false },
    }
end

function run(inputs)
    local made = {}
    for i = 1, 4 do
        local start = (i - 1) * 500000
        made[i] = hole(0, start, 400000)
    end
    local notes = holes(made)
    print("built", notes:count())
    window_open(notes, inputs.instrument)
    return { out = notes }
end
```

`window_open` asks the host to show a book on that instrument. The studio opens a window. A standalone editor keeps the book and the console says no window is attached. The new book uses the instrument’s scale. Holes whose track is outside that scale are dropped. Events and the title are not copied, because the value you passed is only holes.

An empty instrument name fails with `no instrument selected`. An unknown name fails with `instrument {name} not found`. An empty holes value opens no window.

You can pass a book to `window_open` as well. The host still builds a new book from that book’s holes and the named instrument’s scale.

```lua
window_open(book_read(inputs.file), inputs.instrument)
```

A returned output of type `holes` accepts either the holes value or an array of hole values:

```lua
return { out = { hole(0, 0, 1000), hole(1, 0, 1000) } }
```

There is no `Book.new` and no `Scale.new`. [Creating values](../reference/creation.md) lists the only calls that produce each object. A hole you received is read-only: build another hole with `hole` when the start or the length should differ.
