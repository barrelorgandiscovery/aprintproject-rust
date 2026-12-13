# Read a book

`book_read` loads a `.book` file. `book_active` is the book open in the studio, when one is open. Both return a [book](../reference/objects.md). The book remembers its title and how many holes it has. The copy of the holes is a separate value from `book_holes`.

```lua
function label()
    return "Count holes"
end

function ports()
    return {
        { name = "file", direction = "in", type = "file", optional = false },
        { name = "count", direction = "out", type = "integer", optional = false },
    }
end

function run(inputs)
    local book = book_read(inputs.file)
    local notes = book_holes(book)
    print(book:title(), notes:count())
    return { count = book:hole_count() }
end
```

`book:hole_count()` and `book_holes(book):count()` are the same number. `notes` is a holes value. That value has `count()` and nothing else. There is no index and no loop on it.

`book:holes()` is the array. It is index 1 first, and each element has `track()`, `start()`, and `length()`. A script box can call it. The Scripts dock writes holes back when `run` returns `replace_holes`. The return rules are in the [book console](../reference/book-console.md).

A file port arrives as a path string. `book_read` is the way to open it. The sandbox has no `io` library.

```lua
function run(inputs)
    local book = book_active()
    print("studio book", book:title())
    return {}
end
```

`book_active()` raises `no active book` when the studio has none. In the standalone model editor that is the usual case. Use `book_read`, or a book input, there. Catching that error, and the other messages a call can raise, are in [Errors](errors.md).

A scale name is a string from `repository_scales()`. The scale value is `repository_scale(name)` or `repository_instrument_scale(name)`.

```lua
function run(inputs)
    for index, name in ipairs(repository_instruments()) do
        local scale = repository_instrument_scale(name)
        print(index, name, scale:name(), scale:track_count())
    end
    return {}
end
```

`ipairs` starts at 1. `repository_scales()` and `repository_instruments()` are arrays in that order. `scale_name(scale)` is the same text as `scale:name()`.
