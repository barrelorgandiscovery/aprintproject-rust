# Un outil de canevas

Un script de carton s'exécute une fois et renvoie des trous. Un outil de canevas reste chargé et répond au pointeur.

Enregistrez le fichier sous `tools/Punch.lua` dans le dépôt d'instruments, ou ouvrez **Outils → Outils Lua**, appuyez sur **Nouveau**, puis **Utiliser**. L'outil apparaît sur la barre d'édition.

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

Le clic gauche poinçonne. Le clic droit rebouche. Plus et moins changent la largeur. Le contour suit le pointeur. Annuler rétablit le carton après chaque clic. `paint` peut aussi renvoyer une `line`, un `rect` ou un `circle`, en millimètres sur le carton.

Les noms sont dans [Outils du carton](../reference/book-tools.md).
