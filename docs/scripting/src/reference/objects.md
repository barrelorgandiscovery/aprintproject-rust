# Objects

A script never receives the kernel types. Each value below is a wrapper. The methods are the whole surface. None of them write. Call them with a colon: `note:start()`.

Track numbers on a hole are the kernel index. Track 0 is the first track. The book window labels that track as 1.

Times are integers of microseconds.

## hole

Created by [`hole`](functions.md). Three methods.

### `track`

```lua
note:track()
```

Returns the track index as an integer.

### `start`

```lua
note:start()
```

Returns the start time in microseconds.

### `length`

```lua
note:length()
```

Returns the length in microseconds.

To move or resize, construct another hole:

```lua
hole(note:track(), note:start() + 1000000, note:length())
```

A holes list from [`book_holes`](functions.md) does not hand these objects back. `book:holes()`, on the book below, does: it is a Lua array of hole values.

## holes

Created by [`holes`](functions.md) or by [`book_holes`](functions.md). One method.

### `count`

```lua
notes:count()
```

Returns the number of holes as an integer. There is no `notes[i]` and no iterator on this value.

## book

Created by [`book_read`](functions.md) or [`book_active`](functions.md), or received on a `book` input. Six methods.

### `title`

```lua
book:title()
```

Returns the book title as a string. An untitled book returns an empty string.

### `hole_count`

```lua
book:hole_count()
```

Returns the number of holes as an integer. Events are not included.

### `holes`

```lua
book:holes()
```

Returns a Lua array of hole values, index 1 first, ordered by track, then start, then id. `ipairs` walks it. This is not the holes value from [`book_holes`](functions.md), which only has `count()`.

A script box can call this today.

### `tempos`

```lua
book:tempos()
```

Returns a Lua array of tables, in time order. `start` is microseconds. `crotchet` is microseconds per quarter. A book without a tempo event returns an empty array: give the script a tempo parameter for that case.

### `signatures`

```lua
book:signatures()
```

Returns a Lua array of tables, in time order. `start` is microseconds. `numerator` and `denominator` are the time signature, so 6 and 8 are 6/8. A book without a time signature returns an empty array.

### `scale`

```lua
book:scale()
```

Returns the book’s scale. The scale methods follow.

## scale

Created by [`repository_scale`](functions.md), [`repository_instrument_scale`](functions.md), or `book:scale()`. Five methods.

### `name`

```lua
scale:name()
```

Returns the scale name. [`scale_name`](functions.md) returns the same string.

### `track_count`

```lua
scale:track_count()
```

Returns the number of tracks as an integer. Track indexes that exist are `0` through `track_count() - 1`.

### `track`

```lua
scale:track(index)
```

`index` starts at 0. Returns a table. `kind` is `silent`, `note`, `percussion`, `register_start`, or `register_reset`. `midi` is the MIDI number, or absent when the track has none. `group` is the pipe-stop group, or absent. `stop` is the register stop, or absent. An index outside the scale fails with `track {index} is outside the scale`. A negative index fails with `track does not fit`.

This `track` is the scale method. [`note:track()`](#track) is the hole method and returns an integer.

### `mm_to_time`

```lua
scale:mm_to_time(mm)
```

`mm` is a number of millimetres. Returns microseconds as an integer. The conversion truncates toward zero. Anything other than a number fails with `expected a number`.

### `time_to_mm`

```lua
scale:time_to_mm(us)
```

`us` is an integer number of microseconds. Returns millimetres. A value that is not a whole number fails with `expected an integer`.

## midi

Created by [`midi_read`](functions.md) or [`midi_lyrics`](functions.md), or received on a `midi` input. The same value comes from the Midi File Reading block. Ten methods. None of them write. A script box can call them today.

`.mid`, `.midi`, and `.kar` are one container. KAR stores the words as text events and lyric events. A line of words may be several events. Headers in a soft-karaoke file are text events whose text starts with `@`.

### `title`

```lua
song:title()
```

Returns the first `@T` line with `@T` removed, then trimmed. `@THello` is `Hello`. When no `@T` line has text, the result is the first track name. When the file has neither, the result is an empty string.

### `note_count`

```lua
song:note_count()
```

Returns the number of notes as an integer. A note-on with velocity 0 is a note-off and is not counted. A note-off with no note-on is ignored.

### `lyric_count`

```lua
song:lyric_count()
```

Returns the number of text and lyric events as an integer. Karaoke headers are included.

### `karaoke`

```lua
song:karaoke()
```

Returns `true` when the file has a lyric event, or a text event whose text starts with `@K`. `@KMIDI KARAOKE FILE` is that header. Otherwise returns `false`.

### `format`

```lua
song:format()
```

Returns the SMF format as an integer: `0` one track, `1` parallel tracks, `2` sequential tracks.

### `track_count`

```lua
song:track_count()
```

Returns the number of SMF tracks as an integer. Track 0 is the first track. This is not a scale’s track count. [`scale:track_count()`](#track_count) is that number.

### `notes`

```lua
song:notes()
```

Returns a Lua array of tables, index 1 first, in the order the notes close. Each table has:

| Field | Meaning |
|---|---|
| `channel` | 0 through 15. Channel 9 is percussion when [`midi_holes`](functions.md) places the note. |
| `key` | MIDI number, 0 through 127. |
| `name` | The studio’s note name. Key 60 is `C5`. |
| `start` | Start time in microseconds. |
| `length` | Length in microseconds. |
| `velocity` | The note-on velocity, 1 through 127. |
| `track` | SMF track index, from 0. This is the track of the note-on. |

### `lyrics`

```lua
song:lyrics()
```

Returns a Lua array of tables, index 1 first. The order is the file order: track 0 from the start of that track, then track 1. [`midi_lyrics`](functions.md) replaces index 1 with the first string, then the next.

| Field | Meaning |
|---|---|
| `start` | Time in microseconds. |
| `text` | The event text. Bytes that are not UTF-8 become `U+FFFD` in this string. The file keeps those bytes until the string is changed. |
| `kind` | `text` or `lyric`. |
| `track` | SMF track index, from 0. |

### `tempos`

```lua
song:tempos()
```

Returns a Lua array of tables. `start` is microseconds. `crotchet` is microseconds per quarter. Two tempo events at the same tick become one, and the later event in the file wins. A file with no tempo event returns an empty array. Note times still use 500000 microseconds per quarter until the first tempo.

### `signatures`

```lua
song:signatures()
```

Returns a Lua array of tables. `start` is microseconds. `numerator` and `denominator` are the time signature, so 4 and 4 are 4/4. A denominator the reader cannot store is omitted.
