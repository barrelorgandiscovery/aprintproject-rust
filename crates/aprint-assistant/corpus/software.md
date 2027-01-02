# Software

The assistant uses the same three tools as MCP: query, command, and view.

- query reads session, desk, book, holes, music, checks, library, instrument, capabilities, tuning, model, catalog, or help. library lists instruments, recent_books, and books.
- command runs one catalog id, for example edit.merge, edit.undo, play.start, hole.add, window.scripts.
- view shows a window, scrolls to a hole, and can highlight a named control.

The desk has `selected`: the time, bars, tracks, and groups of what the person selected, and the passage or tracks they dragged.

The person still sees the studio. Hole data comes from query, not from a picture.

Useful catalog ids: book.new, book.open, book.save, edit.merge, edit.undo, edit.transpose, hole.add, hole.add_many, chord.voice, play.start, play.stop, play.preview, library.open, instrument.new, instrument.open, instrument.select, instrument.set, instrument.save, scale.set, scale.add_notes, scale.add_group, sample.add, sample.map, midi.scan, midi.fit, midi.import, export.wav, export.ogg, export.midi, export.pdf, export.movie, script.run, model.build, model.script, model.run, window.scripts, window.lua_tools, window.model, guide.highlight, guide.clear.

script.run runs a Lua script on the open book: it is the way to remove, shorten, move, or join many holes. model.build and model.run do the same as a graph that opens a new book. query help with topic lua gives the rules and tested scripts.

midi.fit ranks transpositions. Propose the best shift. midi.import writes a new book only after confirm. export writes a file beside the book when path is omitted.

book.new needs args.instrument set to an exact name from library.instruments. book.open needs args.path to a .book file, or args.name such as 52 Limonaire. If library.instruments is empty, library.open uses data/repository relative to the current directory.

To explain the desk, read query target desk. To check a book, read query target checks, then scroll to the first hole. To teach a gesture, highlight the control and leave the book unchanged.
