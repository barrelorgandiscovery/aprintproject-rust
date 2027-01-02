# Wo ein Skript läuft

Ein Skript sieht das Fenster nicht. Es sieht einen frischen Lua-Zustand, die Funktionen der [Referenz](../reference/functions.md) und die Werte, die Sie übergeben. `print` während `run` ist die Ausführungskonsole des Modelleditors, eine Zeile je Aufruf, die Argumente mit einem Tabulator verbunden.

Drei Einstiege teilen diesen Zustand.

## Modelleditor

Doppelklicken Sie ein Skriptfeld. Die Quelle ist die Datei, die Sie in diesem Feld bearbeiten. Sie liegt im Graphen `.model`, nicht im Instrumentenbestand.

Die Engine ruft drei Funktionen, jede in einem neuen Zustand. Eine Globale aus einem Aufruf ist im nächsten weg.

| Funktion | Wann |
|---|---|
| `label()` | Der Titel des Feldes. Optional. Leer wird „Skriptfeld“. |
| `ports()` | Die Stifte. Nötig, bevor das Feld laufen kann. |
| `run(inputs)` | Der Graph führt das Feld aus. `inputs` ist eine Tabelle der verbundenen Eingangsnamen. |

`print` während `label` oder `ports` wird verworfen. `print` während `run` bleibt.

## Buchkonsole

Das Buchfenster wird Dateien in `scripts/` neben den Instrumentenbündeln bearbeiten. Der Dateiname ohne `.lua` ist der Name in der Liste. Die Engine ruft `title()`, `parameters()` und `run(book, parameters)`.

Das Studio führt es im Skriptfenster aus. Der Vertrag ist die [Referenz der Buchkonsole](../reference/book-console.md). Ein Skriptfeld erhält `book`, `parameters`, `selection` und `instrument` nicht als Globale.

## Flächenwerkzeug

Eine Datei in `tools/` bleibt geladen. Die Fläche ruft `mouse_moved`, `mouse_released`, `key_typed` und `paint`. Der Vertrag ist die [Referenz der Buchwerkzeuge](../reference/book-tools.md). Die Anleitung [Ein Flächenwerkzeug](lua-tool.md) schreibt ein Stanzwerkzeug.

## Was beide aufrufen können

Jede Funktion in [Funktionen](../reference/functions.md) ist für ein Skriptfeld und für ein Buchskript registriert. Die Objekte, die diese Funktionen zurückgeben, sind nur lesbar. Ein Skript baut eine neue Löcherliste. Es ändert ein Loch nicht, das es bekommen hat.
