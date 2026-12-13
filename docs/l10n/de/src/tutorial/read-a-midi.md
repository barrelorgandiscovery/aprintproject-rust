# Eine MIDI- oder KAR-Datei lesen

`.mid`, `.midi` und `.kar` sind eine Art Datei. Eine KAR-Datei ist eine MIDI-Datei, deren Wörter Textereignisse sind, auf die Noten getaktet. `midi_read` gibt einen [midi](../reference/objects.md)-Wert zurück. Der Sandkasten hat keine `io`-Bibliothek.

Dieses Feld setzt die Noten auf ein Instrument und öffnet dieses Buch. Noten ohne Spur werden gezählt. Die Lochzeiten sind schon Mikrosekunden.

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

`midi_holes` gibt die Löcher zurück und dann die Noten, die nichts getroffen haben. `0` ist die Verschiebung in Halbtönen. Kanal 9 trifft Schlagzeug. Jeder andere Kanal trifft eine Notenspur. `window_open` kopiert die Löcher. Es kopiert keine Tempoereignisse. Die Zeiten enthalten das Tempo der Datei schon.

Ein Dateiport kann stattdessen den Block Midi-Datei lesen speisen. Der Ausgang Ereignisse dieses Blocks ist derselbe midi-Wert, Wörter eingeschlossen. Ein Skriptfeld kann diesen Port nehmen, die Wörter ändern und die Datei weitergeben.

KAR-Wörter sind ein Ereignis je Silbe oder Kopfzeile. Eine Kopfzeile beginnt mit `@`. `@T` ist der Titel. `@K` markiert eine Karaoke-Datei. Lassen Sie diese Zeilen, wie sie sind, wenn Sie die Wörter übersetzen. In diesem Feld ist `file` der Quellpfad und `out` der Zielpfad, ein Textport.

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

`midi_lyrics` gibt eine neue Datei zurück. Eine Zeichenkette, die Sie unverändert zurückgeben, behält die ursprünglichen Bytes. Eine Zeichenkette, die Sie ändern, wird als UTF-8 geschrieben. `midi_write` ersetzt den Pfad. Die Noten bleiben.

`song:notes()` ist das Array hinter `note_count()`. Jeder Eintrag hat `channel`, `key`, `name`, `start`, `length`, `velocity` und `track`. Taste 60 hat den Namen `C5`. `song:lyrics()` ist das Array, das `midi_lyrics` ersetzt, Index 1 zuerst.
