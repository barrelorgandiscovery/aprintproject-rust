# Catalog

Bound names are registered in `crates/aprint-pipeline/src/script.rs`. The headings in [Functions](functions.md) and [Objects](objects.md) are that list. A test fails when the two disagree.

The book-script entry point is specified in [Book console](book-console.md). `title()`, `parameters()`, and the return keys are not Lua functions.

## Functions bound today

| Call | Returns |
|---|---|
| [`repository_scales()`](functions.md) | array of scale names |
| [`repository_scale(name)`](functions.md) | scale |
| [`repository_instruments()`](functions.md) | array of instrument names |
| [`repository_instrument_scale(name)`](functions.md) | scale |
| [`book_read(path)`](functions.md) | book |
| [`book_active()`](functions.md) | book |
| [`book_holes(book)`](functions.md) | holes |
| [`scale_name(scale)`](functions.md) | string |
| [`hole(track, start, length)`](functions.md) | hole |
| [`holes({ hole, ... })`](functions.md) | holes |
| [`holes_merge(notes)`](functions.md) | holes |
| [`window_open(value, instrument)`](functions.md) | nothing |
| [`midi_read(path)`](functions.md) | midi |
| [`midi_holes(song, scale, semitones)`](functions.md) | holes, and an array of unmatched notes |
| [`midi_lyrics(song, texts)`](functions.md) | midi |
| [`midi_write(song, path)`](functions.md) | nothing |
| [`print(...)`](functions.md) | nothing |

## Methods bound today

| Value | Methods |
|---|---|
| hole | [`track`](objects.md), [`start`](objects.md), [`length`](objects.md) |
| holes | [`count`](objects.md) |
| book | [`title`](objects.md), [`hole_count`](objects.md), [`holes`](objects.md), [`scale`](objects.md) |
| scale | [`name`](objects.md), [`track_count`](objects.md), [`track`](objects.md), [`mm_to_time`](objects.md), [`time_to_mm`](objects.md) |
| midi | [`title`](objects.md), [`note_count`](objects.md), [`lyric_count`](objects.md), [`karaoke`](objects.md), [`format`](objects.md), [`track_count`](objects.md), [`notes`](objects.md), [`lyrics`](objects.md), [`tempos`](objects.md), [`signatures`](objects.md) |

## Book window

These names are the book-script entry point. They are not Lua functions in `script.rs`. A script box does not see them. The Scripts dock calls them.

| Name | Role |
|---|---|
| `title()` | Heading of the open file. Optional. |
| `parameters()` | Fields the dock shows before Run. Optional. |
| `run(book, parameters)` | The transformation. |
| `replace_holes` | Return key. Replaces every hole. One undo. |
| `replace_selection` | Return key. Replaces the selection. One undo. |
| `selection` | Array of selected holes for this call. |
| `instrument` | Instrument name for this window, or `nil`. |

## Canvas tools

These names are the canvas-tool entry point. They are not Lua functions in `script.rs`. A script box and a book script do not receive the pointer callbacks. The Lua tools window loads them.

| Name | Role |
|---|---|
| `title()` | Heading of the open tool. Optional. |
| `mouse_released(event)` | Typical place to punch or fill. |
| `paint()` | Overlay shapes. |
| `add_and_merge` | Return key. Punches those holes. One undo. |
| `cut` | Return key. Fills those spans. One undo. |
