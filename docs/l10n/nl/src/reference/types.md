# Poorttypen

`ports()` zet `type` op een van deze namen. Dat zijn de typen van de graaf. Een script dat een waarde van een andere vorm teruggeeft laat die uitgang falen. Een ingang komt aan als de Lua-waarde van de laatste kolom, of als `nil` als de ingang leeg is.

## `text`

Een Lua-tekenreeks. Hetzelfde type als een `instrument`-naam die u aan `window_open` meegeeft als de naam van een tekstpoort komt en niet van `repository_instruments`.

## `integer`

Een Lua-geheel getal. Een drijvend getal voldoet niet aan een geheeltaluitgang. `hole_count()` en `count()` geven gehele getallen terug.

## `decimal`

Een Lua-getal, of een geheel getal. Beide worden op de uitgang aanvaard. De engine bewaart een geheeltaluitgang van dit type als een decimaal.

## `bool`

`true` of `false`. De gehele getallen `1` en `0` zijn hier geen booleans.

## `file`

Een pad als tekenreeks. `book_read` maakt van dat pad een boek. De poort opent het bestand niet zelf.

## `scale`

Een [schaal](objects.md)-waarde. Maak er een met `repository_scale` of `repository_instrument_scale`, of geef de ingang door.

## `book`

Een [boek](objects.md)-waarde. Maak er een met `book_read` of `book_active`, of geef de ingang door. Een script kan met `hole` geen boek bouwen.

## `holes`

Een [holes](objects.md)-waarde, of een Lua-array van gatwaarden. `holes()` maakt de holes-waarde. Een array van gaten wordt aanvaard als u dit type teruggeeft of `window_open` aanroept.

## `book_or_holes`

Ofwel een boek, ofwel gaten. Gebruik dit op een ingang die beide moet aanvaarden, zoals het blok dat een boek opent. Een van beide vormen voldoet aan de uitgang.

## `midi`

Een [midi](objects.md)-waarde. `midi_read` maakt er een. De uitgang Gebeurtenissen van het blok Midi-bestand lezen is dezelfde waarde, teksten inbegrepen. Geef de ingang door, of geef de waarde van `midi_read` of `midi_lyrics` terug. Een waarde van een andere vorm faalt met `returned value is not midi`.

De typenamen worden gelezen in `DataType::parse` in `crates/aprint-pipeline/src/model.rs`. Een nieuwe naam daar vraagt een kop op deze pagina.
