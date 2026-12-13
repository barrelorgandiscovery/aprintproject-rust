function title()
    return "Merge overlaps"
end

function run(book)
    return { replace_holes = holes_merge(book:holes()) }
end
