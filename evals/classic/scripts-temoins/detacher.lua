-- Raccourcit un trou pour laisser 3 mm avant le suivant sur la meme piste,
-- et retire les doublons exacts.
function run(book)
  local gap = book:scale():mm_to_time(3)
  local last, out = {}, {}
  for _, n in ipairs(book:holes()) do
    local p = last[n:track()]
    if p and p.s == n:start() then
      if n:length() > p.l then p.l = n:length() end
    else
      if p and p.s + p.l > n:start() - gap then p.l = n:start() - gap - p.s end
      p = { t = n:track(), s = n:start(), l = n:length() }
      last[n:track()] = p
      out[#out+1] = p
    end
  end
  local holes = {}
  for i, p in ipairs(out) do holes[i] = hole(p.t, p.s, p.l) end
  return { replace_holes = holes }
end
