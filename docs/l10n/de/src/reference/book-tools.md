# Buchwerkzeuge

Das Fenster Lua-Werkzeuge bearbeitet `tools/*.lua` im Instrumentenbestand. Diese Seite ist dieser Vertrag. Ein Buchskript bleibt in `scripts/*.lua` und nutzt weiter `run(book, parameters)`. Ein Skriptfeld erhält diese Rückrufe nicht.

Die Funktionen und Methoden in [Funktionen](functions.md) und [Objekte](objects.md) bleiben verfügbar. Diese Seite ist, was ein Flächenwerkzeug hinzufügt.

## Einstieg

Die Engine lädt den Chunk einmal und behält diesen Zustand, solange das Werkzeug das aktuelle Flächenwerkzeug ist. Lokale Werte überleben von einem Ereignis zum nächsten.

| Funktion | Erforderlich | Ergebnis |
|---|---|---|
| [`title`](#title) | nein | Überschrift. Fehlt sie oder ist sie leer, gilt der Dateiname ohne `.lua`. |
| [`activated`](#activated) | nein | Aufgerufen, wenn das Werkzeug aktuell wird. |
| [`unactivated`](#unactivated) | nein | Aufgerufen, wenn ein anderes Werkzeug gewählt wird. |
| [`mouse_moved`](#mouse_moved) | nein | Der Zeiger hat sich bewegt. |
| [`mouse_pressed`](#mouse_pressed) | nein | Taste gedrückt. |
| [`mouse_dragged`](#mouse_dragged) | nein | Zeiger bewegt, Taste gedrückt. |
| [`mouse_released`](#mouse_released) | nein | Taste losgelassen. Ein Stanzwerkzeug ändert hier meist. |
| [`key_typed`](#key_typed) | nein | Eine Taste. `event.key` ist das Zeichen. |
| [`paint`](#paint) | nein | Overlay-Formen für dieses Bild. |

## `title`

```lua
function title()
    return "Punch"
end
```

Optional. Die Zeichenkette ist die Überschrift des offenen Werkzeugs.

## Zeigerereignis

`mouse_moved`, `mouse_pressed`, `mouse_dragged` und `mouse_released` erhalten eine Tabelle.

| Feld | Bedeutung |
|---|---|
| `x_mm` | Zeiger entlang des Buchs, in Millimetern. |
| `y_mm` | Zeiger quer zum Buch, in Millimetern. |
| `track` | Spur unter dem Zeiger. Spur 0 ist die erste. `nil` außerhalb der Spuren. |
| `start_us` | Zeit bei `x_mm`, in Mikrosekunden. |
| `button` | `"left"`, `"right"`, `"middle"`, oder `nil` bei einer Bewegung. |
| `shift`, `ctrl`, `alt` | `true` oder `false`. |

## `key_typed`

```lua
function key_typed(event)
    if event.key == "+" then
        size_mm = size_mm + 1
    end
end
```

`event.key` ist das getippte Zeichen. Plus und Minus sind `"+"` und `"-"`.

## Rückgabeschlüssel

Ein Rückruf darf eine Tabelle mit höchstens einem Bearbeitungsschlüssel zurückgeben.

| Schlüssel | Wirkung |
|---|---|
| `add_and_merge` | Array von Löchern, oder ein holes-Wert. Stanzt und verbindet Überlappungen. Ein Rückgängig. |
| `cut` | Array von Löchern, oder ein holes-Wert. Füllt diese Spannen. Ein Rückgängig. |
| `replace_holes` | Ersetzt jedes Loch. Ein Rückgängig. |
| `replace_selection` | Ersetzt die Auswahl. Ein Rückgängig. |
| `select` | Wählt die passenden Löcher, die schon auf dem Buch liegen. |
| `status` | Statuszeile. Darf neben einer Bearbeitung stehen. |

Keine Tabelle, oder eine leere Tabelle, lässt das Buch unverändert.

## `paint`

```lua
function paint()
    return {
        { kind = "hole", track = 0, start_us = 0, length_us = 50000, label = "5 mm" },
    }
end
```

Gibt ein Array zurück. Ein `hole`-Overlay braucht `track`, `start_us` und `length_us`. Ein `label`-Overlay braucht `kind = "label"`, `x_mm`, `y_mm` und `text`. Ein `line`-Overlay braucht `x1_mm`, `y1_mm`, `x2_mm` und `y2_mm`. Ein `rect`-Overlay braucht `x_mm`, `y_mm`, `w_mm` und `h_mm`. Ein `circle`-Overlay braucht `x_mm`, `y_mm` und `r_mm`. Millimeter folgen dem Buch: `x` entlang des Streifens, `y` quer dazu. Die Fläche zeichnet den Umriss. Das Werkzeug erhält keinen Grafikkontext.

## Namen während eines Rückrufs

| Name | Wert |
|---|---|
| `book` | Das offene Buch. |
| `selection` | Array der ausgewählten Löcher. |
| `instrument` | Instrumentenname, oder `nil`. |

## Zeit

Ein Rückruf, der länger als 50 Millisekunden läuft, wird gestoppt. Das Buch bleibt unverändert.

## Beispiel

Die Datei `data/repository/tools/Punch.lua` ist ein Stanzwerkzeug. Linksklick stanzt. Rechtsklick füllt. Plus und Minus ändern die Breite.
