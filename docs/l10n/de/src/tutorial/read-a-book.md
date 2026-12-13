# Ein Buch lesen

`book_read` lädt eine `.book`-Datei. `book_active` ist das im Studio offene Buch, wenn eines offen ist. Beide geben ein [Buch](../reference/objects.md) zurück. Das Buch behält seinen Titel und wie viele Löcher es hat. Die Kopie der Löcher ist ein eigener Wert, der von `book_holes`.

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

`book:hole_count()` und `book_holes(book):count()` sind dieselbe Zahl. `notes` ist ein holes-Wert. Dieser Wert hat `count()` und sonst nichts. Es gibt keinen Index und keine Schleife darauf.

`book:holes()` ist das Array. Index 1 ist der erste, und jedes Element hat `track()`, `start()` und `length()`. Ein Skriptfeld kann das aufrufen. Der Skriptbereich schreibt Löcher zurück, wenn `run` `replace_holes` zurückgibt. Die Rückgaberegeln stehen in der [Buchkonsole](../reference/book-console.md).

Ein Dateiport kommt als Pfad, eine Zeichenkette. `book_read` ist der Weg, ihn zu öffnen. Der Sandkasten hat keine `io`-Bibliothek.

```lua
function run(inputs)
    local book = book_active()
    print("studio book", book:title())
    return {}
end
```

`book_active()` löst `no active book` aus, wenn das Studio keines hat. Im eigenständigen Modelleditor ist das der übliche Fall. Benutzen Sie dort `book_read` oder einen Bucheingang. Diesen Fehler fangen, und die anderen Meldungen, die ein Aufruf auslösen kann, steht in [Fehler](errors.md).

Ein Skalenname ist eine Zeichenkette aus `repository_scales()`. Der Skalenwert ist `repository_scale(name)` oder `repository_instrument_scale(name)`.

```lua
function run(inputs)
    for index, name in ipairs(repository_instruments()) do
        local scale = repository_instrument_scale(name)
        print(index, name, scale:name(), scale:track_count())
    end
    return {}
end
```

`ipairs` beginnt bei 1. `repository_scales()` und `repository_instruments()` sind Arrays in dieser Reihenfolge. `scale_name(scale)` ist derselbe Text wie `scale:name()`.
