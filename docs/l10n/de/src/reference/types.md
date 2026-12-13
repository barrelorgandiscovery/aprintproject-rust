# Porttypen

`ports()` setzt `type` auf einen dieser Namen. Das sind die Typen des Graphen. Ein Skript, das einen Wert anderer Form zurückgibt, lässt diesen Ausgang scheitern. Ein Eingang kommt als der Lua-Wert der letzten Spalte an, oder als `nil`, wenn der Eingang leer ist.

## `text`

Eine Lua-Zeichenkette. Derselbe Typ wie ein `instrument`-Name, den Sie an `window_open` geben, wenn der Name von einem Textport kommt und nicht von `repository_instruments`.

## `integer`

Eine Lua-Ganzzahl. Eine Gleitkommazahl erfüllt einen Ganzzahlausgang nicht. `hole_count()` und `count()` geben Ganzzahlen zurück.

## `decimal`

Eine Lua-Zahl oder eine Ganzzahl. Beides wird am Ausgang angenommen. Die Engine speichert einen Ganzzahlausgang dieses Typs als Dezimalzahl.

## `bool`

`true` oder `false`. Die Ganzzahlen `1` und `0` sind hier keine Wahrheitswerte.

## `file`

Ein Pfad als Zeichenkette. `book_read` macht aus diesem Pfad ein Buch. Der Port öffnet die Datei nicht von selbst.

## `scale`

Ein [Skala](objects.md)-Wert. Erzeugen Sie einen mit `repository_scale` oder `repository_instrument_scale`, oder geben Sie den Eingang weiter.

## `book`

Ein [Buch](objects.md)-Wert. Erzeugen Sie einen mit `book_read` oder `book_active`, oder geben Sie den Eingang weiter. Ein Skript kann mit `hole` kein Buch bauen.

## `holes`

Ein [holes](objects.md)-Wert oder ein Lua-Array von Lochwerten. `holes()` erzeugt den holes-Wert. Ein Array von Löchern wird angenommen, wenn Sie diesen Typ zurückgeben oder `window_open` rufen.

## `book_or_holes`

Entweder ein Buch oder Löcher. Benutzen Sie das an einem Eingang, der beides annehmen soll, so wie der Block zum Öffnen eines Buches. Eine der beiden Formen erfüllt den Ausgang.

## `midi`

Ein [midi](objects.md)-Wert. `midi_read` erzeugt einen. Der Ausgang Ereignisse des Blocks Midi-Datei lesen ist derselbe Wert, Texte eingeschlossen. Geben Sie den Eingang weiter, oder geben Sie den Wert von `midi_read` oder `midi_lyrics` zurück. Ein Wert anderer Form scheitert mit `returned value is not midi`.

Die Typnamen werden in `DataType::parse` in `crates/aprint-pipeline/src/model.rs` gelesen. Ein neuer Name dort braucht eine Überschrift auf dieser Seite.
