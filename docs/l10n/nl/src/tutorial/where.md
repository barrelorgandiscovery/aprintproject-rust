# Waar een script draait

Een script ziet het venster niet. Het ziet een verse Lua-toestand, de functies uit de [naslag](../reference/functions.md), en de waarden die u meegeeft. `print` tijdens `run` is de uitvoeringsconsole van de modelbewerker, één regel per aanroep, de argumenten met een tab verbonden.

Drie startpunten delen die toestand.

## Modelbewerker

Dubbelklik een scriptvak. De bron is het bestand dat u in dat vak bewerkt. Hij staat in de graaf `.model`, niet in de instrumentenvoorraad.

De engine roept drie functies, elk in een nieuwe toestand. Een globale uit de ene aanroep is bij de volgende weg.

| Functie | Wanneer |
|---|---|
| `label()` | De titel van het vak. Optioneel. Leeg wordt „Scriptvak”. |
| `ports()` | De pinnen. Nodig voordat het vak kan draaien. |
| `run(inputs)` | De graaf voert het vak uit. `inputs` is een tabel van de verbonden ingangsnamen. |

`print` tijdens `label` of `ports` wordt weggegooid. `print` tijdens `run` blijft.

## Boekconsole

Het boekvenster zal bestanden in `scripts/` bewerken, naast de instrumentenbundels. De bestandsnaam zonder `.lua` is de naam in de lijst. De engine roept `title()`, `parameters()` en `run(book, parameters)`.

De studio voert het uit vanuit het scriptvenster. Het contract is de [naslag van de boekconsole](../reference/book-console.md). Een scriptvak krijgt `book`, `parameters`, `selection` en `instrument` niet als globalen.

## Canvasgereedschap

Een bestand in `tools/` blijft geladen. Het canvas roept `mouse_moved`, `mouse_released`, `key_typed` en `paint` aan. Het contract is de [naslag van het boekgereedschap](../reference/book-tools.md). De handleiding [Een canvasgereedschap](lua-tool.md) schrijft een pons.

## Wat beide kunnen aanroepen

Elke functie in [Functies](../reference/functions.md) is geregistreerd voor een scriptvak en voor een boekscript. De objecten die die functies teruggeven zijn alleen-lezen. Een script bouwt een nieuwe gatenlijst. Het wijzigt een gat niet dat het gekregen heeft.
