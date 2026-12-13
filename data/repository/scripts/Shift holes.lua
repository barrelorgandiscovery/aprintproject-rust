function title()
    return "Shift holes"
end

function parameters()
    return {
        { name = "shift_us", label = "Shift", type = "integer", default = 1000000 },
    }
end

function run(book, parameters)
    local shifted = {}
    for _, note in ipairs(book:holes()) do
        shifted[#shifted + 1] = hole(
            note:track(),
            note:start() + parameters.shift_us,
            note:length()
        )
    end
    return { replace_holes = shifted }
end
