# Buchkonsole

Der Skriptbereich führt `scripts/*.lua` aus dem Instrumentenbestand aus. Diese Seite ist dieser Vertrag. `book:holes()`, `book:scale()`, die Skalenmethoden und `holes_merge` sind registriert, ein Skriptfeld kann sie also rufen. `title()`, `parameters()`, `selection`, `instrument` und die Rückgabeschlüssel `replace_holes` und `replace_selection` gehören zu dieser Konsole. Ein Skriptfeld erhält sie nicht. Die Anleitung [Ein Buch umformen](../tutorial/transform.md) zeigt einen Kasten, den Sie jetzt ausführen können, und die Datei, die die Konsole ausführen wird.

Die Funktionen und Methoden in [Funktionen](functions.md) und [Objekte](objects.md) bleiben verfügbar. Diese Seite ist, was die Konsole hinzufügt.

## Einstieg

Ein neuer Zustand wird für `title()`, für `parameters()` und noch einmal für `run()` gebaut.

| Funktion | Nötig | Ergebnis |
|---|---|---|
| [`title`](#title) | nein | Überschrift. Fehlt sie oder ist sie leer, gilt der Dateiname ohne `.lua`. |
| [`parameters`](#parameters) | nein | Array von Parametertabellen. Fehlt es, gibt es keine Felder. |
| `run(book, parameters)` | ja | Eine Ergebnistabelle, oder nichts, wenn das Skript nur druckt oder nur `window_open` ruft. |

## `title`

```lua
function title()
    return "Shift holes"
end
```

Optional. Die Zeichenkette ist die Überschrift des offenen Skripts. Eine fehlende Funktion oder eine leere Zeichenkette benutzt den Dateinamen ohne `.lua`.

## `parameters`

```lua
function parameters()
    return {
        { name = "shift_us", label = "Shift", type = "integer", default = 1000000 },
    }
end
```

Optional. Gibt die Felder zurück, die der Bereich zeigt. Eine fehlende Funktion heißt, der Bereich zeigt keine Felder. Der Rückgabewert ist ein Lua-Array. Index 1 ist das erste Feld. Eine Tabelle benannter Schlüssel erzeugt keine Felder.

`run` wird immer als `run(book, parameters)` gerufen. Eine Funktion `function run(book)` läuft trotzdem. `parameters` ist eine leere Tabelle, wenn das Skript keine erklärt.

### Parametertabelle

| Feld | Bedeutung |
|---|---|
| `name` | Schlüssel in der Tabelle `parameters`. |
| `type` | `integer`, `decimal`, `text`, `bool` oder `instrument`. |
| `default` | Anfangswert. |
| `label` | Beschriftung des Feldes. Standard ist `name`. |

`parameters()` gibt ein Lua-Array zurück. Index 1 ist das erste Feld.

`instrument` ist ein Name aus dem Bestand. Ein unbekannter Standard wird leer gezeigt. Ausführen mit diesem Feld noch leer scheitert vor `run`.

Wenn die erklärten Felder sich ändern, baut das erste Ausführen sie neu und rührt das Buch nicht an. Das nächste Ausführen benutzt die Felder.

## Namen, die für `run` gesetzt sind

| Name | Wert |
|---|---|
| `book` | Das offene Buch. Derselbe Wert wie das erste Argument. |
| `parameters` | Die Feldwerte. Dieselbe Tabelle wie das zweite Argument. |
| `selection` | Lua-Array der ausgewählten Löcher, geordnet nach Spur, dann Beginn. Leer, wenn nichts ausgewählt ist. |
| `instrument` | Der an dieses Fenster gebundene Instrumentenname, oder `nil`. |

Ein Skriptfeld sieht `selection` und `instrument` nicht.

## Methoden an Buch und Skala

Sie sitzen auf den Hüllen aus [Objekte](objects.md). Sie lesen nur. Ein Skriptfeld kann sie rufen.

### `holes`

```lua
book:holes()
```

Gibt ein Lua-Array von Lochwerten zurück, Index 1 zuerst, geordnet nach Spur, dann Beginn, dann id. Das ist die Liste, die eine Umformung mit `ipairs` abgeht. Es ist nicht der holes-Wert von `book_holes`, der nur `count()` hat.

### `scale`

```lua
book:scale()
```

Gibt die Skala des Buches zurück. Die schon gebundenen Skalenmethoden und die beiden unten gelten dafür.

### `track`

```lua
scale:track(index)
```

`index` ist der Kernel-Spurindex, ab 0. Gibt eine Tabelle zurück.

| Feld | Wert |
|---|---|
| `kind` | `silent`, `note`, `percussion`, `register_start` oder `register_reset` |
| `midi` | MIDI-Nummer, oder `nil`, wenn die Spur keine hat |
| `group` | Registergruppe, oder `nil` |
| `stop` | Register, oder `nil` |

Ein Index außerhalb der Skala lässt den Aufruf scheitern.

### `mm_to_time`

```lua
scale:mm_to_time(mm)
```

`mm` ist eine Zahl von Millimetern. Gibt Mikrosekunden als ganze Zahl zurück. Die Umrechnung schneidet gegen null ab.

### `time_to_mm`

```lua
scale:time_to_mm(us)
```

`us` sind Mikrosekunden. Gibt Millimeter zurück.

`note:track()`, `note:start()` und `note:length()` sind die schon gebundenen Lochmethoden. `book:holes()` macht sie für Löcher erreichbar, die es schon gibt.

## `holes_merge`

```lua
holes_merge(book:holes())
```

Nimmt einen holes-Wert oder ein Lua-Array von Löchern. Gibt einen holes-Wert zurück. Auf jeder Spur werden Löcher, die sich überlappen oder berühren, ein Loch vom frühesten Beginn bis zum spätesten Ende. Andere Spuren bleiben getrennt. Das offene Buch ist unverändert, bis das Skript diesen Wert als `replace_holes` zurückgibt.

## Rückgabeschlüssel

Die Tabelle hat höchstens einen dieser Schlüssel. Ein zweiter Schlüssel ist ein Fehler. Keine Tabelle, oder eine leere Tabelle, lässt das Buch unverändert. `print` bleibt in beiden Fällen.

## `replace_holes`

Ein Lua-Array von Löchern oder ein holes-Wert. Ersetzt jedes Loch. Ereignisse, Titel und Metadaten bleiben. Die Auswahl wird geleert. Ein Rückgängig-Schritt.

## `replace_selection`

Ein Lua-Array von Löchern oder ein holes-Wert. Entfernt die Löcher, die am Anfang des Laufs ausgewählt waren, und fügt diese hinzu. Andere Löcher bleiben. Die neuen Löcher werden die Auswahl. Ein Rückgängig-Schritt. Eine leere Auswahl ist ein Fehler, und das Buch bleibt unverändert.

Jedes Loch wird geprüft, bevor irgendetwas bearbeitet wird. Eine Spur außerhalb der Skala des Buches oder eine Länge unter 1 Mikrosekunde weist das ganze Ergebnis ab. Der Beginn darf negativ sein.

`window_open(holes, instrument)` bittet weiter um ein neues Buch. Das Fenster, das das Skript ausgeführt hat, bleibt, wie es war, außer das Skript hat auch einen Ersatz zurückgegeben. Ein gescheiterter Lauf verwirft `window_open`-Aufrufe aus diesem Lauf. Die Meldungen, und was ein Skriptfeld mit demselben Fehlschlag macht, stehen in [Fehler](../tutorial/errors.md).

## Dateien

`scripts/*.lua` in dem Bestand, der die Instrumentenbündel hält. Speichern legt den Ordner an. Der Name ist der Dateistamm: Buchstaben, Ziffern, Leerzeichen und Bindestriche. Ein Name, der `scripts/` verlässt, wird abgewiesen.

Die Produktregeln für den Bereich, den Rückgängig-Schritt und die drei Beispieldateien stehen in `specs/07-book-scripts.md`.
