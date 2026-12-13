# Fouten

Een aanroep die zijn werk niet kan doen werpt op. Hij geeft niet `nil` plus een melding terug. `error("...")` werpt op dezelfde manier op. De console en het dialoog tonen één tekenreeks. Wat die tekenreeks met het boek, de graaf en `print` doet hangt af van of u hem vangt, en welke functie draaide.

## De vorm van de melding

Drie vormen komen voor.

Een zin van de engine, zonder stapel. `ports()`, `parameters()` en de controle van een terugkeerwaarde gebruiken deze vorm. `output count was not returned` is er een.

`runtime error:` gevolgd door de zin, dan `stack traceback:`. Een weigering van de host is de zin alleen:

```text
runtime error: no active book
stack traceback:
	[C]: in function 'book_active'
	[string "script"]:1: in function 'run'
```

`error("nope")` en een Lua-fout voegen de chunk en de regel toe: `runtime error: [string "script"]:1: nope`. De chunknaam is `script` voor elk script.

Een omzettingsfout, met een stapel en zonder het voorvoegsel `runtime error:`. `bad argument #1: error converting Lua string to i64 (expected number or string coercible to number)`. Een waarde van de verkeerde soort noemt de wikkel: `LuaHole` is een gat, `LuaBook` is een boek, `LuaScale` is een schaal. `error converting Lua string to userdata (expected userdata of type 'LuaHole')` betekent dat `holes` een tekenreeks kreeg.

`pcall` vangt alle drie. Het eerste resultaat is `false`. Het tweede is die hele tekenreeks, stapel inbegrepen. Zoek daarin de zin. De tekst is langer dan `no active book` alleen.

## Er een vangen

Vang een mislukking waar u overheen kunt: een ontbrekend bestand, een studio zonder open boek, een schaalnaam die niet in de voorraad staat. Laat een mislukking ongevangen als het vak moet stoppen. De console toont dan de oorspronkelijke melding, op de regel die opwierp.

```lua
function ports()
    return {
        { name = "file", direction = "in", type = "file", optional = true },
        { name = "count", direction = "out", type = "integer", optional = true },
    }
end

function run(inputs)
    if inputs.file == nil or inputs.file == "" then
        print("no file")
        return {}
    end
    local ok, book = pcall(book_read, inputs.file)
    if not ok then
        print(book)
        return {}
    end
    return { count = book:hole_count() }
end
```

`count` is optioneel, dus `{}` is een geldige terugkeer. Een verplichte uitgang die u weglaat laat het vak nog falen, met `output count was not returned`, nadat u het lezen gevangen hebt. Vangen houdt deze `run` in leven. De poorten blijven van kracht.

Een ontbrekende ingang is `nil` tot u hem gebruikt. `book:title()` op `nil` is `attempt to index a nil value`. Test op `nil` vóór de aanroep, zoals in [Een scriptvak](script-box.md).

Methoden nemen een dubbele punt. `book.hole_count()` faalt met `bad argument self to LuaBook.hole_count`, omdat het boek niet als `self` is meegegeven.

`window_open` vraagt de host als de aanroep terugkeert. Een latere fout, gevangen of niet, neemt dat verzoek niet terug.

`error("count must be at least 1")` stopt de uitvoering met uw zin. `error` aanroepen op een tekenreeks die u al met `pcall` gevangen hebt wikkelt hem een tweede keer, de console toont dus uw nieuwe regel en daaronder de oorspronkelijke tekst.

`string`, `pcall` en `error` staan in de [sandbox](../reference/sandbox.md). Een ontbrekend bestand is de melding van `book_read`.

## Een scriptvak

| Functie | Wanneer zij opwerpt |
|---|---|
| `label()` | De titel wordt „Scriptvak”. Het vak kan nog draaien. |
| De chunk, of `ports()` | Toepassen houdt de bron en toont deze melding. Afspelen start de graaf niet. De console zegt `Step {title} is not configured`. De zin uit `ports()` blijft op het dialoog. |
| `run()` | De uitvoeringsconsole toont de melding en de graaf stopt. Latere vakken draaien niet. Vakken die al klaar zijn blijven klaar, ook een venster dat zij openden. Dit vak levert geen uitgangen. `print`-regels van deze aanroep vallen weg. Het studioboek blijft zoals het was: een scriptvak bewerkt het niet. |

Stoppen in de modelbewerker wordt tussen vakken gecontroleerd. Een `run` die begonnen is draait tot hij terugkeert of opwerpt. Een scriptvak heeft geen tijdgrens. Een vak waar niets naartoe leidt wordt overgeslagen, en dat overslaan is geen fout. Beide staan in [Poorten en uitvoering](../reference/ports.md) en [Sandbox](../reference/sandbox.md).

Een vak zonder uitgangen mag niets teruggeven. Een vak met uitgangen moet een tabel teruggeven. Die controles lopen nadat `run` terugkeert, en zij stoppen de graaf zoals een Lua-fout.

## Een boekscript

De sessie schrijft gaten alleen als `run` een resultaat teruggeeft dat zij aanvaardt. Een fout, een afgewezen resultaat of een ontbrekende `run` laat het boek zoals het was. Elk teruggegeven gat wordt gecontroleerd voordat enig gat geschreven wordt, een verkeerd spoor of een korte lengte wijst dus de hele lijst af. `print` van een mislukte aanroep valt met de fout weg. `print` van een aanroep die terugkeert blijft, ook als de terugkeer niets wijzigt.

Niets teruggeven, of `{}`, is succes en wijzigt niets. Een getal of een tekenreeks teruggeven is `run must return a table`.

Een `title()` die opwerpt wordt een lege titel. De controle slaagt toch, en een lege titel gebruikt de bestandsnaam. Een `parameters()` die opwerpt laat de controle falen, het script draait dus niet.

De [boekconsole](../reference/book-console.md) gooit `window_open`-verzoeken van een mislukte uitvoering weg. Een scriptvak houdt een verzoek dat al terugkeerde. De grens van vijf seconden en Stoppen binnen een boekscript zijn vastgelegd en vandaag niet actief in de engine.

`replace_selection` teruggeven als niets geselecteerd was slaagt vandaag in de engine. Het contract van de boekconsole behandelt dat geval als een fout en laat het boek ongewijzigd.

## Meldingen

De zin in het midden van de tekenreeks is het deel dat de moeite van het herkennen waard is. De wikkel en de stapel veranderen met de vorm hierboven.

### Een scriptvak laden

| Melding | Oorzaak |
|---|---|
| `the script is empty` | De bron is leeg. |
| `syntax error: [string "script"]:…` | De chunk compileerde niet. Het regelnummer staat in de melding. |
| `the script does not define ports()` | Geen `ports`. |
| `port is missing name` | Dezelfde vorm voor `direction` en `type`. |
| `unknown port direction …` | De richting is noch `in` noch `out`. |
| `unknown port type on {name}` | Het type is geen [poorttype](../reference/types.md). |

### Een boekscript laden

| Melding | Oorzaak |
|---|---|
| `the script is empty` | De bron is leeg. |
| `syntax error: [string "script"]:…` | De chunk compileerde niet. |
| `the script does not define run()` | Geen `run`. |
| `a parameter is missing name` | Een parametertabel heeft geen `name`. |
| `unknown parameter type …` | Het type is niet `integer`, `decimal`, `text`, `bool` of `instrument`. |
| `a bool parameter default must be true or false` | De standaard is een andere waarde. |
| `a text parameter default must be a string` | Een standaard `text` of `instrument` is geen tekenreeks. Een getal wordt aanvaard en als tekst bewaard. |
| `runtime error: expected an integer` | Een standaard `integer` is geen geheel getal. Geen stapel: de standaard wordt gecontroleerd nadat `parameters()` terugkeert. |
| `runtime error: expected a number` | Een standaard `decimal` is geen getal. Hetzelfde moment. |

### Aanroepen

Deze worden binnen de aanroep opgeworpen, de tekenreeks heeft dus een stapel.

| Zin | Aanroep |
|---|---|
| `no active book` | `book_active()` zonder studioboek. Dat is het gewone geval in de losse modelbewerker. |
| `scale {name} not found` | `repository_scale`. |
| `instrument {name} not found` | `repository_instrument_scale`, en `window_open` met een naam die de voorraad niet heeft. |
| `no instrument selected` | `window_open` met een lege instrumentnaam. |
| `Could not read {path}: …` | `book_read` of `midi_read` kon het pad niet openen. De systeemtekst volgt de dubbele punt. |
| `Could not write {path}: …` | `midi_write` kon het pad niet schrijven. |
| `SMPTE MIDI timing is not supported` | `midi_read`. Het bestand gebruikt SMPTE-tijd. |
| `midi pulses per quarter is 0` | `midi_read`. |
| `midi tempo is 0` | `midi_read`. |
| `semitones do not fit` | `midi_holes`. De verschuiving past niet in een 32-bits geheel getal. |
| `lyric list has {n} lines and the file has {m}` | `midi_lyrics`. De arraylengte is niet `lyric_count()`. |
| `track does not fit` | `hole`: het spoor is negatief of past niet in een tekenloos 16-bits getal. |
| `window_open expects a book or holes` | Het eerste argument is geen van beide. |
| `track {index} is outside the scale` | `scale:track`. De index begint bij 0. |
| `expected a number` | `scale:mm_to_time`. |
| `expected an integer` | `scale:time_to_mm`. Een geheel getal geschreven als drijvend getal wordt aanvaard. `1.5` niet. |

Een bestand dat opent en geen boek is faalt met de zin van de lezer, nog steeds onder `runtime error:`. Twee ervan zijn `root element is not virtualBook` en `book is missing scale`.

`repository_scales()` en `repository_instruments()` geven een lege array terug als de host niets heeft. Dat is geen fout.

`window_open` slaat een gat over waarvan het spoor buiten de schaal van het instrument valt. Een lege holes-waarde opent geen venster. Geen van beide gevallen werpt op.

`book:holes()`, `book:scale()`, `scale:track`, `scale:mm_to_time` en `scale:time_to_mm` zitten op waarden die een scriptvak al vasthoudt, die spoor- en getalfouten kunnen dus in een scriptvak voorkomen zoals in een boekscript.

Een verkeerd argumenttype is een omzettingsfout. `hole` wil drie getallen. `holes` wil een Lua-array van gatwaarden. `book_holes` wil een boek. `scale_name` wil een schaal. `midi_holes` wil een midi-waarde, een schaal en een geheel getal. De userdatanaam in de melding is `LuaHole`, `LuaBook`, `LuaScale` of `LuaMidi`.

### Wat een scriptvak teruggeeft

Gecontroleerd nadat `run` terugkeert. Geen stapel. De graaf stopt zoals bij een Lua-fout.

| Melding | Oorzaak |
|---|---|
| `run must return a table of output names` | Het vak heeft uitgangen, en `run` gaf iets anders terug dan een tabel, ook niets. |
| `output {name} was not returned` | Een verplichte uitgang ontbreekt of is `nil`. Een optionele uitgang mag ontbreken. |
| `returned value is not {type}` | De waarde past niet bij de poort. `{type}` is `text`, `integer`, `decimal`, `bool`, `file`, `scale`, `book`, `holes`, `midi` of `book_or_holes`. Een drijvend getal is geen geheel getal. Een geheel getal is een geldig decimaal. `1` en `0` zijn geen booleans. Een uitgang `midi` wil de waarde van `midi_read`, `midi_lyrics` of een ingang `midi`. |

Een vak zonder uitgangen negeert wat `run` teruggeeft. Een `run` die opwerpt faalt toch.

### Wat een boekscript teruggeeft

Gecontroleerd nadat `run` terugkeert. Geen stapel. Het boek blijft ongewijzigd.

| Melding | Oorzaak |
|---|---|
| `run must return a table` | De terugkeer is geen tabel en geen `nil`. |
| `run returned both replace_holes and replace_selection` | De tabel heeft beide sleutels. Eén sleutel is de bewerking. |
| `returned value is not holes` | De waarde is geen holes-waarde en geen array van gaten. |
| `track {n} is outside the scale` | Het spoor van één gat ligt niet op dit boek. De hele lijst wordt afgewezen. |
| `a hole length must be at least 1 microsecond` | Een lengte is 0 of negatief. Het begin mag negatief zijn. `hole` zelf aanvaardt een korte lengte; deze controle wijst haar af. |

`hole` met een spoor van `70000` of `-1` bereikt die tabel nooit. Het werpt eerst `track does not fit` op.
