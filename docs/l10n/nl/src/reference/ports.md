# Poorten en uitvoering

Een scriptvak leert zijn pinnen uit `ports()`. De modelbewerker verzint geen pinnen voor een script. De boekconsole gebruikt `ports()` niet. Haar velden komen uit `parameters()`, beschreven in [Boekconsole](book-console.md).

## `ports`

```lua
function ports()
    return {
        {
            name = "file",
            direction = "in",
            type = "file",
            optional = false,
            label = "Book file",
        },
        {
            name = "book",
            direction = "out",
            type = "book",
            optional = false,
        },
    }
end
```

| Veld | Verplicht | Waarden |
|---|---|---|
| `name` | ja | Ingangssleutel en uitgangssleutel. |
| `direction` | ja | `in` of `out`. Al het andere is `unknown port direction`. |
| `type` | ja | Een [poorttype](types.md). Een onbekend type is `unknown port type on {name}`. |
| `optional` | nee | Een ingang is standaard verplicht. Een uitgang is standaard optioneel. |
| `label` | nee | Bijschrift van de pin. Standaard `name`. |

De terugkeerwaarde is een Lua-array. De eerste poort heeft index 1.

`ports()` draait in zijn eigen Lua-toestand, vóór `run`. Het mag de hostfuncties aanroepen. Dat zou het meestal niet moeten. Een mislukking hier betekent dat het vak niet draait.

## `label`

```lua
function label()
    return "Read book"
end
```

Optioneel. De tekenreeks is de titel van het vak. Ontbreekt zij, is zij leeg, of faalt zij, dan blijft de titel „Scriptvak”. `label` draait in zijn eigen toestand.

## `run`

```lua
function run(inputs)
    local book = book_read(inputs.file)
    return { book = book }
end
```

`inputs` is een tabel. Elke verbonden ingang die een waarde draagt is `inputs[name]`. Gebruik `inputs["in"]` als de naam een Lua-sleutelwoord is of u de haken verkiest. Een ontbrekende sleutel is `nil`.

De terugkeerwaarde is een tabel van uitgangsnaam naar waarde. Namen die geen uitgangen zijn worden genegeerd. Een optionele uitgang mag ontbreken of `nil` zijn. Een verplichte uitgang die ontbreekt faalt met `output {name} was not returned`.

Een vak zonder uitgangen mag niets teruggeven, of een tabel. Een vak dat uitgangen heeft moet een tabel teruggeven. Anders is de fout `run must return a table of output names`.

Voor `run` wordt een verse toestand gebouwd. Globalen die in `ports()` gezet zijn, zijn niet zichtbaar. `inputs` is de enige tabel die de engine vult vóór de romp van uw functie, naast de [functies](functions.md).

## Volgorde

De graaf voert een vak uit nadat de vakken die het voeden gedraaid hebben. Een script met ingangen en zonder uitgangen is een put: de graaf voert het uit voor de aanroepen `print` en `window_open`. Een script waar niets naartoe leidt, en dat nergens heen leidt, wordt overgeslagen. Dat overslaan is geen fout.

## Fouten die het vak toont

| Situatie | Melding |
|---|---|
| Lege bron | `the script is empty` |
| Geen `ports` | `the script does not define ports()` |
| Geen `run` | `the script does not define run()` |
| Lua-fout | De Lua-melding, met de scriptnaam `script` |

De getypte bron blijft in het dialoog. Toepassen schrijft haar op het vak. Afspelen van een vak waarvan `ports()` faalt start de graaf niet: de console zegt dat de stap niet is ingesteld, en de poortzin blijft op het dialoog. Een mislukking in `run`, en de meldingen die een aanroep kan opwerpen, staan in [Fouten](../tutorial/errors.md).
