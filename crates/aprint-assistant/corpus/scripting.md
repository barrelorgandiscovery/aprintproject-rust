# Lua scripts

## Write a canvas tool

A canvas tool stays loaded and answers the pointer. Files are `tools/*.lua` in the instrument repository. **Tools → Lua tools** edits them. Use loads the tool onto the open book. `command` `window.lua_tools` opens that window. `args.name` loads a saved tool into the editor. `command` `view.tool` with `args.tool` set to a saved name, such as `Punch`, loads that canvas tool.

French: outil Lua, poinçon, outil de canevas, créer un outil.

```lua
function title()
  return "Punch"
end

function mouse_released(event)
  if event.track == nil then return end
  local length = book:scale():mm_to_time(5)
  return { add_and_merge = { hole(event.track, event.start_us, length) } }
end
```

- Callbacks: `activated`, `unactivated`, `mouse_moved`, `mouse_pressed`, `mouse_dragged`, `mouse_released`, `key_typed`, `paint`. All optional.
- Pointer event: `x_mm`, `y_mm`, `track`, `start_us`, `button` (`left` / `right`), modifiers.
- Return at most one of `add_and_merge`, `cut`, `replace_holes`, `replace_selection`, `select`. `status` may sit beside that edit.
- `paint` returns overlays: `{ kind = "hole", track, start_us, length_us, label }`, `{ kind = "label", x_mm, y_mm, text }`, `{ kind = "line", x1_mm, y1_mm, x2_mm, y2_mm }`, `{ kind = "rect", x_mm, y_mm, w_mm, h_mm }`, or `{ kind = "circle", x_mm, y_mm, r_mm }`.
- Locals survive between events. A callback has 50 milliseconds. The book userdata stays read-only.

## Write a book script

A book script reads the open book and returns its new holes. Use it to remove, shorten, lengthen, move, join, or copy holes: no other command does that on more than a few holes.

French: script Lua, modifier le carton, alléger, supprimer des trous, raccourcir, décaler, lier, détacher.

1. Write the script, or take the closest one from these notes and change it.
2. `command` `script.run` with `args.source`, `args.parameters` as an object, and `args.dry_run` true. The book does not change. Read `before`, `after`, `printed`.
3. If the counts are wrong, correct the script and try again.
4. If the person asked for the change, call `script.run` again without `dry_run`. It is one undo step and it is the edit of the turn. If they asked for advice, show the counts and ask first.
5. Report the holes and the checks before and after, what the change costs in the music, and that Undo restores the book.

`changed` false means the book is as before: say so, never call it a success. `args.name` runs a script of the library. `args.hole_ids` sets `selection`.

```lua
function title() return "Copy the book" end

function parameters()
  return { { name = "shift_us", label = "Shift", type = "integer", default = 0 } }
end

function run(book, parameters)
  local out = {}
  for _, note in ipairs(book:holes()) do
    out[#out + 1] = hole(note:track(), note:start() + parameters.shift_us, note:length())
  end
  print(#out, "holes")
  return { replace_holes = out }
end
```

- `run(book, parameters)` is required. `title` and `parameters` are optional. Parameter types: `integer`, `decimal`, `text`, `bool`, `instrument`.
- Return `{ replace_holes = list }` for the whole book: a hole left out of the list is deleted. Return `{ replace_selection = list }` to replace only `selection`. Never both. Return nothing to only read.
- Times are whole microseconds. Tracks count from 0, as in `query` `scale`. A script has 5 seconds.
- Hole: `h:track()`, `h:start()`, `h:length()`. A hole never changes: make a new one with `hole(track, start, length)`.
- Book: `book:holes()` is an array sorted by track, then start. `book:hole_count()`, `book:title()`, `book:scale()`. `book:tempos()` gives rows with `start` and `crotchet` in microseconds, `book:signatures()` gives `start`, `numerator`, `denominator`. Both are empty when the book does not store them: then use a parameter.
- Scale: `scale:track_count()`, `scale:track(i)` gives `kind` (`note`, `percussion`, `register_start`, `register_reset`, `silent`), `midi`, `group`, `stop`. `scale:mm_to_time(mm)` gives whole microseconds, `scale:time_to_mm(us)` gives millimetres.
- Global: `selection`, `instrument`, `holes_merge(list)`, `print`, `midi_read(path)`, `midi_holes(song, scale, semitones)`, `repository_instrument_scale(name)`, `window_open(holes(list), instrument)` to open a new book instead of editing.
- Libraries: `table`, `string`, `math`, `utf8`. There is no `io`, `os`, or `require`.

## Mistakes in a Lua script

French: erreur de script, le script ne marche pas, corriger un script Lua.

- `note.track`, `note.start_us`, and `note.length_us` do not exist. Those names belong to `query` `holes`. In Lua write `note:track()`, `note:start()`, `note:length()`.
- A script without `run` does nothing. Code outside a function cannot see the book.
- `/` gives a decimal, and `hole` wants whole numbers: use `//` or `math.floor`.
- Holes on register tracks change the pipe stops. Copy them unchanged unless the person asked otherwise.
- `book:holes()` is sorted by track. Sort by `start` before looking for chords.
- `holes_merge` joins holes that touch on one track. Repeated notes lose their attack.
- A hole has a length of at least 1 and a track inside the scale, or the whole script fails.
- Hole minimums are `min_hole_mm` and `min_gap_mm` of `query` `book`. When they are empty the scale says nothing: name the value you chose, for example 3 mm, and ask the person to confirm it for their punch.

## Script: thin out chords

French: alléger, trop de notes, arrangement chargé, garder la mélodie et la basse, supprimer des voix.

Keeps `keep` notes of each attack in each group: the highest, or the lowest in `low_group`. Set `low_group` to the bass group of the scale. Register and percussion holes stay.

```lua
function parameters()
  return {
    { name = "keep", type = "integer", default = 1 },
    { name = "low_group", type = "text", default = "BASSE" },
    { name = "window_us", type = "integer", default = 20000 },
  }
end

function run(book, parameters)
  local scale, out, notes = book:scale(), {}, {}
  for _, note in ipairs(book:holes()) do
    local track = scale:track(note:track())
    if track.kind == "note" then
      notes[#notes + 1] = { hole = note, midi = track.midi, group = track.group or "" }
    else
      out[#out + 1] = note
    end
  end
  table.sort(notes, function(a, b) return a.hole:start() < b.hole:start() end)
  local attacks, current = {}, {}
  for _, note in ipairs(notes) do
    local attack = current[note.group]
    if not attack or note.hole:start() - attack.start > parameters.window_us then
      attack = { start = note.hole:start(), low = note.group == parameters.low_group }
      attacks[#attacks + 1] = attack
      current[note.group] = attack
    end
    attack[#attack + 1] = note
  end
  for _, attack in ipairs(attacks) do
    table.sort(attack, function(a, b)
      if attack.low then return a.midi < b.midi end
      return a.midi > b.midi
    end)
    for i = 1, math.min(parameters.keep, #attack) do out[#out + 1] = attack[i].hole end
  end
  return { replace_holes = out }
end
```

## Script: detach repeated notes and repair short holes

French: détacher, raccourcir, notes répétées, trous trop courts, écart trop petit, ponts trop fins.

Leaves `gap_mm` of paper before the next hole of the same track, and makes each hole at least `min_mm` long. Two holes with no room for both are joined, and the count is printed: those attacks are lost.

```lua
function parameters()
  return {
    { name = "gap_mm", type = "decimal", default = 3 },
    { name = "min_mm", type = "decimal", default = 3 },
  }
end

function run(book, parameters)
  local scale, out, last, joined = book:scale(), {}, {}, 0
  local gap = scale:mm_to_time(parameters.gap_mm)
  local least = math.max(1, scale:mm_to_time(parameters.min_mm))
  for _, note in ipairs(book:holes()) do
    local index, kind = note:track(), scale:track(note:track()).kind
    local row = { track = index, start = note:start(), length = note:length() }
    if kind == "note" or kind == "percussion" then
      row.length = math.max(row.length, least)
      local before = last[index]
      if before and row.start < before.start + before.length + gap then
        local room = row.start - gap - before.start
        if room >= least then
          before.length = room
        else
          local finish = math.max(before.start + before.length, row.start + row.length)
          before.length = finish - before.start
          joined = joined + 1
          row = nil
        end
      end
      if row then last[index] = row end
    end
    if row then out[#out + 1] = row end
  end
  for i, row in ipairs(out) do out[i] = hole(row.track, row.start, row.length) end
  print(joined, "holes joined to the one before")
  return { replace_holes = out }
end
```

## Script: soften the attacks of a chord

French: étaler les attaques, adoucir, arpéger, décaler les notes d'un accord, attaque brutale.

Notes that start together start `step_us` one after the other, from low to high. The end of each note does not move. `group` empty means every group. Keep the bass on the beat by naming the other group.

```lua
function parameters()
  return {
    { name = "step_us", type = "integer", default = 20000 },
    { name = "group", type = "text", default = "" },
    { name = "min_mm", type = "decimal", default = 3 },
  }
end

function run(book, parameters)
  local scale, out, notes, moved = book:scale(), {}, {}, 0
  local least = math.max(1, scale:mm_to_time(parameters.min_mm))
  for _, note in ipairs(book:holes()) do
    local track = scale:track(note:track())
    if track.kind == "note" and (parameters.group == "" or track.group == parameters.group) then
      notes[#notes + 1] = { hole = note, midi = track.midi }
    else
      out[#out + 1] = note
    end
  end
  table.sort(notes, function(a, b)
    if a.hole:start() ~= b.hole:start() then return a.hole:start() < b.hole:start() end
    return a.midi < b.midi
  end)
  local start, rank = nil, 0
  for _, note in ipairs(notes) do
    local h = note.hole
    if h:start() == start then rank = rank + 1 else start, rank = h:start(), 0 end
    local delay = rank * parameters.step_us
    if delay > 0 and h:length() - delay >= least then
      h = hole(h:track(), h:start() + delay, h:length() - delay)
      moved = moved + 1
    end
    out[#out + 1] = h
  end
  print(moved, "holes start later")
  return { replace_holes = out }
end
```

## Script: change the length in one passage

French: staccato, legato, raccourcir un passage, entre deux temps, seulement la basse, la sélection.

Sets each note of `group` that starts between `from_us` and `to_us` to `percent` of its length. The other holes are copied: that is how a script touches one passage only.

```lua
function parameters()
  return {
    { name = "group", type = "text", default = "" },
    { name = "from_us", type = "integer", default = 0 },
    { name = "to_us", type = "integer", default = 600000000 },
    { name = "percent", type = "integer", default = 70 },
  }
end

function run(book, parameters)
  local scale, out = book:scale(), {}
  for _, note in ipairs(book:holes()) do
    local track = scale:track(note:track())
    local wanted = track.kind == "note"
      and (parameters.group == "" or track.group == parameters.group)
      and note:start() >= parameters.from_us and note:start() < parameters.to_us
    if wanted then
      local length = math.max(1, note:length() * parameters.percent // 100)
      note = hole(note:track(), note:start(), length)
    end
    out[#out + 1] = note
  end
  return { replace_holes = out }
end
```

## Script: double or move a part to another pitch

French: doubler à l'octave, déplacer une voix, transposer un groupe, contrechant, changer de registre.

Finds the track of the new pitch in `to_group`. A pitch the scale does not have is counted and skipped. Read the overlaps in `after.checks`. `move` true removes the first note.

```lua
function parameters()
  return {
    { name = "from_group", type = "text", default = "" },
    { name = "to_group", type = "text", default = "" },
    { name = "semitones", type = "integer", default = 12 },
    { name = "move", type = "bool", default = false },
  }
end

function run(book, parameters)
  local scale, out, tracks, taken, missing = book:scale(), {}, {}, {}, 0
  local function add(h)
    local key = h:track() .. ":" .. h:start()
    if not taken[key] then out[#out + 1] = h end
    taken[key] = true
  end
  for i = 0, scale:track_count() - 1 do
    local track = scale:track(i)
    if track.kind == "note" and (parameters.to_group == "" or track.group == parameters.to_group) then
      tracks[track.midi] = tracks[track.midi] or i
    end
  end
  for _, note in ipairs(book:holes()) do
    local track, copied = scale:track(note:track()), false
    if track.kind == "note" and (parameters.from_group == "" or track.group == parameters.from_group) then
      local target = tracks[track.midi + parameters.semitones]
      if target then
        add(hole(target, note:start(), note:length()))
        copied = true
      else
        missing = missing + 1
      end
    end
    if not (copied and parameters.move) then add(note) end
  end
  print(missing, "notes have no track at that pitch")
  return { replace_holes = out }
end
```

## Transform a book in the model editor

French: éditeur de modèle, model editor, graphe, boîte de script, box, transformer un carton, transformation réutilisable.

A model is a graph of boxes. It leaves the open book unchanged and opens a new book. Use it when the person names the model editor, wants to keep both books, or wants a chain they can run again. For a plain change of the open book use `script.run`.

1. `command` `model.build` with `args.boxes` and `args.links`. It opens a new editor. Read `issues`: a run needs an empty list.
2. `command` `model.run`. It is the edit of the turn. `read_book` is the book that `book_active()` gave. `opened_books` gives the holes and the checks of each new book. A later run of the same model reads that same first book again, not its own result. `args.book` picks another open book by index.
3. To correct a box: `query` target `model` gives the box ids, then `command` `model.script` with `args.box` and `args.source`.
4. Undo has nothing to restore here: the first book did not change, and the new one can be closed. The person saves the model from the editor window.

```json
{
  "boxes": [
    {
      "id": "shorten",
      "kind": "script",
      "source": "function label() return 'Shorten' end\n\nfunction ports()\n  return { { name = 'out', direction = 'out', type = 'holes' } }\nend\n\nfunction run(inputs)\n  local book, out = book_active(), {}\n  for _, note in ipairs(book:holes()) do\n    out[#out + 1] = hole(note:track(), note:start(), math.max(1, note:length() * 80 // 100))\n  end\n  return { out = out }\nend"
    },
    { "id": "open", "kind": "open_book", "instrument": "exact name from library.instruments" }
  ],
  "links": [{ "from": "shorten.out", "to": "open.book" }]
}
```

Box kinds and ports:

- `script` with `source`: the ports its `ports()` declares.
- `open_book` with `instrument`: input `book`, a book or holes. It opens the new book.
- `terminal` with `data` (`file`, `text`, `integer`, `decimal`, `bool`, …) and `text`, the value: output `value`.
- `midi_file`: input `file`, output `events`.
- `midi_distributor` with `first`, `last`: input `midi`, one output per MIDI note number.
- `distributor` with `scale`: input `book`, one output per track number. `concentrator` with `scale`: one input per track number, output `book`.

## Write a script box

French: boîte de script, script box, ports, entrées et sorties.

A script box is not a book script. It declares `ports()`, and `run(inputs)` returns a table with one value per output name. `replace_holes`, `selection`, `instrument`, and `parameters` do not exist there. `book_active()` gives the open book.

```lua
function label() return "Keep long holes" end

function ports()
  return {
    { name = "book", direction = "in", type = "book", optional = true },
    { name = "min_mm", direction = "in", type = "decimal", optional = true },
    { name = "out", direction = "out", type = "holes" },
  }
end

function run(inputs)
  local book = inputs.book or book_active()
  if not book then error("open a book first") end
  local least = book:scale():mm_to_time(inputs.min_mm or 3)
  local out = {}
  for _, note in ipairs(book:holes()) do
    if note:length() >= least then out[#out + 1] = note end
  end
  return { out = out }
end
```

- Port types: `text`, `integer`, `decimal`, `bool`, `scale`, `book`, `file`, `holes`, `midi`, `book_or_holes`. An input is required unless `optional = true`.
- A script cannot build a book: return `holes`, and let an `open_book` box make the book.
- An endless loop in a box does not stop by itself. Use `for` loops.
