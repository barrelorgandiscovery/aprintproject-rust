-- Garde, a chaque attaque, la note la plus haute du CHANT et la plus basse de la BASSE.
-- Les trous de moins de 3,3 mm sont retires.
function run(book)
  local top, low, times = {}, {}, {}
  local scale = book:scale()
  for _, n in ipairs(book:holes()) do
    local s = n:start()
    if n:length() >= scale:mm_to_time(3.3) then
      local best = n:track() >= 10 and n:track() < 40 and top or low
      local old = best[s]
      if not old or (best == top and n:track() > old:track()) or (best == low and n:track() < old:track()) then best[s] = n end
    end
  end
  local out = {}
  for _, n in pairs(top) do out[#out+1] = hole(n:track(), n:start(), n:length()) end
  for _, n in pairs(low) do out[#out+1] = hole(n:track(), n:start(), n:length()) end
  return { replace_holes = out }
end
