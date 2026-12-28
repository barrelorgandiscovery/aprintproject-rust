# Objekte

Ein Skript erhält nie die Kerneltypen. Jeder Wert unten ist eine Hülle. Die Methoden sind die ganze Fläche. Keine schreibt. Rufen Sie sie mit einem Doppelpunkt: `note:start()`.

Spurnummern an einem Loch sind der Kernel-Index. Spur 0 ist die erste Spur. Das Buchfenster beschriftet diese Spur als 1.

Zeiten sind ganze Zahlen von Mikrosekunden.

## hole

Erzeugt von [`hole`](functions.md). Drei Methoden.

### `track`

```lua
note:track()
```

Gibt den Spurindex als ganze Zahl zurück.

### `start`

```lua
note:start()
```

Gibt den Beginn in Mikrosekunden zurück.

### `length`

```lua
note:length()
```

Gibt die Länge in Mikrosekunden zurück.

Zum Verschieben oder Ändern der Größe bauen Sie ein anderes Loch:

```lua
hole(note:track(), note:start() + 1000000, note:length())
```

Eine Löcherliste aus [`book_holes`](functions.md) gibt diese Objekte nicht zurück. `book:holes()` am Buch unten tut es: es ist ein Lua-Array von Lochwerten.

## holes

Erzeugt von [`holes`](functions.md) oder von [`book_holes`](functions.md). Eine Methode.

### `count`

```lua
notes:count()
```

Gibt die Zahl der Löcher als ganze Zahl zurück. Es gibt kein `notes[i]` und keinen Iterator an diesem Wert.

## book

Erzeugt von [`book_read`](functions.md) oder [`book_active`](functions.md), oder an einem Eingang `book` empfangen. Sechs Methoden.

### `title`

```lua
book:title()
```

Gibt den Buchtitel als Zeichenkette zurück. Ein Buch ohne Titel gibt eine leere Zeichenkette zurück.

### `hole_count`

```lua
book:hole_count()
```

Gibt die Zahl der Löcher als ganze Zahl zurück. Ereignisse sind nicht enthalten.

### `holes`

```lua
book:holes()
```

Gibt ein Lua-Array von Lochwerten zurück, Index 1 zuerst, geordnet nach Spur, dann Beginn, dann id. `ipairs` geht es ab. Das ist nicht der holes-Wert von [`book_holes`](functions.md), der nur `count()` hat.

Ein Skriptfeld kann das heute rufen.

### `tempos`

```lua
book:tempos()
```

Gibt ein Lua-Array von Tabellen in zeitlicher Reihenfolge zurück. `start` sind Mikrosekunden. `crotchet` sind Mikrosekunden je Viertel. Ein Buch ohne Tempoereignis gibt ein leeres Array zurück: Geben Sie dem Skript für diesen Fall einen Tempoparameter.

### `signatures`

```lua
book:signatures()
```

Gibt ein Lua-Array von Tabellen in zeitlicher Reihenfolge zurück. `start` sind Mikrosekunden. `numerator` und `denominator` sind die Taktart, 6 und 8 sind also 6/8. Ein Buch ohne Taktart gibt ein leeres Array zurück.

### `scale`

```lua
book:scale()
```

Gibt die Skala des Buches zurück. Die Skalenmethoden folgen.

## scale

Erzeugt von [`repository_scale`](functions.md), [`repository_instrument_scale`](functions.md) oder `book:scale()`. Fünf Methoden.

### `name`

```lua
scale:name()
```

Gibt den Skalennamen zurück. [`scale_name`](functions.md) gibt dieselbe Zeichenkette zurück.

### `track_count`

```lua
scale:track_count()
```

Gibt die Zahl der Spuren als ganze Zahl zurück. Spurindizes, die es gibt, sind `0` bis `track_count() - 1`.

### `track`

```lua
scale:track(index)
```

`index` beginnt bei 0. Gibt eine Tabelle zurück. `kind` ist `silent`, `note`, `percussion`, `register_start` oder `register_reset`. `midi` ist die MIDI-Nummer oder fehlt, wenn die Spur keine hat. `group` ist die Registergruppe oder fehlt. `stop` ist das Register oder fehlt. Ein Index außerhalb der Skala scheitert mit `track {index} is outside the scale`. Ein negativer Index scheitert mit `track does not fit`.

Dieses `track` ist die Skalenmethode. [`note:track()`](#track) ist die Lochmethode und gibt eine ganze Zahl zurück.

### `mm_to_time`

```lua
scale:mm_to_time(mm)
```

`mm` ist eine Zahl von Millimetern. Gibt Mikrosekunden als ganze Zahl zurück. Die Umrechnung schneidet gegen null ab. Alles, was keine Zahl ist, scheitert mit `expected a number`.

### `time_to_mm`

```lua
scale:time_to_mm(us)
```

`us` ist eine ganze Zahl von Mikrosekunden. Gibt Millimeter zurück. Ein Wert, der keine ganze Zahl ist, scheitert mit `expected an integer`.

## midi

Erzeugt von [`midi_read`](functions.md) oder [`midi_lyrics`](functions.md), oder an einem Eingang `midi` empfangen. Derselbe Wert kommt vom Block Midi-Datei lesen. Zehn Methoden. Keine schreibt. Ein Skriptfeld kann sie heute rufen.

`.mid`, `.midi` und `.kar` sind ein Behälter. KAR speichert die Wörter als Text- und Lyric-Ereignisse. Eine Zeile Wörter kann mehrere Ereignisse sein. Kopfzeilen in einer Soft-Karaoke-Datei sind Textereignisse, deren Text mit `@` beginnt.

### `title`

```lua
song:title()
```

Gibt die erste `@T`-Zeile zurück, `@T` entfernt und dann beschnitten. `@THello` ist `Hello`. Wenn keine `@T`-Zeile Text hat, ist das Ergebnis der Name der ersten Spur. Wenn die Datei keines von beiden hat, ist das Ergebnis eine leere Zeichenkette.

### `note_count`

```lua
song:note_count()
```

Gibt die Zahl der Noten als ganze Zahl zurück. Ein Note-On mit Anschlagstärke 0 ist ein Note-Off und wird nicht gezählt. Ein Note-Off ohne Note-On wird ignoriert.

### `lyric_count`

```lua
song:lyric_count()
```

Gibt die Zahl der Text- und Lyric-Ereignisse als ganze Zahl zurück. Karaoke-Kopfzeilen sind enthalten.

### `karaoke`

```lua
song:karaoke()
```

Gibt `true` zurück, wenn die Datei ein Lyric-Ereignis hat oder ein Textereignis, dessen Text mit `@K` beginnt. `@KMIDI KARAOKE FILE` ist diese Kopfzeile. Sonst `false`.

### `format`

```lua
song:format()
```

Gibt das SMF-Format als ganze Zahl zurück: `0` eine Spur, `1` parallele Spuren, `2` aufeinanderfolgende Spuren.

### `track_count`

```lua
song:track_count()
```

Gibt die Zahl der SMF-Spuren als ganze Zahl zurück. Spur 0 ist die erste Spur. Das ist nicht die Spurzahl einer Skala. [`scale:track_count()`](#track_count) ist diese Zahl.

### `notes`

```lua
song:notes()
```

Gibt ein Lua-Array von Tabellen zurück, Index 1 zuerst, in der Reihenfolge, in der die Noten schließen. Jede Tabelle hat:

| Feld | Bedeutung |
|---|---|
| `channel` | 0 bis 15. Kanal 9 ist Schlagzeug, wenn [`midi_holes`](functions.md) die Note legt. |
| `key` | MIDI-Nummer, 0 bis 127. |
| `name` | Der Notenname des Studios. Taste 60 ist `C5`. |
| `start` | Beginn in Mikrosekunden. |
| `length` | Länge in Mikrosekunden. |
| `velocity` | Die Anschlagstärke des Note-On, 1 bis 127. |
| `track` | SMF-Spurindex, ab 0. Das ist die Spur des Note-On. |

### `lyrics`

```lua
song:lyrics()
```

Gibt ein Lua-Array von Tabellen zurück, Index 1 zuerst. Die Reihenfolge ist die der Datei: Spur 0 ab dem Anfang dieser Spur, dann Spur 1. [`midi_lyrics`](functions.md) ersetzt Index 1 durch die erste Zeichenkette, dann die nächste.

| Feld | Bedeutung |
|---|---|
| `start` | Zeit in Mikrosekunden. |
| `text` | Der Ereignistext. Bytes, die kein UTF-8 sind, werden in dieser Zeichenkette `U+FFFD`. Die Datei behält diese Bytes, bis die Zeichenkette geändert wird. |
| `kind` | `text` oder `lyric`. |
| `track` | SMF-Spurindex, ab 0. |

### `tempos`

```lua
song:tempos()
```

Gibt ein Lua-Array von Tabellen zurück. `start` sind Mikrosekunden. `crotchet` sind Mikrosekunden je Viertel. Zwei Tempoereignisse auf demselben Tick werden eines, und das spätere Ereignis in der Datei gewinnt. Eine Datei ohne Tempoereignis gibt ein leeres Array zurück. Notenzeiten benutzen weiter 500000 Mikrosekunden je Viertel bis zum ersten Tempo.

### `signatures`

```lua
song:signatures()
```

Gibt ein Lua-Array von Tabellen zurück. `start` sind Mikrosekunden. `numerator` und `denominator` sind die Taktart, 4 und 4 sind also 4/4. Ein Nenner, den der Leser nicht speichern kann, wird ausgelassen.
