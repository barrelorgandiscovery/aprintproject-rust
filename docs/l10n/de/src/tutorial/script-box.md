# Ein Skriptfeld

Das ist der kleinste Kasten, der läuft. Vorlage füllen im Skriptdialog setzt einen nahen Verwandten davon ein.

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

`ports()` gibt ein Lua-Array zurück. Der erste Port hat den Index 1. Eine Tabelle `{ file = { ... }, book = { ... } }` erzeugt keine Ports, weil diese Schlüssel Namen sind, nicht `1` und `2`.

Jede Porttabelle hat:

| Feld | Bedeutung |
|---|---|
| `name` | Der Schlüssel in `inputs` und der Schlüssel, den Sie zurückgeben. Nötig. |
| `direction` | `"in"` oder `"out"`. |
| `type` | Einer der [Porttypen](../reference/types.md). |
| `optional` | An einem Eingang standardmäßig falsch, an einem Ausgang standardmäßig wahr. |
| `label` | Text am Stift. Standard ist `name`. |

Übernehmen schreibt die Quelle auf den Kasten und baut die Stifte neu. Ein Skript, das nicht lädt, oder dessen `ports()` scheitert, läuft nicht. Der Dialog behält den Text und zeigt den Fehler.

`run` erhält nur die Eingänge, die verbunden sind und einen Wert tragen. Ein fehlender Eingang ist `nil`. Prüfen Sie ihn, bevor Sie eine Methode rufen:

```lua
function run(inputs)
    if inputs["in"] == nil then
        print("no book")
        return {}
    end
    return { out = book_holes(inputs["in"]) }
end
```

Geben Sie eine Tabelle von Ausgangsname zu Wert zurück. Ein optionaler Ausgang darf fehlen. Ein nötiger Ausgang, der fehlt, lässt den Kasten scheitern. Ein Kasten ohne Ausgänge darf nichts zurückgeben.

Methoden nehmen einen Doppelpunkt. `inputs["in"]:hole_count()` ist die Methode des Buches. `inputs["in"].hole_count()` ist es nicht.

Was ein Fehlschlag mit dem Graphen macht, und die Meldungen, die ein Aufruf auslösen kann, stehen in [Fehler](errors.md).
