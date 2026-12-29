# Functions

These names are global in every script state. They are the only application services a script can call. Adding one is a change to `script.rs`, then a heading on this page. A service that uses the open session is also a method on `PipelineHost`. `midi_read` and `midi_write` stay in the pipeline, with the MIDI file block.

Arguments are positional. A wrong type fails the script. The book is left unchanged because a script box does not edit the open book, and a book script applies its result only after `run` returns.

## `repository_scales`

```lua
repository_scales()
```

Returns a Lua array of scale names, index 1 first. The names are the scales the host is using: the studio snapshot, or the repository folder given to the standalone model editor. An empty source returns an empty array, which `ipairs` does not enter.

## `repository_scale`

```lua
repository_scale(name)
```

`name` is a string. Returns that [scale](objects.md). The error is `scale {name} not found`.

## `repository_instruments`

```lua
repository_instruments()
```

Returns a Lua array of instrument names, index 1 first. A bundle the repository could not read is absent.

## `repository_instrument_scale`

```lua
repository_instrument_scale(name)
```

`name` is a string. Returns the [scale](objects.md) stored on that instrument. The error is `instrument {name} not found`.

## `book_read`

```lua
book_read(path)
```

`path` is a string. Returns the [book](objects.md) read from that file. This is the way to read a book. There is no `io` library. A path that cannot be read, or a file that is not a book, fails the script with the reader’s message.

## `book_active`

```lua
book_active()
```

Returns the book open in the studio. The error is `no active book`. The standalone model editor has no studio book, so this call fails there unless a host was given one. The value is a copy. Later edits in the window are not visible in this value.

## `book_holes`

```lua
book_holes(book)
```

`book` is a book value. Returns a [holes](objects.md) value holding a copy of every hole, ordered by track, then start, then id. The holes value exposes `count()`. It does not expose the individual holes. `book:holes()` returns those holes as a Lua array.

## `scale_name`

```lua
scale_name(scale)
```

`scale` is a scale value. Returns its name as a string. `scale:name()` is the same text.

## `hole`

```lua
hole(track, start, length)
```

Creates one [hole](objects.md). All three arguments are integers.

| Argument | Meaning |
|---|---|
| `track` | Track index from 0. Must fit in an unsigned 16-bit number. Otherwise the error is `track does not fit`. |
| `start` | Start time in microseconds. May be negative. |
| `length` | Length in microseconds. |

The hole is a new value. Calling `hole` again with different numbers is how you change a start or a length. There is no setter.

## `holes`

```lua
holes({ hole, ... })
```

The argument is a Lua array of hole values, index 1 first. Returns a [holes](objects.md) value the graph can carry on a `holes` port and that `window_open` accepts. Named keys are ignored. An element that is not a hole fails the call.

An output port of type `holes` also accepts this array directly, without wrapping it in `holes`.

## `holes_merge`

```lua
holes_merge(notes)
```

`notes` is a holes value or a Lua array of holes. Returns a [holes](objects.md) value. On each track, holes that overlap or touch become one hole from the earliest start to the latest end. Other tracks stay separate. The open book is unchanged. A book script applies the list by returning it as `replace_holes`. A value that is neither form fails with `returned value is not holes`.

A script box can call this today.

## `window_open`

```lua
window_open(value, instrument)
```

Asks the host to open a book on `instrument`.

| Argument | Meaning |
|---|---|
| `value` | A book, a holes value, or a Lua array of holes. |
| `instrument` | The instrument name. An empty name fails with `no instrument selected`. An unknown name fails with `instrument {name} not found`. |

The host builds a new book on that instrument’s scale and copies the holes whose track exists on the scale. A track outside the scale is skipped. The title is empty. Events are not copied.

An empty holes value opens no window. A book is not empty just because it has no holes. The host still asks to open that book.

The script does not choose the window. In the studio the host shows one. In the standalone editor the host stores the book and the console reports that no window is attached.

## `midi_read`

```lua
midi_read(path)
```

`path` is a string. Returns the [midi](objects.md) file at that path. `.mid`, `.midi`, and `.kar` are the same container. The extension is not checked. This is the way to read a MIDI or KAR file. There is no `io` library.

A path that cannot be opened fails with `Could not read {path}: …`. A file that is not MIDI fails with the reader’s message. `SMPTE MIDI timing is not supported`, `midi pulses per quarter is 0`, and `midi tempo is 0` are three of those messages.

A script box can call this today.

## `midi_holes`

```lua
local punched, missed = midi_holes(song, scale, semitones)
```

Places the file’s notes on `scale` and returns two values. In a list that keeps one value, such as a table field, only `punched` is kept.

| Argument | Meaning |
|---|---|
| `song` | A midi value. |
| `scale` | A scale value. |
| `semitones` | An integer added to each key before a track is chosen. `0` leaves the key as it is. A number outside 32-bit range fails with `semitones do not fit`. |

`punched` is a [holes](objects.md) value. Times are the note times in microseconds. The file’s tempo map is already applied. A file with no tempo event uses 500000 microseconds per quarter, which is 120 quarter notes per minute. Channel 9 matches a percussion track. Every other channel matches a note track. The first matching track wins. A percussion hole is the one that drives the organ: it starts earlier than the note by the track’s delay, never before 0, and takes the track’s standard length when the scale defines one.

`missed` is a Lua array of the notes that matched no track. It may be empty. Each entry has `key`, `start`, and `length`. `key` is the number after the shift when that number is still 0 through 127. When the shift leaves that range, `key` is the original number.

`window_open` accepts `punched`. The hole times are the ones punched in the book. Tempo and signature events are not copied onto the book.

A script box can call this today.

## `midi_lyrics`

```lua
midi_lyrics(song, texts)
```

Returns a new [midi](objects.md) value. `texts` is a Lua array of strings, index 1 first, one string per lyric in `song:lyrics()`. A different length fails with `lyric list has {n} lines and the file has {m}`. An element that is not a string fails the call.

A string equal to the current text leaves that event’s original bytes in place, including bytes that are not UTF-8. A different string replaces that event and is written as UTF-8. Notes, tempo, and every other event stay. `title()` follows the first `@T` line when one remains.

A script box can call this today.

## `midi_write`

```lua
midi_write(song, path)
```

Writes `song` to `path`. A file whose lyrics were not changed is the same bytes that were read. A changed lyric is written with the rest of the file around it. An existing file at `path` is replaced. A path that cannot be written fails with `Could not write {path}: …`.

A script box can call this today.

## `print`

```lua
print(...)
```

During `run`, each call becomes one console line. Arguments are turned into text and joined with a tab. `nil` is the text `nil`. A hole or a book is Lua’s default text for that userdata, which is not a dump of its fields. Print the methods you care about: `note:start()`, `book:title()`.

During `label` and `ports`, `print` is discarded. A book script will follow the same split: `print` during `title` and `parameters` is discarded, and `print` during `run` is kept.
