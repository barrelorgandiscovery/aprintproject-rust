# Lua

Skripte in APrint sind Lua 5.4. Diese Seite ist die Sprache: was sie ist, wo professionelle Software sie einsetzt, warum das Studio sie einbettet, und wie sie sich von JavaScript unterscheidet. Ein Buch oder eine MIDI-Datei lesen beginnt bei [Wo ein Skript läuft](where.md).

## Eine Sprache für einen Host

Lua ist eine kleine Programmiersprache, gemacht, um in einem anderen Programm zu leben. Dieses Programm ist der Host. Der Host erzeugt einen Lua-Zustand, trägt die Funktionen ein, die das Skript rufen darf, führt das Skript aus und verwirft den Zustand. APrint ist dieser Host. Das Skript startet das Studio nicht, und es sieht das Fenster nicht.

Die Sprache wurde 1993 an der PUC-Rio von Roberto Ierusalimschy, Luiz Henrique de Figueiredo und Waldemar Celes geschrieben. Der Name ist das portugiesische Wort für Mond. Die Implementierung ist eine C-Bibliothek. Dieses Studio bettet Lua 5.4 ein.

Ein Skript hier ist ein Stück Text. Die Engine ruft `label`, `ports` oder `run`, jedes in einem neuen Zustand. Ein Name in einer Globalen ist beim nächsten Aufruf weg.

## In professioneller Software

Lua ist der Teil, den eine Person ändern kann, ohne das Produkt neu zu bauen. Das Produkt bleibt in C, C++, Rust oder einer anderen Systemsprache. Das Skript beschreibt eine Regel, einen Bildschirm, einen Filter oder einen Level. Der Host behält die Dateien, die Geräte und das Fenster.

| Bereich | Was Lua dort tut |
|---|---|
| Spiele | World-of-Warcraft-Erweiterungen, Factorio und Garry's Mod sind gegen einen Lua-Host geschrieben. Roblox nutzt Luau, einen Dialekt von Lua. |
| Server und Netze | Redis führt serverseitige Skripte in Lua aus. nginx tut dasselbe über OpenResty. Die Gateways Kong und Apache APISIX sind darauf gebaut. Die Skript-Engine von Nmap ist Lua. HAProxy führt Lua-Aktionen aus. |
| Anwendungen | Adobe Lightroom, Wireshark-Dissektoren, Neovim und VLC-Erweiterungen sind Lua. |
| Satz und Text | Wikipedia führt Lua auf MediaWiki aus (Scribunto). LuaTeX bettet Lua in TeX ein. Pandoc-Filter sind Lua. |

Diese Produkte betten ihr eigenes Lua ein, oft Lua 5.1 oder LuaJIT, und ihre eigenen Funktionen. Ein Stück, das Sie von dort kopieren, läuft in einem Skriptfeld nicht. Was sich überträgt, ist die Form der Sprache: Tabellen, `local` und der Aufruf mit Doppelpunkt. Ganzzahlige Division mit `//`, und Ganzzahlen als eine Art von Zahl, gehören zu Lua 5.3 und 5.4. Dieses Studio ist 5.4.

## Warum das Studio es einbettet

Die Skripte in diesem Studio sind kurz. Sie benennen die Stifte eines Kastens, lesen ein Buch oder eine MIDI-Datei, bauen Löcher und bitten den Host manchmal, ein Buch zu öffnen. Lua ist für diese Gastrolle gebaut, und die Engine nutzt es so.

- Der Host besitzt den Prozess. Jedes von `label`, `ports` und `run` bekommt einen frischen Zustand, dann wird der Zustand verworfen. [Wo ein Skript läuft](where.md) ist dieser Vertrag.
- Der Host wählt die Bibliotheken. Geladen sind `table`, `string`, `math`, `utf8` und die Basisbibliothek. `io`, `os`, `package` und `debug` bleiben draußen, also hat ein Skript kein allgemeines Dateisystem und kann keinen Prozess starten. Bücher gehen über `book_read`. MIDI- und KAR-Dateien gehen über `midi_read` und `midi_write`. Die Liste ist der [Sandkasten](../reference/sandbox.md).
- Eine Struktur, die Tabelle, ist Liste und Datensatz zugleich. `ports()` gibt ein Array von Tabellen zurück. `run` gibt eine Tabelle von Ausgangsnamen zurück. Löcherlisten sind Arrays, die bei 1 beginnen.
- Eine Funktion kann mehrere Werte zurückgeben. `local punched, missed = midi_holes(song, scale, 0)` behält die Löcher und die Noten, die keine Spur getroffen haben.
- Ein Buch, eine Skala, ein Loch und eine MIDI-Datei sind Host-Werte. Das Skript ruft `book:holes()` und liest das Ergebnis. Es schreibt den Wert, den es bekommen hat, nicht um.
- Ein Buchskript kann angehalten werden. Sein `run` setzt einen Instruktionshaken, und ein Budget von fünf Sekunden bricht den Aufruf ab. Der [Sandkasten](../reference/sandbox.md) sagt, welche Aufrufe diesen Haken setzen.

## Neben JavaScript

JavaScript ist die Sprache einer Seite und von Node. Man kann es einbetten, und der Host trägt dann eine große Laufzeit und eine große Standardbibliothek. Lua ist der kleinere Gast: der Host entscheidet, welche Bibliotheken es gibt. Beide Sprachen sind dynamisch typisiert, beide behandeln Funktionen als Werte, und beide sammeln ungenutzten Speicher ein. Die Zeilen unten sind die Unterschiede, die ein Skript ändern.

| | Lua | JavaScript |
|---|---|---|
| Erster Index | `1`. `notes[1]` ist das erste Loch. `for i = 1, 4 do` schließt `4` ein. | `0`. `notes[0]` ist das erste Element. `i < 4` hält vor `4` an. |
| Behälter | Eine Tabelle ist Array und Map. `{ name = "file" }` nutzt `=`. | Arrays, Objekte, `Map` und `Set` sind getrennt. `{ name: "file" }` nutzt `:`. |
| Abwesend | `nil`. Ein fehlendes Feld ist `nil`. | `undefined` für ein fehlendes Feld, `null` für ein ausdrückliches Leer. |
| Falsche Werte | `nil` und `false`. Die Zahl `0` und `""` bestehen ein `if`. | `undefined`, `null`, `0`, `""`, `NaN` und `false` gelten als falsch. |
| Gleichheit | `==` und `~=`. `"1" == 1` ist falsch. | `===` und `!==` sind das übliche Paar. `==` wandelt um. |
| Logik | `and`, `or`, `not` | `&&`, `\|\|`, `!` |
| Blöcke | `function` … `end`, `then`, `do` | Geschweifte Klammern |
| Kommentar | `--` bis zum Zeilenende | `//` bis zum Zeilenende |
| Text verbinden | `..` | `+`, oder eine Vorlagenzeichenkette |
| `//` | Ganzzahlige Division. `7 // 2` ist `3`. | Ein Kommentar. Die `7` ist der ganze Ausdruck. |
| Methodenaufruf | `book:holes()` gibt das Buch als `self` mit. `book.holes()` tut das nicht. | `book.holes()` setzt `this`, wenn man so aufruft. |
| Rückgabe | Mehrere Werte. `local a, b = f()` | Ein Wert. Mehrere Ergebnisse sind ein Array oder ein Objekt. |
| Namen | `local n = 1` ist lokal. Ein bloßes `n = 1` ist global. | `let` und `const`. Eine bloße Zuweisung ist im strict mode ein Fehler. |
| Zahlen | Ganzzahlen und Gleitkommazahlen sind beides Zahlen. | Ein Zahlentyp, plus `BigInt`. |
| Module | Diese Engine lädt kein `package` und kein `require`. Das Skript ist ein Stück. | `import` / `export`, oder `require`. |
| Warten | Die Engine führt den Aufruf aus, bis er zurückkehrt. | Promises und `async` / `await` auf einer Ereignisschleife. |
| Fehlschlag | `error` und `pcall`. Ein Host-Aufruf, der scheitert, wirft eine Meldung. | `throw` und `try` / `catch`. |

An einem Ganzzahl-Port ist eine Gleitkommazahl ein Fehler. `1` ist eine Ganzzahl. `1.5` ist keine. `math.floor` ist da. Die Portregel steht in [Porttypen](../reference/types.md).

Vier Löcher, in der Form, die jede Sprache erwartet. Die Engine führt das Lua aus.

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

`print(...)` ist während `run` die Konsole des Modelleditors. Es gibt kein `console`, kein `fetch` und kein `document`. Die Funktionen, die ein Skript rufen darf, sind die [Referenz](../reference/functions.md). Ein gescheiterter Aufruf und `pcall` stehen in [Fehler](errors.md).
