# Relations

- An instrument has one scale and a set of samples.
- A scale defines the tracks. Each note track is one pitch of that organ.
- A book uses one scale. Every hole sits on a track of that scale.
- Hearing needs the instrument samples. A book with no instrument stays silent.
- The staff score under the carton is the same holes, one staff per pipe stop.
- MIDI import places notes onto the tracks of the chosen instrument. A note with no track is reported, not invented.
- The model editor is a graph of MIDI, books, and Lua scripts that writes holes.
