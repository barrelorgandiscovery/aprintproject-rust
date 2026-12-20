# Funktionen

Diese Namen sind in jedem Skriptzustand global. Sie sind die einzigen Anwendungsdienste, die ein Skript rufen kann. Einen hinzuzufügen ist eine Änderung an `script.rs`, dann eine Überschrift auf dieser Seite. Ein Dienst, der die offene Sitzung benutzt, ist auch eine Methode an `PipelineHost`. `midi_read` und `midi_write` bleiben in der Pipeline, beim MIDI-Dateiblock.

Argumente sind positional. Ein falscher Typ lässt das Skript scheitern. Das Buch bleibt unverändert, weil ein Skriptfeld das offene Buch nicht bearbeitet und ein Buchskript sein Ergebnis erst anwendet, nachdem `run` zurückkehrt.

## `repository_scales`

```lua
repository_scales()
```

Gibt ein Lua-Array von Skalennamen zurück, Index 1 zuerst. Die Namen sind die Skalen, die der Host benutzt: die Momentaufnahme des Studios, oder der Bestandsordner, der dem eigenständigen Modelleditor übergeben wurde. Eine leere Quelle gibt ein leeres Array zurück, in das `ipairs` nicht eintritt.

## `repository_scale`

```lua
repository_scale(name)
```

`name` ist eine Zeichenkette. Gibt diese [Skala](objects.md) zurück. Der Fehler ist `scale {name} not found`.

## `repository_instruments`

```lua
repository_instruments()
```

Gibt ein Lua-Array von Instrumentennamen zurück, Index 1 zuerst. Ein Bündel, das der Bestand nicht lesen konnte, fehlt.

## `repository_instrument_scale`

```lua
repository_instrument_scale(name)
```

`name` ist eine Zeichenkette. Gibt die [Skala](objects.md) zurück, die an diesem Instrument liegt. Der Fehler ist `instrument {name} not found`.

## `book_read`

```lua
book_read(path)
```

`path` ist eine Zeichenkette. Gibt das [Buch](objects.md) zurück, das aus dieser Datei gelesen wurde. Das ist der Weg, ein Buch zu lesen. Es gibt keine `io`-Bibliothek. Ein Pfad, der sich nicht lesen lässt, oder eine Datei, die kein Buch ist, lässt das Skript mit der Meldung des Lesers scheitern.

## `book_active`

```lua
book_active()
```

Gibt das im Studio offene Buch zurück. Der Fehler ist `no active book`. Der eigenständige Modelleditor hat kein Studiobuch, dieser Aufruf scheitert dort also, außer ein Host hat eines bekommen. Der Wert ist eine Kopie. Spätere Bearbeitungen im Fenster sind in diesem Wert nicht sichtbar.

## `book_holes`

```lua
book_holes(book)
```

`book` ist ein Buchwert. Gibt einen [holes](objects.md)-Wert zurück, der eine Kopie jedes Lochs hält, geordnet nach Spur, dann Beginn, dann id. Der holes-Wert bietet `count()`. Er bietet die einzelnen Löcher nicht. `book:holes()` gibt diese Löcher als Lua-Array zurück.

## `scale_name`

```lua
scale_name(scale)
```

`scale` ist ein Skalenwert. Gibt seinen Namen als Zeichenkette zurück. `scale:name()` ist derselbe Text.

## `hole`

```lua
hole(track, start, length)
```

Erzeugt ein [Loch](objects.md). Alle drei Argumente sind ganze Zahlen.

| Argument | Bedeutung |
|---|---|
| `track` | Spurindex ab 0. Muss in eine vorzeichenlose 16-Bit-Zahl passen. Sonst ist der Fehler `track does not fit`. |
| `start` | Beginn in Mikrosekunden. Darf negativ sein. |
| `length` | Länge in Mikrosekunden. |

Das Loch ist ein neuer Wert. `hole` noch einmal mit anderen Zahlen zu rufen ist der Weg, Beginn oder Länge zu ändern. Es gibt keinen Setter.

## `holes`

```lua
holes({ hole, ... })
```

Das Argument ist ein Lua-Array von Lochwerten, Index 1 zuerst. Gibt einen [holes](objects.md)-Wert zurück, den der Graph an einem Port `holes` tragen kann und den `window_open` annimmt. Benannte Schlüssel werden ignoriert. Ein Element, das kein Loch ist, lässt den Aufruf scheitern.

Ein Ausgangsport vom Typ `holes` nimmt dieses Array auch direkt an, ohne es in `holes` zu wickeln.

## `holes_merge`

```lua
holes_merge(notes)
```

`notes` ist ein holes-Wert oder ein Lua-Array von Löchern. Gibt einen [holes](objects.md)-Wert zurück. Auf jeder Spur werden Löcher, die sich überlappen oder berühren, ein Loch vom frühesten Beginn bis zum spätesten Ende. Andere Spuren bleiben getrennt. Das offene Buch ist unverändert. Ein Buchskript wendet die Liste an, indem es sie als `replace_holes` zurückgibt. Ein Wert, der keine der beiden Formen ist, scheitert mit `returned value is not holes`.

Ein Skriptfeld kann das heute rufen.

## `window_open`

```lua
window_open(value, instrument)
```

Bittet den Host, ein Buch auf `instrument` zu öffnen.

| Argument | Bedeutung |
|---|---|
| `value` | Ein Buch, ein holes-Wert oder ein Lua-Array von Löchern. |
| `instrument` | Der Instrumentenname. Ein leerer Name scheitert mit `no instrument selected`. Ein unbekannter Name scheitert mit `instrument {name} not found`. |

Der Host baut ein neues Buch auf der Skala dieses Instruments und kopiert die Löcher, deren Spur auf der Skala existiert. Eine Spur außerhalb der Skala wird übersprungen. Der Titel ist leer. Ereignisse werden nicht kopiert.

Ein leerer holes-Wert öffnet kein Fenster. Ein Buch ist nicht leer, nur weil es keine Löcher hat. Der Host bittet trotzdem, dieses Buch zu öffnen.

Das Skript wählt das Fenster nicht. Im Studio zeigt der Host eines. Im eigenständigen Editor speichert der Host das Buch, und die Konsole meldet, dass kein Fenster hängt.

## `midi_read`

```lua
midi_read(path)
```

`path` ist eine Zeichenkette. Gibt die [midi](objects.md)-Datei an diesem Pfad zurück. `.mid`, `.midi` und `.kar` sind derselbe Behälter. Die Endung wird nicht geprüft. Das ist der Weg, eine MIDI- oder KAR-Datei zu lesen. Es gibt keine `io`-Bibliothek.

Ein Pfad, der sich nicht öffnen lässt, scheitert mit `Could not read {path}: …`. Eine Datei, die kein MIDI ist, scheitert mit der Meldung des Lesers. `SMPTE MIDI timing is not supported`, `midi pulses per quarter is 0` und `midi tempo is 0` sind drei dieser Meldungen.

Ein Skriptfeld kann das heute rufen.

## `midi_holes`

```lua
local punched, missed = midi_holes(song, scale, semitones)
```

Legt die Noten der Datei auf `scale` und gibt zwei Werte zurück. In einer Liste, die einen Wert behält, etwa einem Tabellenfeld, bleibt nur `punched`.

| Argument | Bedeutung |
|---|---|
| `song` | Ein midi-Wert. |
| `scale` | Ein Skalenwert. |
| `semitones` | Eine ganze Zahl, die vor der Spurwahl zu jeder Taste addiert wird. `0` lässt die Taste, wie sie ist. Eine Zahl außerhalb von 32 Bit scheitert mit `semitones do not fit`. |

`punched` ist ein [holes](objects.md)-Wert. Die Zeiten sind die Notenzeiten in Mikrosekunden. Die Tempokarte der Datei ist schon angewendet. Eine Datei ohne Tempoereignis benutzt 500000 Mikrosekunden je Viertel, das sind 120 Viertel je Minute. Kanal 9 trifft eine Schlagzeugspur. Jeder andere Kanal trifft eine Notenspur. Die erste passende Spur gewinnt.

`missed` ist ein Lua-Array der Noten, die keine Spur getroffen haben. Es darf leer sein. Jeder Eintrag hat `key`, `start` und `length`. `key` ist die Zahl nach der Verschiebung, wenn diese Zahl noch 0 bis 127 ist. Verlässt die Verschiebung diesen Bereich, ist `key` die ursprüngliche Zahl.

`window_open` nimmt `punched` an. Die Lochzeiten sind die Aufführung. Tempo- und Taktartenereignisse werden nicht auf das Buch kopiert.

Ein Skriptfeld kann das heute rufen.

## `midi_lyrics`

```lua
midi_lyrics(song, texts)
```

Gibt einen neuen [midi](objects.md)-Wert zurück. `texts` ist ein Lua-Array von Zeichenketten, Index 1 zuerst, eine Zeichenkette je Text in `song:lyrics()`. Eine andere Länge scheitert mit `lyric list has {n} lines and the file has {m}`. Ein Element, das keine Zeichenkette ist, lässt den Aufruf scheitern.

Eine Zeichenkette gleich dem aktuellen Text lässt die ursprünglichen Bytes dieses Ereignisses, auch Bytes, die kein UTF-8 sind. Eine andere Zeichenkette ersetzt dieses Ereignis und wird als UTF-8 geschrieben. Noten, Tempo und jedes andere Ereignis bleiben. `title()` folgt der ersten `@T`-Zeile, wenn eine bleibt.

Ein Skriptfeld kann das heute rufen.

## `midi_write`

```lua
midi_write(song, path)
```

Schreibt `song` nach `path`. Eine Datei, deren Texte nicht geändert wurden, sind dieselben Bytes, die gelesen wurden. Ein geänderter Text wird mit dem Rest der Datei darum herum geschrieben. Eine vorhandene Datei an `path` wird ersetzt. Ein Pfad, der sich nicht schreiben lässt, scheitert mit `Could not write {path}: …`.

Ein Skriptfeld kann das heute rufen.

## `print`

```lua
print(...)
```

Während `run` wird jeder Aufruf eine Konsolenzeile. Argumente werden zu Text und mit einem Tabulator verbunden. `nil` ist der Text `nil`. Ein Loch oder ein Buch ist Luas Standardtext für dieses Userdata, kein Auszug seiner Felder. Drucken Sie die Methoden, die Sie brauchen: `note:start()`, `book:title()`.

Während `label` und `ports` wird `print` verworfen. Ein Buchskript folgt derselben Teilung: `print` während `title` und `parameters` wird verworfen, und `print` während `run` bleibt.
