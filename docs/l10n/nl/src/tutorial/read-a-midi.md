# Een MIDI- of KAR-bestand lezen

`.mid`, `.midi` en `.kar` zijn één soort bestand. Een KAR-bestand is een MIDI-bestand waarvan de woorden tekstgebeurtenissen zijn, getimed op de noten. `midi_read` geeft een [midi](../reference/objects.md)-waarde terug. De sandbox heeft geen `io`-bibliotheek.

Een script maakt van dat bestand een boek in drie aanroepen. `midi_read` opent het bestand. `midi_holes` legt elke noot op een spoor van de schaal van een instrument en geeft gaten terug. `window_open` vraagt de host een boek te openen uit die gaten. Een scriptvak kan alle drie vandaag aanroepen.

## Het bestand lezen

Een bestandspoort komt aan als een padtekenreeks. `midi_read` opent dat pad. De extensie wordt niet gecontroleerd.

```lua
local song = midi_read(inputs.file)
```

`song:title()` is de eerste `@T`-regel, `@T` weggehaald en daarna bijgesneden. Als geen `@T`-regel tekst heeft, is het resultaat de naam van het eerste spoor. Als het bestand geen van beide heeft, is het resultaat een lege tekenreeks. `song:note_count()` is het aantal noten. `song:notes()` is die lijst, index 1 eerst, in de volgorde waarin de noten sluiten. Elke ingang heeft `channel`, `key`, `name`, `start`, `length`, `velocity` en `track`. Toets 60 heeft de naam `C5`. `channel` is 0 tot en met 15. `track` is hier het SMF-spoor van de note-on, vanaf 0. Een schaalspoor is een ander getal, dat `midi_holes` daarna kiest.

`start` en `length` zijn microseconden. De tempokaart van het bestand is al toegepast. Een bestand zonder tempogeburtenis gebruikt 500000 microseconden per kwartnoot, dus 120 kwartnoten per minuut. `song:tempos()` en `song:signatures()` zijn die gebeurtenissen. Een note-on met velocity 0 is een note-off en telt niet mee. Een note-off zonder note-on wordt genegeerd.

Een pad dat niet opent faalt met `Could not read {path}: …`. Een bestand dat geen MIDI is faalt met de melding van de lezer. `SMPTE MIDI timing is not supported`, `midi pulses per quarter is 0` en `midi tempo is 0` zijn drie van die meldingen.

Dezelfde midi-waarde komt aan op een ingang `midi`. De uitgang Gebeurtenissen van Midi-bestand lezen is die waarde, woorden inbegrepen. Als die poort verbonden is, gebruik de ingang in plaats van `midi_read`.

## De noten op een schaal leggen

Een gat is een spoor, een begin en een lengte. Het spoor is een index op de schaal van het instrument. `repository_instrument_scale` laadt die schaal op de naam van het instrument. De namen zijn `repository_instruments()`. `midi_holes` kiest een spoor voor elke noot.

```lua
local scale = repository_instrument_scale(inputs.instrument)
local punched, missed = midi_holes(song, scale, 0)
```

Het derde argument is een geheel getal dat bij elke toets wordt opgeteld voordat een spoor wordt gekozen. `0` laat de toets zoals hij is. `2` legt elke noot twee halve tonen hoger. Een getal buiten het 32-bits bereik faalt met `semitones do not fit`.

Kanaal 9 hoort bij een slagwerkspoor waarvan het MIDI-nummer de verschoven toets is. Elk ander kanaal hoort bij een nootspoor met dat MIDI-nummer. Het eerste spoor dat past wint. Registersporen en stille sporen blijven leeg.

`punched` is een [holes](../reference/objects.md)-waarde. `punched:count()` is hoeveel noten een spoor vonden. De gattentijden zijn de noottijden. `missed` is een Lua-array van de noten die geen spoor raakten. Hij kan leeg zijn. Elke ingang heeft `key`, `start` en `length`. `key` is het getal na de verschuiving als dat getal nog 0 tot en met 127 is. Als de verschuiving dat bereik verlaat, is `key` het oorspronkelijke getal.

Houd beide teruggegeven waarden. Een tabelveld houdt alleen `punched`. Een onbekende instrumentnaam faalt met `instrument {name} not found`.

## Het boek openen

`window_open` vraagt de host een boek op dat instrument te openen en kopieert de gaten. Dit vak is de hele omzetting. `file` is het MIDI- of KAR-pad. `instrument` is de instrumentnaam.

```lua
function label()
    return "Import MIDI"
end

function ports()
    return {
        { name = "file", direction = "in", type = "file", optional = false },
        { name = "instrument", direction = "in", type = "text", optional = false },
    }
end

function run(inputs)
    local song = midi_read(inputs.file)
    local scale = repository_instrument_scale(inputs.instrument)
    local punched, missed = midi_holes(song, scale, 0)
    print(song:title(), punched:count(), #missed)
    window_open(punched, inputs.instrument)
    return {}
end
```

De host bouwt een nieuw boek op de schaal van het instrument. Een spoor buiten die schaal wordt overgeslagen. De titel is leeg. Tempogeburtenissen, maatsoortgebeurtenissen en woorden blijven op de midi-waarde. De gattentijden bevatten het tempo al, dus de duren op het boek zijn de uitvoering. Een lege holes-waarde opent geen venster. Een lege instrumentnaam faalt met `no instrument selected`.

De aanroep geeft niets terug. In de studio toont de host een venster. Dat venster opslaan is het opslaan van de studio: geen scriptaanroep schrijft een `.book`-pad. In de zelfstandige editor bewaart de host het boek en de console meldt dat er geen venster hangt.

U kunt `punched` ook teruggeven op een uitgang `holes`. Het blok dat een boek opent aanvaardt gaten en opent het boek vanuit de graaf. [Waarden maken](../reference/creation.md) is de lijst van aanroepen die een midi-waarde, een gatenlijst of een boek maken.

## Woorden in een KAR-bestand

De paragraaf hierboven bouwt gaten. Woorden zijn een aparte doorgang, en ze blijven in een MIDI-bestand. KAR-woorden zijn één gebeurtenis per lettergreep of kop. Een kop begint met `@`. `@T` is de titel. `@K` markeert een karaokebestand. Laat die regels zoals ze zijn als u de woorden vertaalt. In dit vak is `file` het bronpad en `out` het doelpad, een tekstpoort.

```lua
function run(inputs)
    local song = midi_read(inputs.file)
    local lines = {}
    for i, line in ipairs(song:lyrics()) do
        if line.text:sub(1, 1) == "@" then
            lines[i] = line.text
        else
            lines[i] = line.text:upper()
        end
    end
    midi_write(midi_lyrics(song, lines), inputs.out)
    return {}
end
```

`midi_lyrics` geeft een nieuw bestand terug. Een tekenreeks die u ongewijzigd teruggeeft houdt de oorspronkelijke bytes. Een tekenreeks die u wijzigt wordt als UTF-8 geschreven. `midi_write` vervangt het pad. De noten blijven. `song:lyrics()` is de array die `midi_lyrics` vervangt, index 1 eerst.
