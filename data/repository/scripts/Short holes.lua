function title()
    return "Short holes"
end

function parameters()
    return {
        { name = "mm", label = "Minimum", type = "decimal", default = 3 },
    }
end

function run(book, parameters)
    local scale = book:scale()
    local minimum = scale:mm_to_time(parameters.mm)
    local rewritten = {}
    for _, note in ipairs(book:holes()) do
        local length = note:length()
        if length < minimum then
            length = minimum
        end
        rewritten[#rewritten + 1] = hole(note:track(), note:start(), length)
    end
    return { replace_holes = rewritten }
end
