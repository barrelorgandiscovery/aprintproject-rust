# Gaten maken

Een gat is drie gehele getallen. Het spoor is de kernelindex: `0` is het eerste spoor. De tooltip van het boekvenster toont dat spoor als 1. Begin en lengte zijn microseconden. Een lengte van `1000000` is één seconde.

```lua
local note = hole(0, 0, 500000)
print(note:track(), note:start(), note:length())
```

`hole` geeft één gat terug. `holes` verzamelt een array ervan tot een holes-waarde die de graaf kan dragen. De array begint bij index 1. Een element dat geen gatwaarde is, is een fout.

```lua
function label()
    return "Four notes"
end

function ports()
    return {
        { name = "instrument", direction = "in", type = "text", optional = false },
        { name = "out", direction = "out", type = "holes", optional = false },
    }
end

function run(inputs)
    local made = {}
    for i = 1, 4 do
        local start = (i - 1) * 500000
        made[i] = hole(0, start, 400000)
    end
    local notes = holes(made)
    print("built", notes:count())
    window_open(notes, inputs.instrument)
    return { out = notes }
end
```

`window_open` vraagt de host een boek op dat instrument te tonen. De studio opent een venster. Een losse bewerker houdt het boek, en de console zegt dat er geen venster hangt. Het nieuwe boek gebruikt de schaal van het instrument. Gaten waarvan het spoor buiten die schaal valt, vallen weg. Gebeurtenissen en de titel worden niet gekopieerd, omdat de waarde die u meegaf alleen gaten is.

Een lege instrumentnaam faalt met `no instrument selected`. Een onbekende naam faalt met `instrument {name} not found`. Een lege holes-waarde opent geen venster.

U kunt `window_open` ook een boek meegeven. De host bouwt toch een nieuw boek uit de gaten van dat boek en de schaal van het genoemde instrument.

```lua
window_open(book_read(inputs.file), inputs.instrument)
```

Een teruggegeven uitgang van type `holes` aanvaardt de holes-waarde of een array van gatwaarden:

```lua
return { out = { hole(0, 0, 1000), hole(1, 0, 1000) } }
```

Er is geen `Book.new` en geen `Scale.new`. [Waarden maken](../reference/creation.md) somt de enige aanroepen op die elk object maken. Een ontvangen gat is alleen-lezen: bouw met `hole` een ander als het begin of de lengte moet verschillen.
