# Sandbox

Each of `label`, `ports`, and `run` gets a new Lua 5.4 state. The state is dropped when the call returns. Nothing you store in a global survives the next call. The engine does not keep a Lua state on the box.

## Libraries

Loaded: `table`, `string`, `math`, `utf8`, and the base library (`pairs`, `ipairs`, `pcall`, `tostring`, `type`, `tonumber`, `load`, `select`, `error`).

Not loaded: `io`, `os`, `package`, `debug`.

Removed after the base library is present: `dofile`, `loadfile`.

`load` of a Lua string is still in the base library. A script that should not compile a second chunk is an open decision. Do not rely on `load` for a transformation.

A script cannot read an arbitrary file, start a process, or load a C module. The file it may read as a book is `book_read`. The file it may read or write as MIDI or KAR is `midi_read` and `midi_write`. The repository it may query is the `repository_*` functions.

## Time and cancel

A script box runs until it returns or throws. Stop in the model editor cancels between boxes, not inside one script. There is no instruction limit on a script box yet.

A book script’s `run` sets an instruction hook. Stop and a 5 second budget both cancel the script, and the book stays unchanged. A script box does not set that hook. Stop in the model editor still cancels between boxes.

## Compiler

mlua compiles a chunk as Lua text. The error names the chunk and the line. Check in the Scripts dock shows that message. mlua does not include a language server or a debugger. The `debug` library stays unloaded, so a script cannot set breakpoints or walk the stack.

## Host calls

A host function locks, copies the value it returns, and unlocks before Lua continues. The script must not assume it shares a live book with the window. `book_active()` is a snapshot.

## `print`

`print` is replaced by the engine. During `run` it records a line. During `label` and `ports` it does nothing. Do not replace `print` if you want the console to see the text. A replacement lasts only for that call.
