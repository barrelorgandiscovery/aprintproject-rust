# Ein Flächenwerkzeug

Ein Buchskript läuft einmal und gibt Löcher zurück. Ein Flächenwerkzeug bleibt geladen und antwortet dem Zeiger.

Speichern Sie die Datei als `tools/Punch.lua` im Instrumentenbestand, oder öffnen Sie **Werkzeuge → Lua-Werkzeuge**, drücken Sie **Neu**, dann **Verwenden**. Das Werkzeug erscheint in der Bearbeitungswerkzeugleiste.

```lua
local size_mm = 5
local hover = nil

function title()
    return "Punch"
end

function mouse_moved(event)
    hover = event
end

function mouse_released(event)
    if event.track == nil or event.start_us == nil then
        return
    end
    local length = book:scale():mm_to_time(size_mm)
    local punched = hole(event.track, event.start_us, length)
    if event.button == "right" then
        return { cut = { punched } }
    end
    return { add_and_merge = { punched } }
end

function key_typed(event)
    if event.key == "+" then
        size_mm = size_mm + 1
    elseif event.key == "-" then
        size_mm = math.max(1, size_mm - 1)
    end
end

function paint()
    if hover == nil or hover.track == nil or hover.start_us == nil then
        return {}
    end
    local length = book:scale():mm_to_time(size_mm)
    return {
        {
            kind = "hole",
            track = hover.track,
            start_us = hover.start_us,
            length_us = length,
            label = tostring(size_mm) .. " mm",
        },
    }
end
```

Linksklick stanzt. Rechtsklick füllt. Plus und Minus ändern die Breite. Der Umriss folgt dem Zeiger. Rückgängig stellt das Buch nach jedem Klick wieder her. `paint` kann auch eine `line`, ein `rect` oder einen `circle` zurückgeben, in Millimetern auf dem Buch.

Die Namen stehen in [Buchwerkzeuge](../reference/book-tools.md).
