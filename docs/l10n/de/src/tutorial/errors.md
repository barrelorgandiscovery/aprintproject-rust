# Fehler

Ein Aufruf, der seine Arbeit nicht tun kann, löst aus. Er gibt nicht `nil` plus eine Meldung zurück. `error("...")` löst auf dieselbe Weise aus. Konsole und Dialog zeigen eine Zeichenkette. Was diese Zeichenkette mit Buch, Graph und `print` macht, hängt davon ab, ob Sie sie fangen, und welche Funktion lief.

## Die Form der Meldung

Drei Formen kommen vor.

Ein Satz der Engine, ohne Stapel. `ports()`, `parameters()` und die Prüfung eines Rückgabewerts benutzen diese Form. `output count was not returned` ist eine.

`runtime error:` gefolgt vom Satz, dann `stack traceback:`. Eine Ablehnung des Hosts ist der Satz allein:

```text
runtime error: no active book
stack traceback:
	[C]: in function 'book_active'
	[string "script"]:1: in function 'run'
```

`error("nope")` und ein Lua-Fehler fügen Chunk und Zeile an: `runtime error: [string "script"]:1: nope`. Der Chunk-Name ist für jedes Skript `script`.

Ein Umwandlungsfehler, mit Stapel und ohne das Präfix `runtime error:`. `bad argument #1: error converting Lua string to i64 (expected number or string coercible to number)`. Ein Wert der falschen Art nennt die Hülle: `LuaHole` ist ein Loch, `LuaBook` ist ein Buch, `LuaScale` ist eine Skala. `error converting Lua string to userdata (expected userdata of type 'LuaHole')` heißt, `holes` hat eine Zeichenkette bekommen.

`pcall` fängt alle drei. Das erste Ergebnis ist `false`. Das zweite ist die ganze Zeichenkette, Stapel eingeschlossen. Suchen Sie darin den Satz. Der Text ist länger als `no active book` allein.

## Einen fangen

Fangen Sie einen Fehlschlag, über den Sie hinwegkommen: eine fehlende Datei, ein Studio ohne offenes Buch, ein Skalenname, der nicht im Bestand ist. Lassen Sie einen Fehlschlag ungefangen, wenn der Kasten stehen bleiben soll. Die Konsole zeigt dann die ursprüngliche Meldung, an der Zeile, die ausgelöst hat.

```lua
function ports()
    return {
        { name = "file", direction = "in", type = "file", optional = true },
        { name = "count", direction = "out", type = "integer", optional = true },
    }
end

function run(inputs)
    if inputs.file == nil or inputs.file == "" then
        print("no file")
        return {}
    end
    local ok, book = pcall(book_read, inputs.file)
    if not ok then
        print(book)
        return {}
    end
    return { count = book:hole_count() }
end
```

`count` ist optional, also ist `{}` eine gültige Rückgabe. Ein nötiger Ausgang, den Sie weglassen, lässt den Kasten weiter scheitern, mit `output count was not returned`, nachdem Sie das Lesen gefangen haben. Fangen hält dieses `run` am Leben. Die Ports bleiben in Kraft.

Ein fehlender Eingang ist `nil`, bis Sie ihn benutzen. `book:title()` auf `nil` ist `attempt to index a nil value`. Prüfen Sie `nil` vor dem Aufruf, wie in [Ein Skriptfeld](script-box.md).

Methoden nehmen einen Doppelpunkt. `book.hole_count()` scheitert mit `bad argument self to LuaBook.hole_count`, weil das Buch nicht als `self` übergeben wurde.

`window_open` bittet den Host, wenn der Aufruf zurückkehrt. Ein späterer Fehler, gefangen oder nicht, nimmt diese Bitte nicht zurück.

`error("count must be at least 1")` stoppt den Lauf mit Ihrem Satz. `error` auf einer Zeichenkette zu rufen, die Sie schon mit `pcall` gefangen haben, wickelt sie ein zweites Mal, die Konsole zeigt also Ihre neue Zeile und darunter den ursprünglichen Text.

`string`, `pcall` und `error` stehen im [Sandkasten](../reference/sandbox.md). Eine fehlende Datei ist die Meldung von `book_read`.

## Ein Skriptfeld

| Funktion | Wann sie auslöst |
|---|---|
| `label()` | Der Titel wird „Skriptfeld“. Der Kasten kann weiter laufen. |
| Der Chunk oder `ports()` | Übernehmen behält die Quelle und zeigt diese Meldung. Abspielen startet den Graphen nicht. Die Konsole sagt `Step {title} is not configured`. Der Satz aus `ports()` bleibt am Dialog. |
| `run()` | Die Ausführungskonsole zeigt die Meldung, und der Graph stoppt. Spätere Kästen laufen nicht. Kästen, die schon fertig sind, bleiben fertig, auch ein Fenster, das sie geöffnet haben. Dieser Kasten erzeugt keine Ausgänge. `print`-Zeilen dieses Aufrufs fallen weg. Das Studiobuch bleibt, wie es war: ein Skriptfeld bearbeitet es nicht. |

Stopp im Modelleditor wird zwischen den Kästen geprüft. Ein `run`, das begonnen hat, läuft, bis es zurückkehrt oder auslöst. Ein Skriptfeld hat keine Zeitgrenze. Ein Kasten, zu dem nichts führt, wird übersprungen, und dieses Überspringen ist kein Fehler. Beides steht in [Ports und Lauf](../reference/ports.md) und [Sandkasten](../reference/sandbox.md).

Ein Kasten ohne Ausgänge darf nichts zurückgeben. Ein Kasten mit Ausgängen muss eine Tabelle zurückgeben. Diese Prüfungen laufen, nachdem `run` zurückkehrt, und sie stoppen den Graphen wie ein Lua-Fehler.

## Ein Buchskript

Die Sitzung schreibt Löcher nur, wenn `run` ein Ergebnis zurückgibt, das sie annimmt. Ein Fehler, ein abgewiesenes Ergebnis oder ein fehlendes `run` lässt das Buch, wie es war. Jedes zurückgegebene Loch wird geprüft, bevor irgendein Loch geschrieben wird, eine falsche Spur oder eine kurze Länge weist also die ganze Liste ab. `print` eines gescheiterten Aufrufs fällt mit dem Fehler weg. `print` eines Aufrufs, der zurückkehrt, bleibt, auch wenn die Rückgabe nichts ändert.

Nichts zurückzugeben, oder `{}`, ist Erfolg und ändert nichts. Eine Zahl oder eine Zeichenkette zurückzugeben ist `run must return a table`.

Ein `title()`, das auslöst, wird ein leerer Titel. Die Prüfung gelingt trotzdem, und ein leerer Titel benutzt den Dateinamen. Ein `parameters()`, das auslöst, lässt die Prüfung scheitern, das Skript läuft also nicht.

Die [Buchkonsole](../reference/book-console.md) verwirft `window_open`-Bitten aus einem gescheiterten Lauf. Ein Skriptfeld behält eine Bitte, die schon zurückgekehrt ist. Die Grenze von fünf Sekunden und Stopp innerhalb eines Buchskripts sind festgelegt und in der Engine heute nicht aktiv.

`replace_selection` zurückzugeben, wenn nichts ausgewählt war, gelingt in der Engine heute. Der Vertrag der Buchkonsole behandelt diesen Fall als Fehler und lässt das Buch unverändert.

## Meldungen

Der Satz in der Mitte der Zeichenkette ist der Teil, den es zu erkennen gilt. Hülle und Stapel ändern sich mit der Form oben.

### Ein Skriptfeld laden

| Meldung | Ursache |
|---|---|
| `the script is empty` | Die Quelle ist leer. |
| `syntax error: [string "script"]:…` | Der Chunk wurde nicht übersetzt. Die Zeilennummer steht in der Meldung. |
| `the script does not define ports()` | Kein `ports`. |
| `port is missing name` | Dieselbe Form für `direction` und `type`. |
| `unknown port direction …` | Die Richtung ist weder `in` noch `out`. |
| `unknown port type on {name}` | Der Typ ist kein [Porttyp](../reference/types.md). |

### Ein Buchskript laden

| Meldung | Ursache |
|---|---|
| `the script is empty` | Die Quelle ist leer. |
| `syntax error: [string "script"]:…` | Der Chunk wurde nicht übersetzt. |
| `the script does not define run()` | Kein `run`. |
| `a parameter is missing name` | Eine Parametertabelle hat kein `name`. |
| `unknown parameter type …` | Der Typ ist nicht `integer`, `decimal`, `text`, `bool` oder `instrument`. |
| `a bool parameter default must be true or false` | Der Standard ist ein anderer Wert. |
| `a text parameter default must be a string` | Ein Standard `text` oder `instrument` ist keine Zeichenkette. Eine Zahl wird angenommen und als Text gespeichert. |
| `runtime error: expected an integer` | Ein Standard `integer` ist keine ganze Zahl. Kein Stapel: der Standard wird geprüft, nachdem `parameters()` zurückkehrt. |
| `runtime error: expected a number` | Ein Standard `decimal` ist keine Zahl. Derselbe Zeitpunkt. |

### Aufrufe

Diese werden innerhalb des Aufrufs ausgelöst, die Zeichenkette hat also einen Stapel.

| Satz | Aufruf |
|---|---|
| `no active book` | `book_active()` ohne Studiobuch. Das ist der übliche Fall im eigenständigen Modelleditor. |
| `scale {name} not found` | `repository_scale`. |
| `instrument {name} not found` | `repository_instrument_scale`, und `window_open` mit einem Namen, den der Bestand nicht hat. |
| `no instrument selected` | `window_open` mit einem leeren Instrumentennamen. |
| `Could not read {path}: …` | `book_read` oder `midi_read` konnte den Pfad nicht öffnen. Der Systemtext folgt dem Doppelpunkt. |
| `Could not write {path}: …` | `midi_write` konnte den Pfad nicht schreiben. |
| `SMPTE MIDI timing is not supported` | `midi_read`. Die Datei benutzt SMPTE-Zeit. |
| `midi pulses per quarter is 0` | `midi_read`. |
| `midi tempo is 0` | `midi_read`. |
| `semitones do not fit` | `midi_holes`. Die Verschiebung passt nicht in eine 32-Bit-Ganzzahl. |
| `lyric list has {n} lines and the file has {m}` | `midi_lyrics`. Die Arraylänge ist nicht `lyric_count()`. |
| `track does not fit` | `hole`: die Spur ist negativ oder passt nicht in eine vorzeichenlose 16-Bit-Zahl. |
| `window_open expects a book or holes` | Das erste Argument ist keines von beiden. |
| `track {index} is outside the scale` | `scale:track`. Der Index beginnt bei 0. |
| `expected a number` | `scale:mm_to_time`. |
| `expected an integer` | `scale:time_to_mm`. Eine ganze Zahl, als Gleitkommazahl geschrieben, wird angenommen. `1.5` nicht. |

Eine Datei, die sich öffnet und kein Buch ist, scheitert mit dem Satz des Lesers, weiter unter `runtime error:`. Zwei davon sind `root element is not virtualBook` und `book is missing scale`.

`repository_scales()` und `repository_instruments()` geben ein leeres Array zurück, wenn der Host nichts hat. Das ist kein Fehler.

`window_open` überspringt ein Loch, dessen Spur außerhalb der Skala des Instruments liegt. Ein leerer holes-Wert öffnet kein Fenster. Keiner der beiden Fälle löst aus.

`book:holes()`, `book:scale()`, `scale:track`, `scale:mm_to_time` und `scale:time_to_mm` sitzen an Werten, die ein Skriptfeld schon hält, diese Spur- und Zahlenfehler können also in einem Skriptfeld wie in einem Buchskript vorkommen.

Ein falscher Argumenttyp ist ein Umwandlungsfehler. `hole` will drei Zahlen. `holes` will ein Lua-Array von Lochwerten. `book_holes` will ein Buch. `scale_name` will eine Skala. `midi_holes` will einen midi-Wert, eine Skala und eine ganze Zahl. Der Userdata-Name in der Meldung ist `LuaHole`, `LuaBook`, `LuaScale` oder `LuaMidi`.

### Was ein Skriptfeld zurückgibt

Geprüft, nachdem `run` zurückkehrt. Kein Stapel. Der Graph stoppt wie bei einem Lua-Fehler.

| Meldung | Ursache |
|---|---|
| `run must return a table of output names` | Der Kasten hat Ausgänge, und `run` hat etwas anderes als eine Tabelle zurückgegeben, auch nichts. |
| `output {name} was not returned` | Ein nötiger Ausgang fehlt oder ist `nil`. Ein optionaler Ausgang darf fehlen. |
| `returned value is not {type}` | Der Wert passt nicht zum Port. `{type}` ist `text`, `integer`, `decimal`, `bool`, `file`, `scale`, `book`, `holes`, `midi` oder `book_or_holes`. Eine Gleitkommazahl ist keine Ganzzahl. Eine Ganzzahl ist eine gültige Dezimalzahl. `1` und `0` sind keine Wahrheitswerte. Ein Ausgang `midi` will den Wert von `midi_read`, `midi_lyrics` oder einem Eingang `midi`. |

Ein Kasten ohne Ausgänge ignoriert, was `run` zurückgibt. Ein `run`, das auslöst, scheitert trotzdem.

### Was ein Buchskript zurückgibt

Geprüft, nachdem `run` zurückkehrt. Kein Stapel. Das Buch bleibt unverändert.

| Meldung | Ursache |
|---|---|
| `run must return a table` | Die Rückgabe ist weder eine Tabelle noch `nil`. |
| `run returned both replace_holes and replace_selection` | Die Tabelle hat beide Schlüssel. Ein Schlüssel ist die Bearbeitung. |
| `returned value is not holes` | Der Wert ist weder ein holes-Wert noch ein Array von Löchern. |
| `track {n} is outside the scale` | Die Spur eines Lochs liegt nicht auf diesem Buch. Die ganze Liste wird abgewiesen. |
| `a hole length must be at least 1 microsecond` | Eine Länge ist 0 oder negativ. Der Beginn darf negativ sein. `hole` selbst nimmt eine kurze Länge an; diese Prüfung weist sie ab. |

`hole` mit einer Spur von `70000` oder `-1` erreicht diese Tabelle nie. Es löst zuerst `track does not fit` aus.
