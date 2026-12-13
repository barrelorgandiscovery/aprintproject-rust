# Waarden maken

Elk object heeft één weg naar binnen. Een script kan een boek of een schaal niet uit velden bouwen. Het kan een waarde die het vasthoudt niet wijzigen. Het maakt een nieuwe en geeft die door.

| U hebt nodig | Aanroep | U krijgt |
|---|---|---|
| Eén gat | `hole(track, start, length)` | gat |
| Een lijst die de graaf kan dragen | `holes({ hole(...), ... })` | gaten |
| De gaten van een boek, als aantal | `book_holes(book)` | gaten |
| Een boek uit een bestand | `book_read(path)` | boek |
| Het open boek van de studio | `book_active()` | boek |
| Een schaal op naam | `repository_scale(name)` | schaal |
| De schaal van een instrument | `repository_instrument_scale(name)` | schaal |
| De lijst van die namen | `repository_scales()`, `repository_instruments()` | array van tekenreeksen |
| Een MIDI- of KAR-bestand | `midi_read(path)` | midi |
| Hetzelfde bestand met nieuwe woorden | `midi_lyrics(song, texts)` | midi |

Een graafingang is de andere bron. Het poorttype beslist de Lua-waarde. Zie [Poorttypen](types.md). Een ingang waar niets op zit wordt weggelaten, de sleutel is dus `nil`.

## Gat

```lua
hole(0, 0, 1000000)          -- track 0, from the start, one second
hole(2, -500000, 250000)     -- may start before the origin
```

Spoor, begin en lengte zijn gehele getallen. Het spoor moet in 16 bits passen.

## Gaten

```lua
local notes = holes({
    hole(0, 0, 400000),
    hole(0, 500000, 400000),
})
```

De tabel is een array. Index 1 is het eerste gat. `notes:count()` is `2`.

Een uitgang `holes` mag die array teruggeven zonder de aanroep `holes()`. `window_open` aanvaardt de array, de holes-waarde of een boek.

## Boek

`book_read` en `book_active` zijn de constructors. `window_open` geeft het boek niet terug dat het de host vroeg te tonen. Het script gaat verder met de waarden die het al heeft.

Een bookingang op een scriptvak is dezelfde wikkel als `book_read`. `book:title()`, `book:hole_count()`, `book:holes()` en `book:scale()` werken op beide.

## Schaal

`repository_scale` en `repository_instrument_scale` zijn de constructors. `book:scale()` geeft dezelfde wikkel terug. Een ingang `scale` is die wikkel ook. `scale:name()`, `scale:track_count()`, `scale:track`, `scale:mm_to_time` en `scale:time_to_mm` werken op alle.

De namen komen uit de arrays:

```lua
local names = repository_scales()
local scale = repository_scale(names[1])
```

`names[1]` is `nil` als de array leeg is. Roep `repository_scale` alleen aan als de naam een tekenreeks is.

## MIDI en KAR

```lua
local song = midi_read(inputs.file)
local punched, missed = midi_holes(song, scale, 0)
```

`midi_read` en `midi_lyrics` zijn de constructors. Een ingang `midi` is dezelfde waarde, ook de uitgang Gebeurtenissen van Midi-bestand lezen. `midi_holes` geeft gaten terug, geen midi-waarde. `midi_write` schrijft een pad en geeft niets terug.

`midi_holes` legt het bestand op de schaal. Geef die gaten met de instrumentnaam aan `window_open`, en de host opent een boek. De stappen staan in [Een MIDI- of KAR-bestand lezen](../tutorial/read-a-midi.md).

De woorden zijn `song:lyrics()`. Wijzig ze door een nieuwe array aan `midi_lyrics` te geven. De aanroep geeft een nieuw bestand terug. Het bestand dat u al vasthoudt is ongewijzigd.

## Wat u niet kunt maken

| Ontbrekende aanroep | Gebruik in plaats daarvan |
|---|---|
| Een boek uit een titel en een gatenlijst | `window_open` op de gaten, met een instrumentnaam |
| Een schaal uit een spooraantal | `repository_scale` of `repository_instrument_scale` |
| Een gewijzigd gat | `hole(note:track(), new_start, new_length)` |
| Een gat teruggelezen uit `book_holes` | `book:holes()`, een Lua-array, of bouw de gaten zelf |
| Een MIDI-bestand gebouwd uit gaten | `midi_read`, daarna `midi_holes` om dat bestand op een schaal te leggen |
