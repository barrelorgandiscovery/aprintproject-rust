# Een canvasgereedschap

Een boekscript draait één keer en geeft gaten terug. Een canvasgereedschap blijft geladen en antwoordt de aanwijzer.

Sla het bestand op als `tools/Punch.lua` in de instrumentenvoorraad, of open **Gereedschap → Lua-gereedschap**, druk op **Nieuw**, daarna **Gebruiken**. Het gereedschap verschijnt op de bewerkingsbalk.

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

Linksklik ponst. Rechtsklik vult. Plus en min wijzigen de breedte. De omtrek volgt de aanwijzer. Ongedaan maken herstelt het boek na elke klik. `paint` kan ook een `line`, een `rect` of een `circle` teruggeven, in millimeters op het boek.

De namen staan in [Boekgereedschap](../reference/book-tools.md).
