# Boekgereedschap

Het venster Lua-gereedschap bewerkt `tools/*.lua` in de instrumentenvoorraad. Deze pagina is dat contract. Een boekscript blijft in `scripts/*.lua` en gebruikt nog steeds `run(book, parameters)`. Een scriptvak krijgt deze terugroepen niet.

De functies en methoden in [Functies](functions.md) en [Objecten](objects.md) blijven beschikbaar. Deze pagina is wat een canvasgereedschap toevoegt.

## Start

De engine laadt het stuk één keer en houdt die toestand zolang het gereedschap het huidige canvasgereedschap is. Lokalen overleven van de ene gebeurtenis naar de volgende.

| Functie | Vereist | Resultaat |
|---|---|---|
| [`title`](#title) | nee | Kop. Ontbreekt die of is die leeg, dan geldt de bestandsnaam zonder `.lua`. |
| [`activated`](#activated) | nee | Aangeroepen wanneer het gereedschap huidig wordt. |
| [`unactivated`](#unactivated) | nee | Aangeroepen wanneer een ander gereedschap wordt gekozen. |
| [`mouse_moved`](#mouse_moved) | nee | De aanwijzer is bewogen. |
| [`mouse_pressed`](#mouse_pressed) | nee | Knop ingedrukt. |
| [`mouse_dragged`](#mouse_dragged) | nee | Aanwijzer bewogen met een knop ingedrukt. |
| [`mouse_released`](#mouse_released) | nee | Knop losgelaten. Een ponsgereedschap wijzigt meestal hier. |
| [`key_typed`](#key_typed) | nee | Een toets. `event.key` is het teken. |
| [`paint`](#paint) | nee | Overlayvormen voor dit beeld. |

## `title`

```lua
function title()
    return "Punch"
end
```

Optioneel. De tekenreeks is de kop van het open gereedschap.

## Aanwijzergebeurtenis

`mouse_moved`, `mouse_pressed`, `mouse_dragged` en `mouse_released` krijgen één tabel.

| Veld | Betekenis |
|---|---|
| `x_mm` | Aanwijzer langs het boek, in millimeters. |
| `y_mm` | Aanwijzer over het boek, in millimeters. |
| `track` | Spoor onder de aanwijzer. Spoor 0 is het eerste. `nil` buiten de sporen. |
| `start_us` | Tijd bij `x_mm`, in microseconden. |
| `button` | `"left"`, `"right"`, `"middle"`, of `nil` bij een beweging. |
| `shift`, `ctrl`, `alt` | `true` of `false`. |

## `key_typed`

```lua
function key_typed(event)
    if event.key == "+" then
        size_mm = size_mm + 1
    end
end
```

`event.key` is het getypte teken. Plus en min zijn `"+"` en `"-"`.

## Terugkeersleutels

Een terugroep mag een tabel teruggeven met hoogstens één bewerkingssleutel.

| Sleutel | Gevolg |
|---|---|
| `add_and_merge` | Array van gaten, of een holes-waarde. Ponst en voegt overlappingen samen. Eén ongedaan maken. |
| `cut` | Array van gaten, of een holes-waarde. Vult die stukken. Eén ongedaan maken. |
| `replace_holes` | Vervangt elk gat. Eén ongedaan maken. |
| `replace_selection` | Vervangt de selectie. Eén ongedaan maken. |
| `select` | Selecteert de overeenkomende gaten die al op het boek liggen. |
| `status` | Statusregel. Mag naast een bewerking staan. |

Geen tabel, of een lege tabel, laat het boek ongewijzigd.

## `paint`

```lua
function paint()
    return {
        { kind = "hole", track = 0, start_us = 0, length_us = 50000, label = "5 mm" },
    }
end
```

Geeft een array terug. Een `hole`-overlay vraagt `track`, `start_us` en `length_us`. Een `label`-overlay vraagt `kind = "label"`, `x_mm`, `y_mm` en `text`. Een `line`-overlay vraagt `x1_mm`, `y1_mm`, `x2_mm` en `y2_mm`. Een `rect`-overlay vraagt `x_mm`, `y_mm`, `w_mm` en `h_mm`. Een `circle`-overlay vraagt `x_mm`, `y_mm` en `r_mm`. Millimeters volgen het boek: `x` langs de strook, `y` eroverheen. Het canvas tekent de omtrek. Het gereedschap krijgt geen grafische context.

## Namen tijdens een terugroep

| Naam | Waarde |
|---|---|
| `book` | Het open boek. |
| `selection` | Array van de geselecteerde gaten. |
| `instrument` | Instrumentnaam, of `nil`. |

## Tijd

Een terugroep die langer dan 50 milliseconden loopt, wordt gestopt. Het boek blijft ongewijzigd.

## Voorbeeld

Het bestand `data/repository/tools/Punch.lua` is een pons. Linksklik ponst. Rechtsklik vult. Plus en min wijzigen de breedte.
