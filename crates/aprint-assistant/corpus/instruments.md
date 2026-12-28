# Instruments, scales, and sounds

An instrument bundle holds a name, a scale, WAV samples, percussion, and optional scripts.

The scale is the instrument model: paper width, speed, tracks, pipe-stop groups, register tracks, percussion, and punch limits. Capabilities come from that scale: note range, groups, stops, registers, and minima.

A sample is a WAV mapped onto a key range of one sound group. `DEFAULT` plays every note. `{group}-DEFAULT` plays that pipe-stop group. `{group}-{stop}` plays when that register stop is open. A percussion sample is tied to one MIDI code.

Hearing needs playable samples. `query` target `capabilities` lists uncovered notes: scale notes that no mapped sample covers.

To build an instrument: `instrument.new`, `instrument.set`, `scale.set` for paper and speed, `scale.add_group`, `scale.add_notes`, `sample.add` with a WAV path, `sample.map` to stretch the range, then `instrument.save`. `instrument.select` chooses the bundle used to hear a book.

Do not invent a note that is not on the scale. Do not claim a note will sound if it is uncovered.
