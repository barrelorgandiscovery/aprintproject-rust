# Boekconsole

Het scriptpaneel voert `scripts/*.lua` uit de instrumentenvoorraad uit. Deze pagina is dat contract. `book:holes()`, `book:scale()`, de schaalmethoden en `holes_merge` zijn geregistreerd, een scriptvak kan ze dus aanroepen. `title()`, `parameters()`, `selection`, `instrument` en de terugkeersleutels `replace_holes` en `replace_selection` horen bij deze console. Een scriptvak ontvangt ze niet. De handleiding [Een boek omvormen](../tutorial/transform.md) toont een vak dat u nu kunt uitvoeren en het bestand dat de console zal uitvoeren.

De functies en methoden in [Functies](functions.md) en [Objecten](objects.md) blijven beschikbaar. Deze pagina is wat de console toevoegt.

## Start

Een nieuwe toestand wordt gebouwd voor `title()`, voor `parameters()`, en opnieuw voor `run()`.

| Functie | Verplicht | Resultaat |
|---|---|---|
| [`title`](#title) | nee | Kop. Ontbreekt hij of is hij leeg, dan geldt de bestandsnaam zonder `.lua`. |
| [`parameters`](#parameters) | nee | Array van parametertabellen. Ontbreekt hij, dan zijn er geen velden. |
| `run(book, parameters)` | ja | Een resultaattabel, of niets als het script alleen afdrukt of alleen `window_open` aanroept. |

## `title`

```lua
function title()
    return "Shift holes"
end
```

Optioneel. De tekenreeks is de kop van het open script. Een ontbrekende functie, of een lege tekenreeks, gebruikt de bestandsnaam zonder `.lua`.

## `parameters`

```lua
function parameters()
    return {
        { name = "shift_us", label = "Shift", type = "integer", default = 1000000 },
    }
end
```

Optioneel. Geeft de velden terug die het paneel toont. Een ontbrekende functie betekent dat het paneel geen velden toont. De terugkeerwaarde is een Lua-array. Index 1 is het eerste veld. Een tabel van benoemde sleutels levert geen velden.

`run` wordt altijd aangeroepen als `run(book, parameters)`. Een functie geschreven als `function run(book)` draait toch. `parameters` is een lege tabel als het script er geen verklaart.

### Parametertabel

| Veld | Betekenis |
|---|---|
| `name` | Sleutel in de tabel `parameters`. |
| `type` | `integer`, `decimal`, `text`, `bool` of `instrument`. |
| `default` | Startwaarde. |
| `label` | Bijschrift van het veld. Standaard `name`. |

`parameters()` geeft een Lua-array terug. Index 1 is het eerste veld.

`instrument` is een naam gekozen uit de voorraad. Een onbekende standaard wordt leeg getoond. Uitvoeren met dat veld nog leeg faalt vóór `run`.

Als de verklaarde velden veranderen, bouwt de eerste Uitvoeren ze opnieuw en raakt het boek niet aan. De volgende Uitvoeren gebruikt de velden.

## Namen die voor `run` gezet zijn

| Naam | Waarde |
|---|---|
| `book` | Het open boek. Dezelfde waarde als het eerste argument. |
| `parameters` | De veldwaarden. Dezelfde tabel als het tweede argument. |
| `selection` | Lua-array van de geselecteerde gaten, geordend op spoor, dan begin. Leeg als niets geselecteerd is. |
| `instrument` | De instrumentnaam die aan dit venster gebonden is, of `nil`. |

Een scriptvak ziet `selection` en `instrument` niet.

## Methoden op het boek en de schaal

Ze zitten op de wikkels uit [Objecten](objects.md). Ze lezen alleen. Een scriptvak kan ze aanroepen.

### `holes`

```lua
book:holes()
```

Geeft een Lua-array van gatwaarden terug, index 1 eerst, geordend op spoor, dan begin, dan id. Dit is de lijst die een omvorming met `ipairs` afloopt. Het is niet de holes-waarde van `book_holes`, die alleen `count()` heeft.

### `scale`

```lua
book:scale()
```

Geeft de schaal van het boek terug. De al gebonden schaalmethoden, en de twee hieronder, gelden ervoor.

### `track`

```lua
scale:track(index)
```

`index` is de kernelspoorindex, vanaf 0. Geeft een tabel terug.

| Veld | Waarde |
|---|---|
| `kind` | `silent`, `note`, `percussion`, `register_start` of `register_reset` |
| `midi` | MIDI-nummer, of `nil` als het spoor er geen heeft |
| `group` | Registergroep, of `nil` |
| `stop` | Register, of `nil` |

Een index buiten de schaal laat de aanroep falen.

### `mm_to_time`

```lua
scale:mm_to_time(mm)
```

`mm` is een aantal millimeter. Geeft microseconden als geheel getal terug. De omzetting kapt af naar nul.

### `time_to_mm`

```lua
scale:time_to_mm(us)
```

`us` zijn microseconden. Geeft millimeters terug.

`note:track()`, `note:start()` en `note:length()` zijn de al gebonden gatmethoden. `book:holes()` maakt ze bereikbaar voor gaten die al bestaan.

## `holes_merge`

```lua
holes_merge(book:holes())
```

Aanvaardt een holes-waarde of een Lua-array van gaten. Geeft een holes-waarde terug. Op elk spoor worden gaten die overlappen of elkaar raken één gat van het vroegste begin tot het laatste einde. Andere sporen blijven apart. Het open boek is ongewijzigd tot het script die waarde als `replace_holes` teruggeeft.

## Terugkeersleutels

De tabel heeft hoogstens één van deze sleutels. Een tweede sleutel is een fout. Geen tabel, of een lege tabel, laat het boek ongewijzigd. `print` blijft in beide gevallen.

## `replace_holes`

Een Lua-array van gaten, of een holes-waarde. Vervangt elk gat. Gebeurtenissen, de titel en de metadata blijven. De selectie wordt leeggemaakt. Eén stap ongedaan maken.

## `replace_selection`

Een Lua-array van gaten, of een holes-waarde. Verwijdert de gaten die aan het begin van de uitvoering geselecteerd waren en voegt deze toe. Andere gaten blijven. De nieuwe gaten worden de selectie. Eén stap ongedaan maken. Een lege selectie is een fout en het boek blijft ongewijzigd.

Elk gat wordt gecontroleerd voordat er iets bewerkt wordt. Een spoor buiten de schaal van het boek, of een lengte onder 1 microseconde, wijst het hele resultaat af. Het begin mag negatief zijn.

`window_open(holes, instrument)` vraagt nog steeds om een nieuw boek. Het venster dat het script uitvoerde blijft zoals het was, tenzij het script ook een vervanging teruggaf. Een mislukte uitvoering gooit `window_open`-aanroepen uit die uitvoering weg. De meldingen, en wat een scriptvak met dezelfde mislukking doet, staan in [Fouten](../tutorial/errors.md).

## Bestanden

`scripts/*.lua` in de voorraad die de instrumentenbundels houdt. Opslaan maakt de map. De naam is de bestandsstam: letters, cijfers, spaties en koppeltekens. Een naam die `scripts/` verlaat wordt geweigerd.

De productregels voor het paneel, de stap ongedaan maken en de drie voorbeeldbestanden staan in `specs/07-book-scripts.md`.
