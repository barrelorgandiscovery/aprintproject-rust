# Creating values

Each object has one way in. A script cannot construct a book or a scale from fields. It cannot change a value it holds. It creates a new one and passes that on.

| You need | Call | You get |
|---|---|---|
| One hole | `hole(track, start, length)` | hole |
| A list the graph can carry | `holes({ hole(...), ... })` | holes |
| The holes of a book, as a count | `book_holes(book)` | holes |
| A book from a file | `book_read(path)` | book |
| The studio’s open book | `book_active()` | book |
| A scale by name | `repository_scale(name)` | scale |
| The scale of an instrument | `repository_instrument_scale(name)` | scale |
| The list of those names | `repository_scales()`, `repository_instruments()` | array of strings |
| A MIDI or KAR file | `midi_read(path)` | midi |
| The same file with new words | `midi_lyrics(song, texts)` | midi |

A graph input is the other source. The port type decides the Lua value. See [Port types](types.md). An input with nothing on it is omitted, so the key is `nil`.

## Hole

```lua
hole(0, 0, 1000000)          -- track 0, from the start, one second
hole(2, -500000, 250000)     -- may start before the origin
```

Track, start, and length are integers. The track must fit in 16 bits.

## Holes

```lua
local notes = holes({
    hole(0, 0, 400000),
    hole(0, 500000, 400000),
})
```

The table is an array. Index 1 is the first hole. `notes:count()` is `2`.

A `holes` output may return that array without the `holes()` call. `window_open` accepts the array, the holes value, or a book.

## Book

`book_read` and `book_active` are the constructors. `window_open` does not return the book it asked the host to show. The script keeps going with the values it already has.

A book input on a script box is the same wrapper as `book_read`. `book:title()`, `book:hole_count()`, `book:holes()`, and `book:scale()` work on both.

## Scale

`repository_scale` and `repository_instrument_scale` are the constructors. `book:scale()` returns the same wrapper. A `scale` input is that wrapper too. `scale:name()`, `scale:track_count()`, `scale:track`, `scale:mm_to_time`, and `scale:time_to_mm` work on all of them.

Names come from the arrays:

```lua
local names = repository_scales()
local scale = repository_scale(names[1])
```

`names[1]` is `nil` when the array is empty. Call `repository_scale` only when the name is a string.

## MIDI and KAR

```lua
local song = midi_read(inputs.file)
local punched, missed = midi_holes(song, scale, 0)
```

`midi_read` and `midi_lyrics` are the constructors. A `midi` input is the same value, including the Events output of Midi File Reading. `midi_holes` returns holes, not a midi value. `midi_write` writes a path and returns nothing.

`midi_holes` places the file on the scale. Pass those holes to `window_open` with the instrument name and the host opens a book. The steps are in [Read a MIDI or KAR file](../tutorial/read-a-midi.md).

The words are `song:lyrics()`. Change them by passing a new array to `midi_lyrics`. The call returns a new file. The file you already hold is unchanged.

## What you cannot create

| Absent call | Use instead |
|---|---|
| A book from a title and a hole list | `window_open` on the holes, with an instrument name |
| A scale from a track count | `repository_scale` or `repository_instrument_scale` |
| A changed hole | `hole(note:track(), new_start, new_length)` |
| A hole read back out of `book_holes` | `book:holes()`, which is a Lua array, or build the holes yourself |
| A MIDI file built from holes | `midi_read`, then `midi_holes` to place that file on a scale |
