# Eine MIDI- oder KAR-Datei lesen

`.mid`, `.midi` und `.kar` sind eine Art Datei. Eine KAR-Datei ist eine MIDI-Datei, deren Wörter Textereignisse sind, auf die Noten getaktet. `midi_read` gibt einen [midi](../reference/objects.md)-Wert zurück. Der Sandkasten hat keine `io`-Bibliothek.

Ein Skript macht aus dieser Datei ein Buch in drei Aufrufen. `midi_read` öffnet die Datei. `midi_holes` legt jede Note auf eine Spur der Skala eines Instruments und gibt Löcher zurück. `window_open` bittet den Host, aus diesen Löchern ein Buch zu öffnen. Ein Skriptfeld kann alle drei heute rufen.

## Die Datei lesen

Ein Dateiport kommt als Pfadzeichenkette an. `midi_read` öffnet diesen Pfad. Die Erweiterung wird nicht geprüft.

```lua
local song = midi_read(inputs.file)
```

`song:title()` ist die erste `@T`-Zeile, `@T` entfernt und dann beschnitten. Wenn keine `@T`-Zeile Text hat, ist das Ergebnis der Name der ersten Spur. Wenn die Datei keines von beiden hat, ist das Ergebnis eine leere Zeichenkette. `song:note_count()` ist die Zahl der Noten. `song:notes()` ist diese Liste, Index 1 zuerst, in der Reihenfolge, in der die Noten schließen. Jeder Eintrag hat `channel`, `key`, `name`, `start`, `length`, `velocity` und `track`. Taste 60 hat den Namen `C5`. `channel` ist 0 bis 15. `track` ist hier die SMF-Spur des Note-On, ab 0. Eine Skalenspur ist eine andere Zahl, die `midi_holes` danach wählt.

`start` und `length` sind Mikrosekunden. Die Tempokarte der Datei ist schon angewendet. Eine Datei ohne Tempoereignis nutzt 500000 Mikrosekunden je Viertel, also 120 Viertel je Minute. `song:tempos()` und `song:signatures()` sind diese Ereignisse. Ein Note-On mit Velocity 0 ist ein Note-Off und wird nicht gezählt. Ein Note-Off ohne Note-On wird ignoriert.

Ein Pfad, der sich nicht öffnet, scheitert mit `Could not read {path}: …`. Eine Datei, die kein MIDI ist, scheitert mit der Meldung des Lesers. `SMPTE MIDI timing is not supported`, `midi pulses per quarter is 0` und `midi tempo is 0` sind drei dieser Meldungen.

Derselbe midi-Wert kommt an einem Eingang `midi` an. Der Ausgang Ereignisse von Midi-Datei lesen ist dieser Wert, Wörter eingeschlossen. Wenn dieser Port verbunden ist, nehmen Sie den Eingang anstelle von `midi_read`.

## Die Noten auf eine Skala legen

Ein Loch ist eine Spur, ein Anfang und eine Länge. Die Spur ist ein Index auf der Skala des Instruments. `repository_instrument_scale` lädt diese Skala über den Namen des Instruments. Die Namen sind `repository_instruments()`. `midi_holes` wählt für jede Note eine Spur.

```lua
local scale = repository_instrument_scale(inputs.instrument)
local punched, missed = midi_holes(song, scale, 0)
```

Das dritte Argument ist eine ganze Zahl, die vor der Spurwahl zu jeder Taste addiert wird. `0` lässt die Taste, wie sie ist. `2` legt jede Note zwei Halbtöne höher. Eine Zahl außerhalb des 32-Bit-Bereichs scheitert mit `semitones do not fit`.

Kanal 9 trifft eine Schlagzeugspur, deren MIDI-Nummer die verschobene Taste ist. Jeder andere Kanal trifft eine Notenspur mit dieser MIDI-Nummer. Die erste passende Spur gewinnt. Registerspuren und stumme Spuren bleiben leer.

`punched` ist ein [holes](../reference/objects.md)-Wert. `punched:count()` ist, wie viele Noten eine Spur gefunden haben. Die Lochzeiten sind die Notenzeiten. `missed` ist ein Lua-Array der Noten, die keine Spur getroffen haben. Es kann leer sein. Jeder Eintrag hat `key`, `start` und `length`. `key` ist die Zahl nach der Verschiebung, wenn diese Zahl noch 0 bis 127 ist. Wenn die Verschiebung diesen Bereich verlässt, ist `key` die ursprüngliche Zahl.

Behalten Sie beide Rückgabewerte. Ein Tabellenfeld behält nur `punched`. Ein unbekannter Instrumentenname scheitert mit `instrument {name} not found`.

## Das Buch öffnen

`window_open` bittet den Host, ein Buch auf diesem Instrument zu öffnen, und kopiert die Löcher. Dieses Feld ist die ganze Umwandlung. `file` ist der MIDI- oder KAR-Pfad. `instrument` ist der Instrumentenname.

```lua
function label()
    return "Import MIDI"
end

function ports()
    return {
        { name = "file", direction = "in", type = "file", optional = false },
        { name = "instrument", direction = "in", type = "text", optional = false },
    }
end

function run(inputs)
    local song = midi_read(inputs.file)
    local scale = repository_instrument_scale(inputs.instrument)
    local punched, missed = midi_holes(song, scale, 0)
    print(song:title(), punched:count(), #missed)
    window_open(punched, inputs.instrument)
    return {}
end
```

Der Host baut ein neues Buch auf der Skala des Instruments. Eine Spur außerhalb dieser Skala wird übersprungen. Der Titel ist leer. Tempoereignisse, Taktartenereignisse und Wörter bleiben auf dem midi-Wert. Die Lochzeiten enthalten das Tempo schon, also sind die Dauern im Buch die Aufführung. Ein leerer holes-Wert öffnet kein Fenster. Ein leerer Instrumentenname scheitert mit `no instrument selected`.

Der Aufruf gibt nichts zurück. Im Studio zeigt der Host ein Fenster. Dieses Fenster zu speichern ist das Speichern des Studios: kein Skriptaufruf schreibt einen `.book`-Pfad. Im eigenständigen Editor behält der Host das Buch, und die Konsole meldet, dass kein Fenster hängt.

Sie können `punched` auch an einem Ausgang `holes` zurückgeben. Der Block zum Öffnen eines Buches nimmt Löcher an und öffnet das Buch aus dem Graphen. [Werte erzeugen](../reference/creation.md) ist die Liste der Aufrufe, die einen midi-Wert, eine Löcherliste oder ein Buch erzeugen.

## Wörter in einer KAR-Datei

Der Abschnitt oben baut Löcher. Wörter sind ein eigener Durchgang, und sie bleiben in einer MIDI-Datei. KAR-Wörter sind ein Ereignis je Silbe oder Kopfzeile. Eine Kopfzeile beginnt mit `@`. `@T` ist der Titel. `@K` markiert eine Karaoke-Datei. Lassen Sie diese Zeilen, wie sie sind, wenn Sie die Wörter übersetzen. In diesem Feld ist `file` der Quellpfad und `out` der Zielpfad, ein Textport.

```lua
function run(inputs)
    local song = midi_read(inputs.file)
    local lines = {}
    for i, line in ipairs(song:lyrics()) do
        if line.text:sub(1, 1) == "@" then
            lines[i] = line.text
        else
            lines[i] = line.text:upper()
        end
    end
    midi_write(midi_lyrics(song, lines), inputs.out)
    return {}
end
```

`midi_lyrics` gibt eine neue Datei zurück. Eine Zeichenkette, die Sie unverändert zurückgeben, behält die ursprünglichen Bytes. Eine Zeichenkette, die Sie ändern, wird als UTF-8 geschrieben. `midi_write` ersetzt den Pfad. Die Noten bleiben. `song:lyrics()` ist das Array, das `midi_lyrics` ersetzt, Index 1 zuerst.
