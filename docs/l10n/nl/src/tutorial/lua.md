# Lua

Scripts in APrint zijn Lua 5.4. Deze pagina is de taal: wat zij is, waar professionele software haar gebruikt, waarom de studio haar inbouwt, en hoe zij verschilt van JavaScript. Een boek of een MIDI-bestand lezen begint bij [Waar een script draait](where.md).

## Een taal voor een host

Lua is een kleine programmeertaal, gemaakt om in een ander programma te leven. Dat programma is de host. De host maakt een Lua-toestand, schrijft de functies in die het script mag aanroepen, voert het script uit en gooit de toestand weg. APrint is die host. Het script start de studio niet, en het ziet het venster niet.

De taal is in 1993 geschreven aan PUC-Rio door Roberto Ierusalimschy, Luiz Henrique de Figueiredo en Waldemar Celes. De naam is het Portugese woord voor maan. De implementatie is een C-bibliotheek. Deze studio bouwt Lua 5.4 in.

Een script hier is één stuk tekst. De engine roept `label`, `ports` of `run` aan, elk in een nieuwe toestand. Een naam in een globale is bij de volgende aanroep weg.

## In professionele software

Lua is het deel dat een persoon kan wijzigen zonder het product opnieuw te bouwen. Het product blijft in C, C++, Rust of een andere systeemtaal. Het script beschrijft een regel, een scherm, een filter of een level. De host houdt de bestanden, de apparaten en het venster.

| Domein | Wat Lua daar doet |
|---|---|
| Spellen | World of Warcraft-uitbreidingen, Factorio en Garry's Mod zijn geschreven tegen een Lua-host. Roblox gebruikt Luau, een dialect van Lua. |
| Servers en netwerken | Redis voert scripts aan de serverkant uit in Lua. nginx doet hetzelfde via OpenResty. De gateways Kong en Apache APISIX zijn daarop gebouwd. De scriptengine van Nmap is Lua. HAProxy voert Lua-acties uit. |
| Toepassingen | Adobe Lightroom, Wireshark-dissectors, Neovim en VLC-uitbreidingen zijn Lua. |
| Uitgeven | Wikipedia voert Lua uit op MediaWiki (Scribunto). LuaTeX bouwt Lua in TeX in. Pandoc-filters zijn Lua. |

Die producten bouwen hun eigen Lua in, vaak Lua 5.1 of LuaJIT, en hun eigen functies. Een fragment dat u daarvandaan kopieert draait niet in een scriptvak. Wat overgaat is de vorm van de taal: tabellen, `local` en de aanroep met een dubbele punt. Geheeltdeling met `//`, en gehele getallen als een soort getal, horen bij Lua 5.3 en 5.4. Deze studio is 5.4.

## Waarom de studio het inbouwt

De scripts in deze studio zijn kort. Ze noemen de pinnen van een vak, lezen een boek of een MIDI-bestand, bouwen gaten, en vragen de host soms een boek te openen. Lua is gebouwd voor die gastrol, en de engine gebruikt het zo.

- De host bezit het proces. Elk van `label`, `ports` en `run` krijgt een verse toestand, daarna wordt de toestand weggegooid. [Waar een script draait](where.md) is dat contract.
- De host kiest de bibliotheken. Geladen zijn `table`, `string`, `math`, `utf8` en de basisbibliotheek. `io`, `os`, `package` en `debug` blijven buiten, dus een script heeft geen algemeen bestandssysteem en kan geen proces starten. Boeken gaan via `book_read`. MIDI- en KAR-bestanden gaan via `midi_read` en `midi_write`. De lijst is de [sandbox](../reference/sandbox.md).
- Eén structuur, de tabel, is zowel de lijst als het record. `ports()` geeft een array van tabellen terug. `run` geeft een tabel van uitgangsnamen terug. Gatenlijsten zijn arrays die bij 1 beginnen.
- Een functie kan meerdere waarden teruggeven. `local punched, missed = midi_holes(song, scale, 0)` houdt de gaten en de noten die geen spoor raakten.
- Een boek, een schaal, een gat en een MIDI-bestand zijn hostwaarden. Het script roept `book:holes()` aan en leest het resultaat. Het herschrijft de waarde die het kreeg niet.
- Een boekscript kan worden gestopt. Zijn `run` zet een instructiehaak, en een budget van vijf seconden annuleert de aanroep. De [sandbox](../reference/sandbox.md) zegt welke aanroepen die haak zetten.

## Naast JavaScript

JavaScript is de taal van een pagina en van Node. U kunt het inbouwen, en de host draagt dan een grote runtime en een grote standaardbibliotheek. Lua is de kleinere gast: de host beslist welke bibliotheken er zijn. Beide talen zijn dynamisch getypeerd, beide behandelen functies als waarden, en beide ruimen ongebruikt geheugen op. De rijen hieronder zijn de verschillen die een script veranderen.

| | Lua | JavaScript |
|---|---|---|
| Eerste index | `1`. `notes[1]` is het eerste gat. `for i = 1, 4 do` neemt `4` mee. | `0`. `notes[0]` is het eerste element. `i < 4` stopt vóór `4`. |
| Houder | Een tabel is de array en de map. `{ name = "file" }` gebruikt `=`. | Arrays, objecten, `Map` en `Set` zijn apart. `{ name: "file" }` gebruikt `:`. |
| Afwezig | `nil`. Een ontbrekend veld is `nil`. | `undefined` voor een ontbrekend veld, `null` voor een uitdrukkelijke leegte. |
| Onechte waarden | `nil` en `false`. Het getal `0` en `""` komen door een `if`. | `undefined`, `null`, `0`, `""`, `NaN` en `false` gelden als onwaar. |
| Gelijkheid | `==` en `~=`. `"1" == 1` is onwaar. | `===` en `!==` zijn het gewone paar. `==` zet om. |
| Logica | `and`, `or`, `not` | `&&`, `\|\|`, `!` |
| Blokken | `function` … `end`, `then`, `do` | Accolades |
| Commentaar | `--` tot het einde van de regel | `//` tot het einde van de regel |
| Tekst plakken | `..` | `+`, of een sjabloontekenreeks |
| `//` | Geheeltdeling. `7 // 2` is `3`. | Een commentaar. De `7` is de hele expressie. |
| Methodeaanroep | `book:holes()` geeft het boek mee als `self`. `book.holes()` doet dat niet. | `book.holes()` zet `this` als u zo aanroept. |
| Terugkeer | Meerdere waarden. `local a, b = f()` | Eén waarde. Meerdere resultaten zijn een array of een object. |
| Namen | `local n = 1` is lokaal. Een kaal `n = 1` is globaal. | `let` en `const`. Een kale toewijzing is een fout in strict mode. |
| Getallen | Gehele getallen en drijvende komma zijn allebei getallen. | Eén getaltype, plus `BigInt`. |
| Modules | Deze engine laadt geen `package` en geen `require`. Het script is één stuk. | `import` / `export`, of `require`. |
| Wachten | De engine voert de aanroep uit tot hij terugkeert. | Promises en `async` / `await` op een gebeurtenislus. |
| Mislukking | `error` en `pcall`. Een hostaanroep die faalt werpt een melding. | `throw` en `try` / `catch`. |

Op een integerpoort is een drijvend getal een fout. `1` is een geheel getal. `1.5` is dat niet. `math.floor` is beschikbaar. De poortregel staat in [Poorttypen](../reference/types.md).

Vier gaten, in de vorm die elke taal verwacht. De engine voert de Lua uit.

```lua
local made = {}
for i = 1, 4 do
    local start = (i - 1) * 500000
    made[i] = hole(0, start, 400000)
end
```

```javascript
const made = [];
for (let i = 0; i < 4; i++) {
    const start = i * 500000;
    made[i] = hole(0, start, 400000);
}
```

`print(...)` is tijdens `run` de console van de modelbewerker. Er is geen `console`, geen `fetch` en geen `document`. De functies die een script mag aanroepen zijn de [naslag](../reference/functions.md). Een mislukte aanroep en `pcall` staan in [Fouten](errors.md).
