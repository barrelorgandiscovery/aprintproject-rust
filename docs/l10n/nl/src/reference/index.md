# Catalogus

Gebonden namen staan geregistreerd in `crates/aprint-pipeline/src/script.rs`. De koppen in [Functies](functions.md) en [Objecten](objects.md) zijn die lijst. Een test faalt als de twee uiteenlopen.

Het startpunt van een boekscript staat in [Boekconsole](book-console.md). `title()`, `parameters()` en de terugkeersleutels zijn geen Lua-functies.

## Functies die vandaag gebonden zijn

| Aanroep | Geeft terug |
|---|---|
| [`repository_scales()`](functions.md) | array van schaalnamen |
| [`repository_scale(name)`](functions.md) | schaal |
| [`repository_instruments()`](functions.md) | array van instrumentnamen |
| [`repository_instrument_scale(name)`](functions.md) | schaal |
| [`book_read(path)`](functions.md) | boek |
| [`book_active()`](functions.md) | boek |
| [`book_holes(book)`](functions.md) | gaten |
| [`scale_name(scale)`](functions.md) | tekenreeks |
| [`hole(track, start, length)`](functions.md) | gat |
| [`holes({ hole, ... })`](functions.md) | gaten |
| [`holes_merge(notes)`](functions.md) | gaten |
| [`window_open(value, instrument)`](functions.md) | niets |
| [`midi_read(path)`](functions.md) | midi |
| [`midi_holes(song, scale, semitones)`](functions.md) | gaten, en een array noten zonder spoor |
| [`midi_lyrics(song, texts)`](functions.md) | midi |
| [`midi_write(song, path)`](functions.md) | niets |
| [`print(...)`](functions.md) | niets |

## Methoden die vandaag gebonden zijn

| Waarde | Methoden |
|---|---|
| gat | [`track`](objects.md), [`start`](objects.md), [`length`](objects.md) |
| gaten | [`count`](objects.md) |
| boek | [`title`](objects.md), [`hole_count`](objects.md), [`holes`](objects.md), [`scale`](objects.md) |
| schaal | [`name`](objects.md), [`track_count`](objects.md), [`track`](objects.md), [`mm_to_time`](objects.md), [`time_to_mm`](objects.md) |
| midi | [`title`](objects.md), [`note_count`](objects.md), [`lyric_count`](objects.md), [`karaoke`](objects.md), [`format`](objects.md), [`track_count`](objects.md), [`notes`](objects.md), [`lyrics`](objects.md), [`tempos`](objects.md), [`signatures`](objects.md) |

## Boekvenster

Deze namen zijn het startpunt van een boekscript. Het zijn geen Lua-functies in `script.rs`. Een scriptvak ziet ze niet. Het scriptpaneel roept ze aan.

| Naam | Rol |
|---|---|
| `title()` | Kop van het open bestand. Optioneel. |
| `parameters()` | Velden die het paneel toont vóór Uitvoeren. Optioneel. |
| `run(book, parameters)` | De omvorming. |
| `replace_holes` | Terugkeersleutel. Vervangt elk gat. Eén ongedaan maken. |
| `replace_selection` | Terugkeersleutel. Vervangt de selectie. Eén ongedaan maken. |
| `selection` | Array van de geselecteerde gaten voor deze aanroep. |
| `instrument` | Instrumentnaam van dit venster, of `nil`. |

## Canvasgereedschap

Deze namen zijn het startpunt van een canvasgereedschap. Het zijn geen Lua-functies in `script.rs`. Een scriptvak en een boekscript krijgen de aanwijzer-terugroepen niet. Het venster Lua-gereedschap laadt ze.

| Naam | Rol |
|---|---|
| `title()` | Kop van het open gereedschap. Optioneel. |
| `mouse_released(event)` | Gebruikelijke plaats om te ponsen of te vullen. |
| `paint()` | Overlayvormen. |
| `add_and_merge` | Terugkeersleutel. Ponst die gaten. Eén ongedaan maken. |
| `cut` | Terugkeersleutel. Vult die stukken. Eén ongedaan maken. |
