# Een boek lezen

`book_read` laadt een `.book`-bestand. `book_active` is het boek dat in de studio open is, als er een open is. Beide geven een [boek](../reference/objects.md) terug. Het boek onthoudt zijn titel en hoeveel gaten het heeft. De kopie van de gaten is een aparte waarde, die van `book_holes`.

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

`book:hole_count()` en `book_holes(book):count()` zijn hetzelfde getal. `notes` is een holes-waarde. Die waarde heeft `count()` en verder niets. Er is geen index en geen lus erop.

`book:holes()` is de array. Index 1 is de eerste, en elk element heeft `track()`, `start()` en `length()`. Een scriptvak kan die aanroepen. Het scriptpaneel schrijft gaten terug als `run` `replace_holes` teruggeeft. De terugkeerregels staan in de [boekconsole](../reference/book-console.md).

Een bestandspoort komt aan als een pad, een tekenreeks. `book_read` is de manier om hem te openen. De sandbox heeft geen `io`-bibliotheek.

```lua
function run(inputs)
    local book = book_active()
    print("studio book", book:title())
    return {}
end
```

`book_active()` werpt `no active book` op als de studio er geen heeft. In de losse modelbewerker is dat het gewone geval. Gebruik daar `book_read`, of een bookingang. Die fout vangen, en de andere meldingen die een aanroep kan opwerpen, staat in [Fouten](errors.md).

Een schaalnaam is een tekenreeks uit `repository_scales()`. De schaalwaarde is `repository_scale(name)` of `repository_instrument_scale(name)`.

```lua
function run(inputs)
    for index, name in ipairs(repository_instruments()) do
        local scale = repository_instrument_scale(name)
        print(index, name, scale:name(), scale:track_count())
    end
    return {}
end
```

`ipairs` begint bij 1. `repository_scales()` en `repository_instruments()` zijn arrays in die volgorde. `scale_name(scale)` is dezelfde tekst als `scale:name()`.
