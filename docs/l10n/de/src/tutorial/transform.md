# Ein Buch umformen

Eine Umformung liest Löcher und schreibt andere Löcher. Ein Skriptfeld kann sie mit `book:holes()` lesen und eine neue Liste bauen. Diese Liste auf das offene Buch zurückzuschreiben ist die Buchkonsole: die Rückgabeschlüssel unten wendet ein Skriptfeld nicht an.

## Was ein Skriptfeld jetzt kann

Bauen Sie eine neue Liste aus Zahlen, die Sie schon haben, und geben Sie sie weiter. Dieses Feld macht aus einer Anzahl und einer Lücke eine Reihe Löcher auf Spur 0. Es sieht kein vorhandenes Buch an.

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

`math` ist da. `math.floor` schneidet gegen minus unendlich ab, was bei diesen positiven Längen die ganze Zahl ist, die Sie wollen.

Ein vorhandenes Buch zu zählen ist die andere Hälfte dessen, was heute geht. Siehe [Ein Buch lesen](read-a-book.md). `book_holes` liefert `ipairs` keine Löcher.

## Was der Skriptbereich ausführt

Ein Buchskript ist eine Datei wie `scripts/Shift holes.lua`. Der Bereich übergibt das offene Buch und die Parameterfelder. Das Skript gibt `replace_holes` zurück. Die Sitzung wendet diese Liste als ein Rückgängig an. Ereignisse, Titel und Metadaten bleiben.

Diese Datei ist die Verschiebung. Prüfen übersetzt sie und nennt die Zeile, wenn Lua sie ablehnt. Ausführen wendet sie an. Die Engine nimmt die Rückgabe an, wie [Fehler](errors.md) es beschreibt.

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

`book:holes()` ist ein Lua-Array, geordnet nach Spur, dann Beginn. Jedes Element ist ein Loch, also sind `:track()`, `:start()` und `:length()` die Methoden dieses Werts. Das neue Loch ist ein neuer Wert. Das alte ist unverändert.

Zwei weitere Formen gehören zur selben Konsole:

- `return { replace_selection = shifted }` ersetzt die Löcher, die beim Start des Laufs ausgewählt waren. `selection` ist diese Liste. Eine leere Auswahl ist ein Fehler, und das Buch bleibt, wie es war.
- `window_open(holes(shifted), instrument)` öffnet ein neues Buch und lässt das aktuelle Fenster unverändert. `instrument` ist der Name, der an das Fenster gebunden ist.

Ein Skript, das scheitert, wird nicht angewendet. Die vollständigen Rückgaberegeln, die Parametertypen und `holes_merge` stehen in der [Referenz der Buchkonsole](../reference/book-console.md).

Zusammenlegen, auf dieselbe Weise geschrieben:

```lua
function title()
    return "Merge overlaps"
end

function run(book)
    return { replace_holes = holes_merge(book:holes()) }
end
```

Auf jeder Spur werden Löcher, die sich überlappen oder berühren, ein Loch vom frühesten Beginn bis zum spätesten Ende. `holes_merge` gibt die Liste zurück. Es bearbeitet das Buch nicht. Sie als `replace_holes` zurückzugeben ist die Bearbeitung.
