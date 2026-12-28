# Objecten

Een script ontvangt nooit de kerneltypen. Elke waarde hieronder is een wikkel. De methoden zijn het hele oppervlak. Geen ervan schrijft. Roep ze aan met een dubbele punt: `note:start()`.

Spoornummers op een gat zijn de kernelindex. Spoor 0 is het eerste spoor. Het boekvenster labelt dat spoor als 1.

Tijden zijn gehele getallen van microseconden.

## hole

Gemaakt door [`hole`](functions.md). Drie methoden.

### `track`

```lua
note:track()
```

Geeft de spoorindex als geheel getal terug.

### `start`

```lua
note:start()
```

Geeft de begintijd in microseconden terug.

### `length`

```lua
note:length()
```

Geeft de lengte in microseconden terug.

Om te verplaatsen of van grootte te veranderen, bouw een ander gat:

```lua
hole(note:track(), note:start() + 1000000, note:length())
```

Een gatenlijst uit [`book_holes`](functions.md) geeft deze objecten niet terug. `book:holes()` op het boek hieronder wel: het is een Lua-array van gatwaarden.

## holes

Gemaakt door [`holes`](functions.md) of door [`book_holes`](functions.md). Eén methode.

### `count`

```lua
notes:count()
```

Geeft het aantal gaten als geheel getal terug. Er is geen `notes[i]` en geen iterator op deze waarde.

## book

Gemaakt door [`book_read`](functions.md) of [`book_active`](functions.md), of ontvangen op een ingang `book`. Zes methoden.

### `title`

```lua
book:title()
```

Geeft de boektitel als tekenreeks terug. Een boek zonder titel geeft een lege tekenreeks terug.

### `hole_count`

```lua
book:hole_count()
```

Geeft het aantal gaten als geheel getal terug. Gebeurtenissen zitten er niet bij.

### `holes`

```lua
book:holes()
```

Geeft een Lua-array van gatwaarden terug, index 1 eerst, geordend op spoor, dan begin, dan id. `ipairs` loopt hem af. Dit is niet de holes-waarde van [`book_holes`](functions.md), die alleen `count()` heeft.

Een scriptvak kan dit vandaag aanroepen.

### `tempos`

```lua
book:tempos()
```

Geeft een Lua-array van tabellen terug, in tijdsvolgorde. `start` zijn microseconden. `crotchet` zijn microseconden per kwartnoot. Een boek zonder tempogebeurtenis geeft een lege array terug: geef het script voor dat geval een tempoparameter.

### `signatures`

```lua
book:signatures()
```

Geeft een Lua-array van tabellen terug, in tijdsvolgorde. `start` zijn microseconden. `numerator` en `denominator` zijn de maatsoort, dus 6 en 8 zijn 6/8. Een boek zonder maatsoort geeft een lege array terug.

### `scale`

```lua
book:scale()
```

Geeft de schaal van het boek terug. De schaalmethoden volgen.

## scale

Gemaakt door [`repository_scale`](functions.md), [`repository_instrument_scale`](functions.md), of `book:scale()`. Vijf methoden.

### `name`

```lua
scale:name()
```

Geeft de schaalnaam terug. [`scale_name`](functions.md) geeft dezelfde tekenreeks terug.

### `track_count`

```lua
scale:track_count()
```

Geeft het aantal sporen als geheel getal terug. Spoorindexen die bestaan lopen van `0` tot `track_count() - 1`.

### `track`

```lua
scale:track(index)
```

`index` begint bij 0. Geeft een tabel terug. `kind` is `silent`, `note`, `percussion`, `register_start` of `register_reset`. `midi` is het MIDI-nummer, of afwezig als het spoor er geen heeft. `group` is de registergroep, of afwezig. `stop` is het register, of afwezig. Een index buiten de schaal faalt met `track {index} is outside the scale`. Een negatieve index faalt met `track does not fit`.

Deze `track` is de schaalmethode. [`note:track()`](#track) is de gatmethode en geeft een geheel getal terug.

### `mm_to_time`

```lua
scale:mm_to_time(mm)
```

`mm` is een aantal millimeter. Geeft microseconden als geheel getal terug. De omzetting kapt af naar nul. Alles wat geen getal is faalt met `expected a number`.

### `time_to_mm`

```lua
scale:time_to_mm(us)
```

`us` is een geheel aantal microseconden. Geeft millimeters terug. Een waarde die geen geheel getal is faalt met `expected an integer`.

## midi

Gemaakt door [`midi_read`](functions.md) of [`midi_lyrics`](functions.md), of ontvangen op een ingang `midi`. Dezelfde waarde komt van het blok Midi-bestand lezen. Tien methoden. Geen ervan schrijft. Een scriptvak kan ze vandaag aanroepen.

`.mid`, `.midi` en `.kar` zijn één houder. KAR bewaart de woorden als tekst- en lyricgebeurtenissen. Een regel woorden kan meerdere gebeurtenissen zijn. Koppen in een soft-karaokebestand zijn tekstgebeurtenissen waarvan de tekst met `@` begint.

### `title`

```lua
song:title()
```

Geeft de eerste `@T`-regel terug, `@T` weggehaald en daarna bijgesneden. `@THello` is `Hello`. Als geen `@T`-regel tekst heeft, is het resultaat de naam van het eerste spoor. Als het bestand geen van beide heeft, is het resultaat een lege tekenreeks.

### `note_count`

```lua
song:note_count()
```

Geeft het aantal noten als geheel getal terug. Een note-on met aanslagsterkte 0 is een note-off en telt niet mee. Een note-off zonder note-on wordt genegeerd.

### `lyric_count`

```lua
song:lyric_count()
```

Geeft het aantal tekst- en lyricgebeurtenissen als geheel getal terug. Karaokekoppen zitten erbij.

### `karaoke`

```lua
song:karaoke()
```

Geeft `true` terug als het bestand een lyricgebeurtenis heeft, of een tekstgebeurtenis waarvan de tekst met `@K` begint. `@KMIDI KARAOKE FILE` is die kop. Anders `false`.

### `format`

```lua
song:format()
```

Geeft het SMF-formaat als geheel getal terug: `0` één spoor, `1` parallelle sporen, `2` opeenvolgende sporen.

### `track_count`

```lua
song:track_count()
```

Geeft het aantal SMF-sporen als geheel getal terug. Spoor 0 is het eerste spoor. Dit is niet het spooraantal van een schaal. [`scale:track_count()`](#track_count) is dat getal.

### `notes`

```lua
song:notes()
```

Geeft een Lua-array van tabellen terug, index 1 eerst, in de volgorde waarin de noten sluiten. Elke tabel heeft:

| Veld | Betekenis |
|---|---|
| `channel` | 0 tot en met 15. Kanaal 9 is slagwerk als [`midi_holes`](functions.md) de noot legt. |
| `key` | MIDI-nummer, 0 tot en met 127. |
| `name` | De nootnaam van de studio. Toets 60 is `C5`. |
| `start` | Begintijd in microseconden. |
| `length` | Lengte in microseconden. |
| `velocity` | De aanslagsterkte van de note-on, 1 tot en met 127. |
| `track` | SMF-spoorindex, vanaf 0. Dit is het spoor van de note-on. |

### `lyrics`

```lua
song:lyrics()
```

Geeft een Lua-array van tabellen terug, index 1 eerst. De volgorde is die van het bestand: spoor 0 vanaf het begin van dat spoor, dan spoor 1. [`midi_lyrics`](functions.md) vervangt index 1 door de eerste tekenreeks, dan de volgende.

| Veld | Betekenis |
|---|---|
| `start` | Tijd in microseconden. |
| `text` | De tekst van de gebeurtenis. Bytes die geen UTF-8 zijn worden in deze tekenreeks `U+FFFD`. Het bestand houdt die bytes tot de tekenreeks gewijzigd wordt. |
| `kind` | `text` of `lyric`. |
| `track` | SMF-spoorindex, vanaf 0. |

### `tempos`

```lua
song:tempos()
```

Geeft een Lua-array van tabellen terug. `start` zijn microseconden. `crotchet` zijn microseconden per kwartnoot. Twee tempogeburtenissen op dezelfde tick worden er één, en de latere gebeurtenis in het bestand wint. Een bestand zonder tempogeburtenis geeft een lege array terug. Noottijden gebruiken nog 500000 microseconden per kwartnoot tot het eerste tempo.

### `signatures`

```lua
song:signatures()
```

Geeft een Lua-array van tabellen terug. `start` zijn microseconden. `numerator` en `denominator` zijn de maatsoort, dus 4 en 4 zijn 4/4. Een noemer die de lezer niet kan bewaren wordt weggelaten.
