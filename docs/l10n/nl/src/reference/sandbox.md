# Sandbox

Elk van `label`, `ports` en `run` krijgt een nieuwe Lua 5.4-toestand. De toestand valt weg als de aanroep terugkeert. Niets wat u in een globale bewaart overleeft de volgende aanroep. De engine houdt geen Lua-toestand op het vak.

## Bibliotheken

Geladen: `table`, `string`, `math`, `utf8` en de basisbibliotheek (`pairs`, `ipairs`, `pcall`, `tostring`, `type`, `tonumber`, `load`, `select`, `error`).

Niet geladen: `io`, `os`, `package`, `debug`.

Weggehaald zodra de basisbibliotheek er is: `dofile`, `loadfile`.

`load` van een Lua-tekenreeks zit nog in de basisbibliotheek. Een script dat geen tweede chunk mag compileren is een open beslissing. Steun voor een omvorming niet op `load`.

Een script kan geen willekeurig bestand lezen, geen proces starten en geen C-module laden. Het bestand dat het als boek mag lezen is `book_read`. Het bestand dat het als MIDI of KAR mag lezen of schrijven is `midi_read` en `midi_write`. De voorraad die het mag bevragen zijn de functies `repository_*`.

## Tijd en afbreken

Een scriptvak draait tot het terugkeert of opwerpt. Stoppen in de modelbewerker breekt af tussen vakken, niet binnen één script. Een instructiegrens op een scriptvak is er nog niet.

`run` van een boekscript zet een instructiehaak. Stoppen en een budget van 5 seconden breken het script allebei af, en het boek blijft ongewijzigd. Een scriptvak zet die haak niet. Stoppen in de modelbewerker breekt nog steeds af tussen vakken.

## Compiler

mlua compileert een chunk als Lua-tekst. De fout noemt de chunk en de regel. Controleren in het scriptpaneel toont die melding. mlua bevat geen taalserver en geen debugger. De bibliotheek `debug` blijft ongeladen, een script kan dus geen breekpunten zetten en de stapel niet aflopen.

## Hostaanroepen

Een hostfunctie vergrendelt, kopieert de waarde die zij teruggeeft, en ontgrendelt voordat Lua verdergaat. Het script mag niet aannemen dat het een levend boek deelt met het venster. `book_active()` is een momentopname.

## `print`

`print` wordt door de engine vervangen. Tijdens `run` noteert het een regel. Tijdens `label` en `ports` doet het niets. Vervang `print` niet als u wilt dat de console de tekst ziet. Een vervanging geldt alleen voor die aanroep.
