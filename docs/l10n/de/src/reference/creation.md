# Werte erzeugen

Jedes Objekt hat einen Weg hinein. Ein Skript kann ein Buch oder eine Skala nicht aus Feldern bauen. Es kann einen Wert, den es hält, nicht ändern. Es erzeugt einen neuen und gibt ihn weiter.

| Sie brauchen | Aufruf | Sie erhalten |
|---|---|---|
| Ein Loch | `hole(track, start, length)` | Loch |
| Eine Liste, die der Graph tragen kann | `holes({ hole(...), ... })` | Löcher |
| Die Löcher eines Buches, als Anzahl | `book_holes(book)` | Löcher |
| Ein Buch aus einer Datei | `book_read(path)` | Buch |
| Das offene Buch des Studios | `book_active()` | Buch |
| Eine Skala nach Namen | `repository_scale(name)` | Skala |
| Die Skala eines Instruments | `repository_instrument_scale(name)` | Skala |
| Die Liste dieser Namen | `repository_scales()`, `repository_instruments()` | Array von Zeichenketten |
| Eine MIDI- oder KAR-Datei | `midi_read(path)` | midi |
| Dieselbe Datei mit neuen Wörtern | `midi_lyrics(song, texts)` | midi |

Ein Grapheingang ist die andere Quelle. Der Porttyp entscheidet den Lua-Wert. Siehe [Porttypen](types.md). Ein Eingang, an dem nichts liegt, wird ausgelassen, der Schlüssel ist also `nil`.

## Loch

```lua
hole(0, 0, 1000000)          -- track 0, from the start, one second
hole(2, -500000, 250000)     -- may start before the origin
```

Spur, Beginn und Länge sind ganze Zahlen. Die Spur muss in 16 Bit passen.

## Löcher

```lua
local notes = holes({
    hole(0, 0, 400000),
    hole(0, 500000, 400000),
})
```

Die Tabelle ist ein Array. Index 1 ist das erste Loch. `notes:count()` ist `2`.

Ein Ausgang `holes` darf dieses Array ohne den Aufruf `holes()` zurückgeben. `window_open` nimmt das Array, den holes-Wert oder ein Buch.

## Buch

`book_read` und `book_active` sind die Konstruktoren. `window_open` gibt das Buch nicht zurück, das es den Host zu zeigen gebeten hat. Das Skript läuft mit den Werten weiter, die es schon hat.

Ein Bucheingang an einem Skriptfeld ist dieselbe Hülle wie `book_read`. `book:title()`, `book:hole_count()`, `book:holes()` und `book:scale()` gelten für beide.

## Skala

`repository_scale` und `repository_instrument_scale` sind die Konstruktoren. `book:scale()` gibt dieselbe Hülle zurück. Ein Eingang `scale` ist diese Hülle auch. `scale:name()`, `scale:track_count()`, `scale:track`, `scale:mm_to_time` und `scale:time_to_mm` gelten für alle.

Die Namen kommen aus den Arrays:

```lua
local names = repository_scales()
local scale = repository_scale(names[1])
```

`names[1]` ist `nil`, wenn das Array leer ist. Rufen Sie `repository_scale` nur, wenn der Name eine Zeichenkette ist.

## MIDI und KAR

```lua
local song = midi_read(inputs.file)
local punched, missed = midi_holes(song, scale, 0)
```

`midi_read` und `midi_lyrics` sind die Konstruktoren. Ein Eingang `midi` ist derselbe Wert, einschließlich des Ausgangs Ereignisse von Midi-Datei lesen. `midi_holes` gibt Löcher zurück, keinen midi-Wert. `midi_write` schreibt einen Pfad und gibt nichts zurück.

`midi_holes` legt die Datei auf die Skala. Geben Sie diese Löcher mit dem Instrumentennamen an `window_open`, und der Host öffnet ein Buch. Die Schritte stehen in [Eine MIDI- oder KAR-Datei lesen](../tutorial/read-a-midi.md).

Die Wörter sind `song:lyrics()`. Ändern Sie sie, indem Sie `midi_lyrics` ein neues Array geben. Der Aufruf gibt eine neue Datei zurück. Die Datei, die Sie schon halten, ist unverändert.

## Was Sie nicht erzeugen können

| Fehlender Aufruf | Stattdessen |
|---|---|
| Ein Buch aus Titel und Löcherliste | `window_open` auf den Löchern, mit einem Instrumentennamen |
| Eine Skala aus einer Spurzahl | `repository_scale` oder `repository_instrument_scale` |
| Ein geändertes Loch | `hole(note:track(), new_start, new_length)` |
| Ein Loch, aus `book_holes` zurückgelesen | `book:holes()`, ein Lua-Array, oder bauen Sie die Löcher selbst |
| Eine MIDI-Datei aus Löchern | `midi_read`, dann `midi_holes`, um diese Datei auf eine Skala zu legen |
