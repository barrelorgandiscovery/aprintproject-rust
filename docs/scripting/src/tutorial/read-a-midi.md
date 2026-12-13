# Read a MIDI or KAR file

`.mid`, `.midi`, and `.kar` are one kind of file. A KAR file is a MIDI file whose words are text events, timed to the notes. `midi_read` returns a [midi](../reference/objects.md) value. The sandbox has no `io` library.

A script turns that file into a book in three calls. `midi_read` opens the file. `midi_holes` places each note on a track of an instrument’s scale and returns holes. `window_open` asks the host to open a book from those holes. A script box can call all three today.

## Read the file

A file port arrives as a path string. `midi_read` opens that path. The extension is not checked.

```lua
local song = midi_read(inputs.file)
```

`song:title()` is the first `@T` line, with `@T` removed and the rest trimmed. When no `@T` line has text, the result is the first track name. When the file has neither, the result is an empty string. `song:note_count()` is the number of notes. `song:notes()` is that list, index 1 first, in the order the notes close. Each entry has `channel`, `key`, `name`, `start`, `length`, `velocity`, and `track`. Key 60 has the name `C5`. `channel` is 0 through 15. `track` here is the SMF track of the note-on, from 0. A scale track is a different number, chosen later by `midi_holes`.

`start` and `length` are microseconds. The file’s tempo map is already applied. A file with no tempo event uses 500000 microseconds per quarter, which is 120 quarter notes per minute. `song:tempos()` and `song:signatures()` are those events. A note-on with velocity 0 is a note-off and is not counted. A note-off with no note-on is ignored.

A path that cannot be opened fails with `Could not read {path}: …`. A file that is not MIDI fails with the reader’s message. `SMPTE MIDI timing is not supported`, `midi pulses per quarter is 0`, and `midi tempo is 0` are three of those messages.

The same midi value arrives on a `midi` input. The Events output of Midi File Reading is that value, words included. When that port is connected, use the input in place of `midi_read`.

## Place the notes on a scale

A hole is a track, a start, and a length. The track is an index on the instrument’s scale. `repository_instrument_scale` loads that scale by the instrument’s name. The names are `repository_instruments()`. `midi_holes` chooses a track for each note.

```lua
local scale = repository_instrument_scale(inputs.instrument)
local punched, missed = midi_holes(song, scale, 0)
```

The third argument is an integer added to each key before a track is chosen. `0` leaves the key as it is. `2` places every note two semitones higher. A number outside 32-bit range fails with `semitones do not fit`.

Channel 9 matches a percussion track whose MIDI number is the shifted key. Every other channel matches a note track with that MIDI number. The first matching track wins. Register tracks and silent tracks stay empty.

`punched` is a [holes](../reference/objects.md) value. `punched:count()` is how many notes found a track. The hole times are the note times. `missed` is a Lua array of the notes that matched no track. It may be empty. Each entry has `key`, `start`, and `length`. `key` is the number after the shift when that number is still 0 through 127. When the shift leaves that range, `key` is the original number.

Keep both return values. A table field keeps only `punched`. An unknown instrument name fails with `instrument {name} not found`.

## Open the book

`window_open` asks the host to open a book on that instrument and copies the holes. This box is the whole conversion. `file` is the MIDI or KAR path. `instrument` is the instrument name.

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

The host builds a new book on the instrument’s scale. A track outside that scale is skipped. The title is empty. Tempo events, signature events, and words stay on the midi value. The hole times already include the tempo, so the durations on the book are the performance. An empty holes value opens no window. An empty instrument name fails with `no instrument selected`.

The call returns nothing. In the studio the host shows a window. Saving that window is the studio’s save: there is no script call that writes a `.book` path. In the standalone editor the host stores the book and the console reports that no window is attached.

You can also return `punched` on a `holes` output. The open-book block accepts holes and opens the book from the graph. [Creating values](../reference/creation.md) is the list of calls that produce a midi value, a holes list, or a book.

## Words in a KAR file

The section above builds holes. Words are a separate pass, and they stay in a MIDI file. KAR words are one event per syllable or header. A header starts with `@`. `@T` is the title. `@K` marks a karaoke file. Leave those lines as they are when you translate the words. In this box `file` is the source path and `out` is the destination path, a text port.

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

`midi_lyrics` returns a new file. A string you pass back unchanged keeps the original bytes. A string you change is written as UTF-8. `midi_write` replaces the path. The notes stay. `song:lyrics()` is the array `midi_lyrics` replaces, index 1 first.
