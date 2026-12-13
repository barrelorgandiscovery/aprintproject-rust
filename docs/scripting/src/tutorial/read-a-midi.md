# Read a MIDI or KAR file

`.mid`, `.midi`, and `.kar` are one kind of file. A KAR file is a MIDI file whose words are text events, timed to the notes. `midi_read` returns a [midi](../reference/objects.md) value. The sandbox has no `io` library.

This box places the notes on an instrument and opens that book. Notes with no track are counted. The hole times are already microseconds.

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

`midi_holes` returns the holes and then the notes that matched nothing. `0` is the semitone shift. Channel 9 matches percussion. Every other channel matches a note track. `window_open` copies the holes. It does not copy tempo events. The times already include the file’s tempo.

A file port can feed the Midi File Reading block instead. That block’s Events output is the same midi value, words included. A script box can take that port, change the words, and pass the file on.

KAR words are one event per syllable or header. A header starts with `@`. `@T` is the title. `@K` marks a karaoke file. Leave those lines as they are when you translate the words. In this box `file` is the source path and `out` is the destination path, a text port.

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

`midi_lyrics` returns a new file. A string you pass back unchanged keeps the original bytes. A string you change is written as UTF-8. `midi_write` replaces the path. The notes stay.

`song:notes()` is the array behind `note_count()`. Each entry has `channel`, `key`, `name`, `start`, `length`, `velocity`, and `track`. Key 60 has the name `C5`. `song:lyrics()` is the array `midi_lyrics` replaces, index 1 first.
