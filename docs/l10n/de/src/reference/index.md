# Katalog

Gebundene Namen sind in `crates/aprint-pipeline/src/script.rs` registriert. Die Überschriften in [Funktionen](functions.md) und [Objekte](objects.md) sind diese Liste. Ein Test scheitert, wenn die beiden auseinanderlaufen.

Der Einstieg eines Buchskripts ist in [Buchkonsole](book-console.md) festgelegt. `title()`, `parameters()` und die Rückgabeschlüssel sind keine Lua-Funktionen.

## Heute gebundene Funktionen

| Aufruf | Gibt zurück |
|---|---|
| [`repository_scales()`](functions.md) | Array von Skalennamen |
| [`repository_scale(name)`](functions.md) | Skala |
| [`repository_instruments()`](functions.md) | Array von Instrumentennamen |
| [`repository_instrument_scale(name)`](functions.md) | Skala |
| [`book_read(path)`](functions.md) | Buch |
| [`book_active()`](functions.md) | Buch |
| [`book_holes(book)`](functions.md) | Löcher |
| [`scale_name(scale)`](functions.md) | Zeichenkette |
| [`hole(track, start, length)`](functions.md) | Loch |
| [`holes({ hole, ... })`](functions.md) | Löcher |
| [`holes_merge(notes)`](functions.md) | Löcher |
| [`window_open(value, instrument)`](functions.md) | nichts |
| [`midi_read(path)`](functions.md) | midi |
| [`midi_holes(song, scale, semitones)`](functions.md) | Löcher und ein Array unpassender Noten |
| [`midi_lyrics(song, texts)`](functions.md) | midi |
| [`midi_write(song, path)`](functions.md) | nichts |
| [`print(...)`](functions.md) | nichts |

## Heute gebundene Methoden

| Wert | Methoden |
|---|---|
| Loch | [`track`](objects.md), [`start`](objects.md), [`length`](objects.md) |
| Löcher | [`count`](objects.md) |
| Buch | [`title`](objects.md), [`hole_count`](objects.md), [`holes`](objects.md), [`scale`](objects.md) |
| Skala | [`name`](objects.md), [`track_count`](objects.md), [`track`](objects.md), [`mm_to_time`](objects.md), [`time_to_mm`](objects.md) |
| midi | [`title`](objects.md), [`note_count`](objects.md), [`lyric_count`](objects.md), [`karaoke`](objects.md), [`format`](objects.md), [`track_count`](objects.md), [`notes`](objects.md), [`lyrics`](objects.md), [`tempos`](objects.md), [`signatures`](objects.md) |

## Buchfenster

Diese Namen sind der Einstieg eines Buchskripts. Sie sind keine Lua-Funktionen in `script.rs`. Ein Skriptfeld sieht sie nicht. Der Skriptbereich ruft sie.

| Name | Rolle |
|---|---|
| `title()` | Überschrift der offenen Datei. Optional. |
| `parameters()` | Felder, die der Bereich vor Ausführen zeigt. Optional. |
| `run(book, parameters)` | Die Umformung. |
| `replace_holes` | Rückgabeschlüssel. Ersetzt jedes Loch. Ein Rückgängig. |
| `replace_selection` | Rückgabeschlüssel. Ersetzt die Auswahl. Ein Rückgängig. |
| `selection` | Array der für diesen Aufruf ausgewählten Löcher. |
| `instrument` | Instrumentenname dieses Fensters, oder `nil`. |

## Flächenwerkzeuge

Diese Namen sind der Einstieg eines Flächenwerkzeugs. Sie sind keine Lua-Funktionen in `script.rs`. Ein Skriptfeld und ein Buchskript erhalten die Zeigerrückrufe nicht. Das Fenster Lua-Werkzeuge lädt sie.

| Name | Rolle |
|---|---|
| `title()` | Überschrift des offenen Werkzeugs. Optional. |
| `mouse_released(event)` | Üblicher Ort zum Stanzen oder Füllen. |
| `paint()` | Overlay-Formen. |
| `add_and_merge` | Rückgabeschlüssel. Stanzt diese Löcher. Ein Rückgängig. |
| `cut` | Rückgabeschlüssel. Füllt diese Spannen. Ein Rückgängig. |
