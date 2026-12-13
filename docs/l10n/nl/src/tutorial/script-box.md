# Een scriptvak

Dit is het kleinste vak dat draait. Sjabloon vullen in het scriptdialoog voegt een naaste verwant hiervan in.

```lua
function label()
    return "Script Box"
end

function ports()
    return {
        { name = "in", direction = "in", type = "book", optional = false },
        { name = "out", direction = "out", type = "holes", optional = true },
    }
end

function run(inputs)
    print("holes", inputs["in"]:hole_count())
    return { out = book_holes(inputs["in"]) }
end
```

`ports()` geeft een Lua-array terug. De eerste poort heeft index 1. Een tabel `{ file = { ... }, book = { ... } }` levert geen poorten, omdat die sleutels namen zijn, niet `1` en `2`.

Elke poorttabel heeft:

| Veld | Betekenis |
|---|---|
| `name` | De sleutel in `inputs`, en de sleutel die u teruggeeft. Verplicht. |
| `direction` | `"in"` of `"out"`. |
| `type` | Een van de [poorttypen](../reference/types.md). |
| `optional` | Standaard onwaar op een ingang en waar op een uitgang. |
| `label` | Tekst op de pin. Standaard `name`. |

Toepassen schrijft de bron op het vak en bouwt de pinnen opnieuw. Een script dat niet laadt, of waarvan `ports()` faalt, draait niet. Het dialoog houdt de tekst en toont de fout.

`run` krijgt alleen de ingangen die verbonden zijn en een waarde dragen. Een ontbrekende ingang is `nil`. Test hem voordat u een methode aanroept:

```lua
function run(inputs)
    if inputs["in"] == nil then
        print("no book")
        return {}
    end
    return { out = book_holes(inputs["in"]) }
end
```

Geef een tabel van uitgangsnaam naar waarde terug. Een optionele uitgang mag ontbreken. Een verplichte uitgang die ontbreekt laat het vak falen. Een vak zonder uitgangen mag niets teruggeven.

Methoden nemen een dubbele punt. `inputs["in"]:hole_count()` is de methode van het boek. `inputs["in"].hole_count()` is dat niet.

Wat een mislukking met de graaf doet, en de meldingen die een aanroep kan opwerpen, staan in [Fouten](errors.md).
