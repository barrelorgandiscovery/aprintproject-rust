# Where a script runs

A script does not see the window. It sees a fresh Lua state, the functions in the [reference](../reference/functions.md), and the values you pass in. `print` during `run` is the execution console of the model editor, one line per call, arguments joined by a tab.

Three entry points share that state.

## Model editor

Double-click a script box. The source is the file you are editing in that box. It is stored in the `.model` graph, not in the instrument repository.

The engine calls three functions, each in a new state. A global set in one call is gone in the next.

| Function | When |
|---|---|
| `label()` | The box title. Optional. Empty becomes "Script Box". |
| `ports()` | The pins. Required before the box can run. |
| `run(inputs)` | The graph runs the box. `inputs` is a table of the connected input names. |

`print` during `label` or `ports` is discarded. `print` during `run` is kept.

## Book console

The book window will edit files in `scripts/` next to the instrument bundles. The file name, without `.lua`, is the name in the list. The engine calls `title()`, `parameters()`, and `run(book, parameters)`.

The studio runs it from the Scripts window. The contract is the [book console reference](../reference/book-console.md). A script box does not receive `book`, `parameters`, `selection`, or `instrument` as globals.

## Canvas tool

A file in `tools/` stays loaded. The canvas calls `mouse_moved`, `mouse_released`, `key_typed`, and `paint`. The contract is the [book tools reference](../reference/book-tools.md). The tutorial [A canvas tool](lua-tool.md) writes a punch die.

## What both can call

Every function in [Functions](../reference/functions.md) is registered for a script box and for a book script. The objects those functions return are read-only. A script builds a new hole list. It does not change a hole it was given.
