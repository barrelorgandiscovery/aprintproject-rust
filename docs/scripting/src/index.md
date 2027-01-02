# APrint scripting

Scripts are Lua 5.4. The same engine serves three places.

| Place | What the script is for | Status |
|---|---|---|
| Model editor script box | A graph box. `ports()` names the pins. `run(inputs)` returns outputs. | Bound in the engine. The tutorial uses this. |
| Book console | A file `scripts/*.lua` in the instrument repository. `run(book, parameters)` changes the open book or opens another one. | The studio runs it from the Scripts window. |
| Canvas tool | A file `tools/*.lua`. Pointer and key callbacks edit the open book while the tool is current. | The studio loads it from Lua tools. |

Start with [Lua](tutorial/lua.md), then [Where a script runs](tutorial/where.md), then [A script box](tutorial/script-box.md). When a call fails, the message and what it changes are in [Errors](tutorial/errors.md).

The reference is organized by what you call and what you hold:

- [Functions](reference/functions.md) are the global names, including the constructors `hole` and `holes`.
- [Objects](reference/objects.md) are the values those functions return, and the methods on each one.
- [Creating values](reference/creation.md) is which call produces a hole, a holes list, a book, a scale, or a MIDI file.
- [Book console](reference/book-console.md) is the transformation entry point and the methods it will add.
- [Book tools](reference/book-tools.md) is the canvas-tool entry point.

Search covers the tutorial and the reference. A heading is the Lua name, so a search for `book_read` or `track` opens that entry.
