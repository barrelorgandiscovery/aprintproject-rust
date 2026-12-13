# Een boek omvormen

Een omvorming leest gaten en schrijft andere gaten. Een scriptvak kan ze lezen met `book:holes()` en een nieuwe lijst bouwen. Die lijst terugschrijven op het open boek is de boekconsole: de terugkeersleutels hieronder past een scriptvak niet toe.

## Wat een scriptvak nu kan

Bouw een nieuwe lijst uit getallen die u al hebt, en geef die door. Dit vak maakt van een aantal en een tussenruimte een rij gaten op spoor 0. Het kijkt niet naar een bestaand boek.

```lua
function label()
    return "Row of holes"
end

function ports()
    return {
        { name = "count", direction = "in", type = "integer", optional = false },
        { name = "gap_us", direction = "in", type = "integer", optional = false },
        { name = "out", direction = "out", type = "holes", optional = false },
    }
end

function run(inputs)
    local made = {}
    for i = 1, inputs.count do
        local start = (i - 1) * inputs.gap_us
        made[i] = hole(0, start, math.floor(inputs.gap_us / 2))
    end
    return { out = holes(made) }
end
```

`math` is beschikbaar. `math.floor` kapt af naar min oneindig, wat voor deze positieve lengtes het gehele getal is dat u wilt.

Een bestaand boek tellen is de andere helft van wat vandaag werkt. Zie [Een boek lezen](read-a-book.md). `book_holes` levert geen gaten aan `ipairs`.

## Wat het scriptpaneel uitvoert

Een boekscript is een bestand zoals `scripts/Shift holes.lua`. Het paneel geeft het open boek en de parametervelden mee. Het script geeft `replace_holes` terug. De sessie past die lijst toe als één ongedaan maken. Gebeurtenissen, de titel en de metadata blijven.

Dit bestand is de verschuiving. Controleren compileert het en noemt de regel als Lua het afwijst. Uitvoeren past het toe. De engine aanvaardt de terugkeer, zoals [Fouten](errors.md) beschrijft.

```lua
function title()
    return "Shift holes"
end

function parameters()
    return {
        { name = "shift_us", label = "Shift", type = "integer", default = 1000000 },
    }
end

function run(book, parameters)
    local shifted = {}
    for _, note in ipairs(book:holes()) do
        shifted[#shifted + 1] = hole(
            note:track(),
            note:start() + parameters.shift_us,
            note:length()
        )
    end
    return { replace_holes = shifted }
end
```

`book:holes()` is een Lua-array, geordend op spoor, dan begin. Elk element is een gat, dus `:track()`, `:start()` en `:length()` zijn de methoden van die waarde. Het nieuwe gat is een nieuwe waarde. Het oude is ongewijzigd.

Twee andere vormen horen bij dezelfde console:

- `return { replace_selection = shifted }` vervangt de gaten die geselecteerd waren toen de uitvoering begon. `selection` is die lijst. Een lege selectie is een fout en het boek blijft zoals het was.
- `window_open(holes(shifted), instrument)` opent een nieuw boek en laat het huidige venster ongewijzigd. `instrument` is de naam die aan het venster gebonden is.

Een script dat faalt wordt niet toegepast. De volledige terugkeerregels, de parametertypen en `holes_merge` staan in de [naslag van de boekconsole](../reference/book-console.md).

Samenvoegen, op dezelfde manier geschreven:

```lua
function title()
    return "Merge overlaps"
end

function run(book)
    return { replace_holes = holes_merge(book:holes()) }
end
```

Op elk spoor worden gaten die overlappen of elkaar raken één gat van het vroegste begin tot het laatste einde. `holes_merge` geeft de lijst terug. Het bewerkt het boek niet. Hem teruggeven als `replace_holes` is de bewerking.
