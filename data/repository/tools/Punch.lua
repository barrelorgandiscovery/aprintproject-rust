-- Punch a hole of a chosen width. Left click punches. Right click fills.
-- Plus and minus change the width, as on the built-in Punch tool.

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
        return { cut = { punched }, status = size_mm .. " mm" }
    end
    return { add_and_merge = { punched }, status = size_mm .. " mm" }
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
