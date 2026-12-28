# Software

The assistant uses the same three tools as MCP: query, command, and view.

- query reads session, desk, book, holes, checks, library, instrument, capabilities, catalog, or help. library lists instruments, recent_books, and books.
- command runs one catalog id, for example edit.merge, edit.undo, play.start, hole.add, window.scripts.
- view shows a window, scrolls to a hole, and can highlight a named control.

The person still sees the studio. Hole data comes from query, not from a picture.

Useful catalog ids: book.new, book.open, book.save, edit.merge, edit.undo, edit.transpose, hole.add, play.start, play.stop, library.open, instrument.new, instrument.open, instrument.select, instrument.set, instrument.save, scale.set, scale.add_notes, scale.add_group, sample.add, sample.map, window.scripts, window.model, guide.highlight, guide.clear.

book.new needs args.instrument set to an exact name from library.instruments. book.open needs args.path to a .book file, or args.name such as 52 Limonaire. If library.instruments is empty, library.open uses data/repository relative to the current directory.

To explain the desk, read query target desk. To check a book, read query target checks, then scroll to the first hole. To teach a gesture, highlight the control and leave the book unchanged.
