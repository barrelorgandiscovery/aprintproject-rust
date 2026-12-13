# Een MIDI- of KAR-bestand lezen

`.mid`, `.midi` en `.kar` zijn één soort bestand. Een KAR-bestand is een MIDI-bestand waarvan de woorden tekstgebeurtenissen zijn, getimed op de noten. `midi_read` geeft een [midi](../reference/objects.md)-waarde terug. De sandbox heeft geen `io`-bibliotheek.

Dit vak zet de noten op een instrument en opent dat boek. Noten zonder spoor worden geteld. De gattentijden zijn al microseconden.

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

`midi_holes` geeft de gaten terug en daarna de noten die niets raakten. `0` is de verschuiving in halve tonen. Kanaal 9 hoort bij slagwerk. Elk ander kanaal hoort bij een nootspoor. `window_open` kopieert de gaten. Het kopieert geen tempogeburtenissen. De tijden bevatten het tempo van het bestand al.

Een bestandspoort kan in plaats daarvan het blok Midi-bestand lezen voeden. De uitgang Gebeurtenissen van dat blok is dezelfde midi-waarde, woorden inbegrepen. Een scriptvak kan die poort nemen, de woorden wijzigen en het bestand doorgeven.

KAR-woorden zijn één gebeurtenis per lettergreep of kop. Een kop begint met `@`. `@T` is de titel. `@K` markeert een karaokebestand. Laat die regels zoals ze zijn als u de woorden vertaalt. In dit vak is `file` het bronpad en `out` het doelpad, een tekstpoort.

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

`midi_lyrics` geeft een nieuw bestand terug. Een tekenreeks die u ongewijzigd teruggeeft houdt de oorspronkelijke bytes. Een tekenreeks die u wijzigt wordt als UTF-8 geschreven. `midi_write` vervangt het pad. De noten blijven.

`song:notes()` is de array achter `note_count()`. Elke ingang heeft `channel`, `key`, `name`, `start`, `length`, `velocity` en `track`. Toets 60 heeft de naam `C5`. `song:lyrics()` is de array die `midi_lyrics` vervangt, index 1 eerst.
