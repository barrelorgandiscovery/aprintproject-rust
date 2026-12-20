# Functies

Deze namen zijn globaal in elke scripttoestand. Het zijn de enige toepassingsdiensten die een script kan aanroepen. Er een toevoegen is een wijziging in `script.rs`, daarna een kop op deze pagina. Een dienst die de open sessie gebruikt is ook een methode op `PipelineHost`. `midi_read` en `midi_write` blijven in de pijplijn, bij het MIDI-bestandsblok.

Argumenten zijn positioneel. Een verkeerd type laat het script falen. Het boek blijft ongewijzigd omdat een scriptvak het open boek niet bewerkt, en een boekscript zijn resultaat pas toepast nadat `run` terugkeert.

## `repository_scales`

```lua
repository_scales()
```

Geeft een Lua-array van schaalnamen terug, index 1 eerst. De namen zijn de schalen die de host gebruikt: de momentopname van de studio, of de voorraadmap die aan de zelfstandige modelbewerker is gegeven. Een lege bron geeft een lege array terug, waarin `ipairs` niet binnenkomt.

## `repository_scale`

```lua
repository_scale(name)
```

`name` is een tekenreeks. Geeft die [schaal](objects.md) terug. De fout is `scale {name} not found`.

## `repository_instruments`

```lua
repository_instruments()
```

Geeft een Lua-array van instrumentnamen terug, index 1 eerst. Een bundel die de voorraad niet kon lezen ontbreekt.

## `repository_instrument_scale`

```lua
repository_instrument_scale(name)
```

`name` is een tekenreeks. Geeft de [schaal](objects.md) terug die op dat instrument staat. De fout is `instrument {name} not found`.

## `book_read`

```lua
book_read(path)
```

`path` is een tekenreeks. Geeft het [boek](objects.md) terug dat uit dat bestand is gelezen. Dit is de manier om een boek te lezen. Er is geen `io`-bibliotheek. Een pad dat niet gelezen kan worden, of een bestand dat geen boek is, laat het script falen met de melding van de lezer.

## `book_active`

```lua
book_active()
```

Geeft het boek terug dat in de studio open is. De fout is `no active book`. De losse modelbewerker heeft geen studioboek, deze aanroep faalt daar dus, tenzij een host er een gekregen heeft. De waarde is een kopie. Latere bewerkingen in het venster zijn in deze waarde niet zichtbaar.

## `book_holes`

```lua
book_holes(book)
```

`book` is een boekwaarde. Geeft een [holes](objects.md)-waarde terug die een kopie van elk gat houdt, geordend op spoor, dan begin, dan id. De holes-waarde biedt `count()`. Zij biedt de afzonderlijke gaten niet. `book:holes()` geeft die gaten als een Lua-array terug.

## `scale_name`

```lua
scale_name(scale)
```

`scale` is een schaalwaarde. Geeft zijn naam als tekenreeks terug. `scale:name()` is dezelfde tekst.

## `hole`

```lua
hole(track, start, length)
```

Maakt één [gat](objects.md). Alle drie de argumenten zijn gehele getallen.

| Argument | Betekenis |
|---|---|
| `track` | Spoorindex vanaf 0. Moet in een tekenloos 16-bits getal passen. Anders is de fout `track does not fit`. |
| `start` | Begintijd in microseconden. Mag negatief zijn. |
| `length` | Lengte in microseconden. |

Het gat is een nieuwe waarde. `hole` opnieuw aanroepen met andere getallen is de manier om een begin of een lengte te wijzigen. Er is geen setter.

## `holes`

```lua
holes({ hole, ... })
```

Het argument is een Lua-array van gatwaarden, index 1 eerst. Geeft een [holes](objects.md)-waarde terug die de graaf op een poort `holes` kan dragen en die `window_open` aanvaardt. Benoemde sleutels worden genegeerd. Een element dat geen gat is laat de aanroep falen.

Een uitgangspoort van type `holes` aanvaardt deze array ook rechtstreeks, zonder hem in `holes` te wikkelen.

## `holes_merge`

```lua
holes_merge(notes)
```

`notes` is een holes-waarde of een Lua-array van gaten. Geeft een [holes](objects.md)-waarde terug. Op elk spoor worden gaten die overlappen of elkaar raken één gat van het vroegste begin tot het laatste einde. Andere sporen blijven apart. Het open boek is ongewijzigd. Een boekscript past de lijst toe door hem als `replace_holes` terug te geven. Een waarde die geen van beide vormen is faalt met `returned value is not holes`.

Een scriptvak kan dit vandaag aanroepen.

## `window_open`

```lua
window_open(value, instrument)
```

Vraagt de host een boek te openen op `instrument`.

| Argument | Betekenis |
|---|---|
| `value` | Een boek, een holes-waarde, of een Lua-array van gaten. |
| `instrument` | De instrumentnaam. Een lege naam faalt met `no instrument selected`. Een onbekende naam faalt met `instrument {name} not found`. |

De host bouwt een nieuw boek op de schaal van dat instrument en kopieert de gaten waarvan het spoor op de schaal bestaat. Een spoor buiten de schaal wordt overgeslagen. De titel is leeg. Gebeurtenissen worden niet gekopieerd.

Een lege holes-waarde opent geen venster. Een boek is niet leeg alleen omdat het geen gaten heeft. De host vraagt toch om dat boek te openen.

Het script kiest het venster niet. In de studio toont de host er een. In de losse bewerker bewaart de host het boek en de console meldt dat er geen venster hangt.

## `midi_read`

```lua
midi_read(path)
```

`path` is een tekenreeks. Geeft het [midi](objects.md)-bestand op dat pad terug. `.mid`, `.midi` en `.kar` zijn dezelfde houder. De extensie wordt niet gecontroleerd. Dit is de manier om een MIDI- of KAR-bestand te lezen. Er is geen `io`-bibliotheek.

Een pad dat niet opent faalt met `Could not read {path}: …`. Een bestand dat geen MIDI is faalt met de melding van de lezer. `SMPTE MIDI timing is not supported`, `midi pulses per quarter is 0` en `midi tempo is 0` zijn drie van die meldingen.

Een scriptvak kan dit vandaag aanroepen.

## `midi_holes`

```lua
local punched, missed = midi_holes(song, scale, semitones)
```

Legt de noten van het bestand op `scale` en geeft twee waarden terug. In een lijst die één waarde houdt, zoals een tabelveld, blijft alleen `punched`.

| Argument | Betekenis |
|---|---|
| `song` | Een midi-waarde. |
| `scale` | Een schaalwaarde. |
| `semitones` | Een geheel getal dat bij elke toets wordt opgeteld voordat een spoor wordt gekozen. `0` laat de toets zoals hij is. Een getal buiten 32 bits faalt met `semitones do not fit`. |

`punched` is een [holes](objects.md)-waarde. De tijden zijn de noottijden in microseconden. De tempokaart van het bestand is al toegepast. Een bestand zonder tempogeburtenis gebruikt 500000 microseconden per kwartnoot, dat is 120 kwartnoten per minuut. Kanaal 9 hoort bij een slagwerkspoor. Elk ander kanaal hoort bij een nootspoor. Het eerste passende spoor wint.

`missed` is een Lua-array van de noten die geen spoor raakten. Hij mag leeg zijn. Elke ingang heeft `key`, `start` en `length`. `key` is het getal na de verschuiving als dat getal nog 0 tot en met 127 is. Als de verschuiving dat bereik verlaat, is `key` het oorspronkelijke getal.

`window_open` aanvaardt `punched`. De gattentijden zijn de uitvoering. Tempo- en maatsoortgebeurtenissen worden niet op het boek gekopieerd.

Een scriptvak kan dit vandaag aanroepen.

## `midi_lyrics`

```lua
midi_lyrics(song, texts)
```

Geeft een nieuwe [midi](objects.md)-waarde terug. `texts` is een Lua-array van tekenreeksen, index 1 eerst, één tekenreeks per tekst in `song:lyrics()`. Een andere lengte faalt met `lyric list has {n} lines and the file has {m}`. Een element dat geen tekenreeks is laat de aanroep falen.

Een tekenreeks gelijk aan de huidige tekst laat de oorspronkelijke bytes van die gebeurtenis, ook bytes die geen UTF-8 zijn. Een andere tekenreeks vervangt die gebeurtenis en wordt als UTF-8 geschreven. Noten, tempo en elke andere gebeurtenis blijven. `title()` volgt de eerste `@T`-regel als er een blijft.

Een scriptvak kan dit vandaag aanroepen.

## `midi_write`

```lua
midi_write(song, path)
```

Schrijft `song` naar `path`. Een bestand waarvan de teksten niet gewijzigd zijn, zijn dezelfde bytes die gelezen werden. Een gewijzigde tekst wordt geschreven met de rest van het bestand eromheen. Een bestaand bestand op `path` wordt vervangen. Een pad dat niet geschreven kan worden faalt met `Could not write {path}: …`.

Een scriptvak kan dit vandaag aanroepen.

## `print`

```lua
print(...)
```

Tijdens `run` wordt elke aanroep één consoleregel. Argumenten worden tekst en met een tab verbonden. `nil` is de tekst `nil`. Een gat of een boek is de standaardtekst van Lua voor die userdata, geen dump van zijn velden. Druk de methoden af die u nodig hebt: `note:start()`, `book:title()`.

Tijdens `label` en `ports` wordt `print` weggegooid. Een boekscript volgt dezelfde splitsing: `print` tijdens `title` en `parameters` wordt weggegooid, en `print` tijdens `run` blijft.
