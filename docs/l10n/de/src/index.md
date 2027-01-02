# APrint-Skripte

Skripte sind Lua 5.4. Dieselbe Engine dient drei Stellen.

| Stelle | Wozu das Skript da ist | Stand |
|---|---|---|
| Skriptfeld im Modelleditor | Ein Kasten im Graphen. `ports()` benennt die Stifte. `run(inputs)` gibt die Ausgänge zurück. | In der Engine gebunden. Die Anleitung benutzt das. |
| Buchkonsole | Eine Datei `scripts/*.lua` im Instrumentenbestand. `run(book, parameters)` ändert das offene Buch oder öffnet ein anderes. | Das Studio führt es im Skriptfenster aus. |
| Flächenwerkzeug | Eine Datei `tools/*.lua`. Zeiger- und Tastenrückrufe ändern das offene Buch, solange das Werkzeug aktuell ist. | Das Studio lädt es über Lua-Werkzeuge. |

Beginnen Sie mit [Lua](tutorial/lua.md), dann [Wo ein Skript läuft](tutorial/where.md), dann [Ein Skriptfeld](tutorial/script-box.md). Wenn ein Aufruf scheitert, stehen die Meldung und was sie ändert in [Fehler](tutorial/errors.md).

Die Referenz ist danach geordnet, was Sie aufrufen und was Sie in der Hand halten:

- [Funktionen](reference/functions.md) sind die globalen Namen, einschließlich der Konstruktoren `hole` und `holes`.
- [Objekte](reference/objects.md) sind die Werte, die diese Funktionen zurückgeben, und die Methoden an jedem.
- [Werte erzeugen](reference/creation.md) sagt, welcher Aufruf ein Loch, eine Löcherliste, ein Buch, eine Skala oder eine MIDI-Datei erzeugt.
- [Buchkonsole](reference/book-console.md) ist der Einstieg einer Umformung und die Methoden, die sie hinzufügt.
- [Buchwerkzeuge](reference/book-tools.md) ist der Einstieg eines Flächenwerkzeugs.

Die Suche umfasst Anleitung und Referenz. Eine Überschrift ist der Lua-Name, eine Suche nach `book_read` oder `track` öffnet also diesen Eintrag.

Die französische Fassung ist die Referenz dieses Leitfadens. Englisch, Deutsch und Niederländisch folgen.
