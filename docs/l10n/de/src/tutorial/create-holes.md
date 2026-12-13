# Löcher erzeugen

Ein Loch sind drei ganze Zahlen. Die Spur ist der Kernel-Index: `0` ist die erste Spur. Der Hinweis im Buchfenster zeigt diese Spur als 1. Beginn und Länge sind Mikrosekunden. Eine Länge von `1000000` ist eine Sekunde.

```lua
local note = hole(0, 0, 500000)
print(note:track(), note:start(), note:length())
```

`hole` gibt ein Loch zurück. `holes` sammelt ein Array davon zu einem holes-Wert, den der Graph tragen kann. Das Array beginnt bei Index 1. Ein Element, das kein Lochwert ist, ist ein Fehler.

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

`window_open` bittet den Host, ein Buch auf diesem Instrument zu zeigen. Das Studio öffnet ein Fenster. Ein eigenständiger Editor behält das Buch, und die Konsole sagt, dass kein Fenster hängt. Das neue Buch benutzt die Skala des Instruments. Löcher, deren Spur außerhalb dieser Skala liegt, fallen weg. Ereignisse und der Titel werden nicht kopiert, weil der übergebene Wert nur Löcher sind.

Ein leerer Instrumentenname scheitert mit `no instrument selected`. Ein unbekannter Name scheitert mit `instrument {name} not found`. Ein leerer holes-Wert öffnet kein Fenster.

Sie können `window_open` auch ein Buch übergeben. Der Host baut trotzdem ein neues Buch aus den Löchern dieses Buches und der Skala des genannten Instruments.

```lua
window_open(book_read(inputs.file), inputs.instrument)
```

Ein zurückgegebener Ausgang vom Typ `holes` nimmt den holes-Wert oder ein Array von Lochwerten:

```lua
return { out = { hole(0, 0, 1000), hole(1, 0, 1000) } }
```

Es gibt kein `Book.new` und kein `Scale.new`. [Werte erzeugen](../reference/creation.md) listet die einzigen Aufrufe, die jedes Objekt erzeugen. Ein empfangenes Loch ist nur lesbar: bauen Sie mit `hole` ein anderes, wenn Beginn oder Länge abweichen sollen.
