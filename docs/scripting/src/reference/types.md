# Port types

`ports()` sets `type` to one of these names. They are the graph’s types. A script that returns a value of another shape fails that output. An input arrives as the Lua value in the last column, or as `nil` when the input is empty.

## `text`

A Lua string. The same type as an `instrument` name you pass to `window_open` when the name comes from a text port rather than from `repository_instruments`.

## `integer`

A Lua integer. A float does not satisfy an integer output. `hole_count()` and `count()` return integers.

## `decimal`

A Lua number, or an integer. Both are accepted on output. The engine stores an integer output of this type as a decimal.

## `bool`

`true` or `false`. The integers `1` and `0` are not booleans here.

## `file`

A string path. `book_read` is how that path becomes a book. The port does not open the file by itself.

## `scale`

A [scale](objects.md) value. Produce one with `repository_scale` or `repository_instrument_scale`, or pass the input through.

## `book`

A [book](objects.md) value. Produce one with `book_read` or `book_active`, or pass the input through. A script cannot build a book with `hole`.

## `holes`

A [holes](objects.md) value, or a Lua array of hole values. `holes()` produces the holes value. An array of holes is accepted when you return this type or when you call `window_open`.

## `book_or_holes`

Either a book or holes. Use it on an input that should accept both, the way the open-book block does. Returning either form satisfies the output.

## `midi`

A [midi](objects.md) value. `midi_read` produces one. The Midi File Reading block’s Events output is the same value, lyrics included. Pass the input through, or return the value from `midi_read` or `midi_lyrics`. A value of another shape fails with `returned value is not midi`.

The type names are parsed in `DataType::parse` in `crates/aprint-pipeline/src/model.rs`. A new name there needs a heading on this page.
