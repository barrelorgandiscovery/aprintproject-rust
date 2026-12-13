# Ports und Lauf

Ein Skriptfeld lernt seine Stifte aus `ports()`. Der Modelleditor erfindet für ein Skript keine Stifte. Die Buchkonsole benutzt `ports()` nicht. Ihre Felder kommen aus `parameters()`, beschrieben in [Buchkonsole](book-console.md).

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

| Feld | Nötig | Werte |
|---|---|---|
| `name` | ja | Eingangsschlüssel und Ausgangsschlüssel. |
| `direction` | ja | `in` oder `out`. Alles andere ist `unknown port direction`. |
| `type` | ja | Ein [Porttyp](types.md). Ein unbekannter Typ ist `unknown port type on {name}`. |
| `optional` | nein | Ein Eingang ist standardmäßig nötig. Ein Ausgang ist standardmäßig optional. |
| `label` | nein | Beschriftung des Stifts. Standard ist `name`. |

Der Rückgabewert ist ein Lua-Array. Der erste Port hat den Index 1.

`ports()` läuft in seinem eigenen Lua-Zustand, vor `run`. Es darf die Host-Funktionen rufen. Es sollte das meist nicht. Ein Fehlschlag hier heißt, das Feld läuft nicht.

## `label`

```lua
function label()
    return "Read book"
end
```

Optional. Die Zeichenkette ist der Titel des Kastens. Fehlt sie, ist sie leer, oder scheitert sie, bleibt der Titel „Skriptfeld“. `label` läuft in seinem eigenen Zustand.

## `run`

```lua
function run(inputs)
    local book = book_read(inputs.file)
    return { book = book }
end
```

`inputs` ist eine Tabelle. Jeder verbundene Eingang, der einen Wert trägt, ist `inputs[name]`. Benutzen Sie `inputs["in"]`, wenn der Name ein Lua-Schlüsselwort ist oder Sie die Klammern vorziehen. Ein fehlender Schlüssel ist `nil`.

Der Rückgabewert ist eine Tabelle von Ausgangsname zu Wert. Namen, die keine Ausgänge sind, werden ignoriert. Ein optionaler Ausgang darf fehlen oder `nil` sein. Ein nötiger Ausgang, der fehlt, scheitert mit `output {name} was not returned`.

Ein Kasten ohne Ausgänge darf nichts zurückgeben, oder eine Tabelle. Ein Kasten mit Ausgängen muss eine Tabelle zurückgeben. Sonst ist der Fehler `run must return a table of output names`.

Für `run` wird ein frischer Zustand gebaut. Globale, die in `ports()` gesetzt wurden, sind nicht sichtbar. `inputs` ist die einzige Tabelle, die die Engine vor dem Rumpf Ihrer Funktion füllt, neben den [Funktionen](functions.md).

## Reihenfolge

Der Graph führt einen Kasten aus, nachdem die Kästen gelaufen sind, die ihn speisen. Ein Skript mit Eingängen und ohne Ausgänge ist eine Senke: der Graph führt es für die Aufrufe `print` und `window_open` aus. Ein Skript, zu dem nichts führt und das nirgendwohin führt, wird übersprungen. Dieses Überspringen ist kein Fehler.

## Fehler, die der Kasten zeigt

| Lage | Meldung |
|---|---|
| Leere Quelle | `the script is empty` |
| Kein `ports` | `the script does not define ports()` |
| Kein `run` | `the script does not define run()` |
| Lua-Fehler | Die Lua-Meldung, einschließlich des Skriptnamens `script` |

Die getippte Quelle bleibt im Dialog. Übernehmen schreibt sie auf den Kasten. Abspielen eines Kastens, dessen `ports()` scheitert, startet den Graphen nicht: die Konsole sagt, der Schritt sei nicht eingerichtet, und der Portsatz bleibt am Dialog. Ein Fehlschlag in `run` und die Meldungen, die ein Aufruf auslösen kann, stehen in [Fehler](../tutorial/errors.md).
