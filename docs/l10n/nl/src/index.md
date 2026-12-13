# APrint-scripts

Scripts zijn Lua 5.4. Dezelfde engine dient twee plaatsen.

| Plaats | Waar het script voor dient | Stand |
|---|---|---|
| Scriptvak in de modelbewerker | Een vak in de graaf. `ports()` noemt de pinnen. `run(inputs)` geeft de uitgangen terug. | Gebonden in de engine. De handleiding gebruikt dit. |
| Boekconsole | Een bestand `scripts/*.lua` in de instrumentenvoorraad. `run(book, parameters)` wijzigt het open boek of opent een ander. | De engine voert het uit. Het paneel zit nog niet in de studio. |

Begin bij [Lua](tutorial/lua.md), daarna [Waar een script draait](tutorial/where.md), daarna [Een scriptvak](tutorial/script-box.md). Als een aanroep faalt, staan de melding en wat die verandert in [Fouten](tutorial/errors.md).

De naslag is geordend naar wat u aanroept en wat u vasthoudt:

- [Functies](reference/functions.md) zijn de globale namen, met de constructors `hole` en `holes`.
- [Objecten](reference/objects.md) zijn de waarden die die functies teruggeven, en de methoden op elk.
- [Waarden maken](reference/creation.md) zegt welke aanroep een gat, een gatenlijst, een boek, een schaal of een MIDI-bestand maakt.
- [Boekconsole](reference/book-console.md) is het startpunt van een omvorming en de methoden die zij toevoegt.

Zoeken dekt de handleiding en de naslag. Een kop is de Lua-naam, dus een zoekopdracht naar `book_read` of `track` opent die ingang.

Frans is de referentieversie van deze gids. Engels, Duits en Nederlands volgen.
