# Lua

Scripts in APrint are Lua 5.4. This page is the language: what it is, where professional software uses it, why the studio embeds it, and how it differs from JavaScript. Reading a book or a MIDI file starts at [Where a script runs](where.md).

## A language for a host

Lua is a small programming language made to live inside another program. That program is the host. The host creates a Lua state, registers the functions the script may call, runs the script, and discards the state. APrint is that host. The script does not launch the studio, and it does not see the window.

The language was written in 1993 at PUC-Rio by Roberto Ierusalimschy, Luiz Henrique de Figueiredo, and Waldemar Celes. The name is the Portuguese word for moon. The implementation is a C library. This studio embeds Lua 5.4.

A script here is one chunk of text. The engine calls `label`, `ports`, or `run`, each in a new state. A name stored in a global is gone on the next call.

## In professional software

Lua is the part a person can change without rebuilding the product. The product stays in C, C++, Rust, or another systems language. The script describes a rule, a screen, a filter, or a level. The host keeps the files, the devices, and the window.

| Domain | What Lua does there |
|---|---|
| Games | World of Warcraft addons, Factorio, and Garry's Mod are written against a Lua host. Roblox uses Luau, a dialect of Lua. |
| Servers and networks | Redis runs server-side scripts in Lua. nginx does the same through OpenResty. The Kong and Apache APISIX gateways are built on that. Nmap’s scripting engine is Lua. HAProxy runs Lua actions. |
| Applications | Adobe Lightroom, Wireshark dissectors, Neovim, and VLC extensions are Lua. |
| Publishing | Wikipedia runs Lua on MediaWiki (Scribunto). LuaTeX embeds Lua in TeX. Pandoc filters are Lua. |

Those products embed their own Lua, often Lua 5.1 or LuaJIT, and their own functions. A snippet copied from one of them does not run in a script box. What transfers is the shape of the language: tables, `local`, and the colon call. Integer division with `//`, and integers as a kind of number, belong to Lua 5.3 and 5.4. This studio is 5.4.

## Why the studio embeds it

The scripts in this studio are short. They name the pins of a box, read a book or a MIDI file, build holes, and sometimes ask the host to open a book. Lua is built for that guest role, and the engine uses it as follows.

- The host owns the process. Each of `label`, `ports`, and `run` gets a fresh state, then the state is dropped. [Where a script runs](where.md) is that contract.
- The host chooses the libraries. Loaded libraries are `table`, `string`, `math`, `utf8`, and the base library. `io`, `os`, `package`, and `debug` stay out, so a script has no general file system and cannot start a process. Books go through `book_read`. MIDI and KAR files go through `midi_read` and `midi_write`. The list is the [sandbox](../reference/sandbox.md).
- One structure, the table, is both the list and the record. `ports()` returns an array of tables. `run` returns a table of output names. Hole lists are arrays that start at 1.
- A function can return several values. `local punched, missed = midi_holes(song, scale, 0)` keeps the holes and the notes that matched no track.
- A book, a scale, a hole, and a MIDI file are host values. The script calls `book:holes()` and reads the result. It does not rewrite the value it was given.
- A book script can be stopped. Its `run` sets an instruction hook, and a five-second budget cancels the call. The [sandbox](../reference/sandbox.md) states which calls set that hook.

## Beside JavaScript

JavaScript is the language of a page and of Node. It can be embedded, and the host then carries a large runtime and a large default library. Lua is the smaller guest: the host decides which libraries exist. Both languages are dynamically typed, both treat functions as values, and both collect unused memory. The rows below are the differences that change a script.

| | Lua | JavaScript |
|---|---|---|
| First index | `1`. `notes[1]` is the first hole. `for i = 1, 4 do` includes `4`. | `0`. `notes[0]` is the first element. `i < 4` stops before `4`. |
| Container | A table is the array and the map. `{ name = "file" }` uses `=`. | Arrays, objects, `Map`, and `Set` are separate. `{ name: "file" }` uses `:`. |
| Absent | `nil`. A missing field is `nil`. | `undefined` for a missing field, `null` for an explicit empty. |
| False values | `nil` and `false`. The number `0` and `""` pass an `if`. | `undefined`, `null`, `0`, `""`, `NaN`, and `false` are falsy. |
| Equality | `==` and `~=`. `"1" == 1` is false. | `===` and `!==` are the usual pair. `==` coerces. |
| Logic | `and`, `or`, `not` | `&&`, `\|\|`, `!` |
| Blocks | `function` … `end`, `then`, `do` | Braces |
| Comment | `--` to the end of the line | `//` to the end of the line |
| Join text | `..` | `+`, or a template string |
| `//` | Integer division. `7 // 2` is `3`. | A comment. The `7` is the whole expression. |
| Method call | `book:holes()` passes the book as `self`. `book.holes()` does not. | `book.holes()` sets `this` when called that way. |
| Return | Several values. `local a, b = f()` | One value. Several results are an array or an object. |
| Names | `local n = 1` is local. A bare `n = 1` is global. | `let` and `const`. A bare assignment is an error in strict mode. |
| Numbers | Integers and floats are both numbers. | One number type, plus `BigInt`. |
| Modules | This engine loads no `package` and no `require`. The script is one chunk. | `import` / `export`, or `require`. |
| Waiting | The engine runs the call until it returns. | Promises and `async` / `await` on an event loop. |
| Failure | `error` and `pcall`. A host call that fails raises a message. | `throw` and `try` / `catch`. |

On an integer port, a float is an error. `1` is an integer. `1.5` is not. `math.floor` is available. The port rule is in [Port types](../reference/types.md).

A count of four holes, in the shape each language expects. The engine runs the Lua.

```lua
local made = {}
for i = 1, 4 do
    local start = (i - 1) * 500000
    made[i] = hole(0, start, 400000)
end
```

```javascript
const made = [];
for (let i = 0; i < 4; i++) {
    const start = i * 500000;
    made[i] = hole(0, start, 400000);
}
```

`print(...)` is the model-editor console during `run`. There is no `console`, no `fetch`, and no `document`. The functions a script may call are the [reference](../reference/functions.md). A failed call and `pcall` are in [Errors](errors.md).
