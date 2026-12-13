# Sandkasten

Jedes von `label`, `ports` und `run` bekommt einen neuen Lua-5.4-Zustand. Der Zustand fällt weg, wenn der Aufruf zurückkehrt. Nichts, was Sie in einer Globalen speichern, überlebt den nächsten Aufruf. Die Engine hält keinen Lua-Zustand am Kasten.

## Bibliotheken

Geladen: `table`, `string`, `math`, `utf8` und die Basisbibliothek (`pairs`, `ipairs`, `pcall`, `tostring`, `type`, `tonumber`, `load`, `select`, `error`).

Nicht geladen: `io`, `os`, `package`, `debug`.

Entfernt, sobald die Basisbibliothek da ist: `dofile`, `loadfile`.

`load` einer Lua-Zeichenkette ist noch in der Basisbibliothek. Ein Skript, das keinen zweiten Chunk übersetzen soll, ist eine offene Entscheidung. Verlassen Sie sich für eine Umformung nicht auf `load`.

Ein Skript kann keine beliebige Datei lesen, keinen Prozess starten und kein C-Modul laden. Die Datei, die es als Buch lesen darf, ist `book_read`. Die Datei, die es als MIDI oder KAR lesen oder schreiben darf, ist `midi_read` und `midi_write`. Den Bestand, den es abfragen darf, sind die Funktionen `repository_*`.

## Zeit und Abbruch

Ein Skriptfeld läuft, bis es zurückkehrt oder auslöst. Stopp im Modelleditor bricht zwischen den Kästen ab, nicht innerhalb eines Skripts. Eine Befehlsgrenze am Skriptfeld gibt es noch nicht.

`run` eines Buchskripts setzt einen Befehlshaken. Stopp und ein Budget von 5 Sekunden brechen das Skript beide ab, und das Buch bleibt unverändert. Ein Skriptfeld setzt diesen Haken nicht. Stopp im Modelleditor bricht weiter zwischen den Kästen ab.

## Übersetzer

mlua übersetzt einen Chunk als Lua-Text. Der Fehler nennt den Chunk und die Zeile. Prüfen im Skriptbereich zeigt diese Meldung. mlua enthält keinen Sprachserver und keinen Debugger. Die Bibliothek `debug` bleibt ungeladen, ein Skript kann also keine Haltepunkte setzen und den Stapel nicht abgehen.

## Host-Aufrufe

Eine Host-Funktion sperrt, kopiert den Wert, den sie zurückgibt, und entsperrt, bevor Lua weiterläuft. Das Skript darf nicht annehmen, dass es ein lebendes Buch mit dem Fenster teilt. `book_active()` ist eine Momentaufnahme.

## `print`

`print` wird von der Engine ersetzt. Während `run` zeichnet es eine Zeile auf. Während `label` und `ports` tut es nichts. Ersetzen Sie `print` nicht, wenn die Konsole den Text sehen soll. Ein Ersatz gilt nur für diesen Aufruf.
