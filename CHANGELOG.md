# Changelog

## Moving to the next studio

The studio in use today is [APrint Studio](https://github.com/barrelorgandiscovery/aprintproject) **2022.12.1384**, the Java application. This repository is APrint Studio NG, the next version of that program: a new generation, tested and built with AI. A `.book` file and an `.instrumentbundle` open here as they do there. The steps below are the move, when you choose to make it.

Punching, the online instrument warehouse, and search across the library are still ahead. Keep the Java studio until a book you care about opens, plays, and saves in this one.

## 1. Install

The new studio is one archive. Unpack it and start the program.

1. Take the archive for your computer. Releases cover Linux (x86_64), Windows (x86_64), and macOS (Apple Silicon). A tag `v*` on this repository attaches those archives to a GitHub release.
2. Unpack it. The folder holds five programs, `README.md`, `LICENSE`, and `data/repository`.

   | Program | What you start it for |
   |---|---|
   | `aprint-studio` | The window: books, instruments, hearing |
   | `aprint` | The same books from a terminal: check, play, and export WAV, Ogg, MIDI, a movie, and a PDF |
   | `aprint-model-editor` | The model graph on its own |
   | `aprint-recognize` | A carton picture from a terminal |
   | `aprint-recognize-gui` | The recognition window |

3. Start `aprint-studio`. On Linux the program uses ALSA (`libasound.so.2`), which a desktop already has.
4. The first screen asks you to create a book from the File menu, or to open a book or an instrument folder.
5. **File → Open instrument folder…** points at the folder that already holds your bundles. The unpacked `data/repository` is there when you want the scales shipped with the program. **Open recent book…** and **Open recent instrument folder…** reopen a path from an earlier session.
6. **Language**, on the right of the menu bar, chooses English, French, Dutch, or German. The studio remembers that choice.

The model editor and the recognition window are also under **Tools**, so the first session can stay inside `aprint-studio`. Building from source is in the [README](README.md), for a machine that has a Rust toolchain.

## 2. The window

The book stays the main surface. The menus and the two toolbars are the controls you use on it.

### Menus

| Menu | What it holds |
|---|---|
| **File** | **New book…**, **Open book…**, **Open recent book…**, **Save**, **Save as…**, **Save as 2010…**, **Import MIDI…**, **Export WAV…**, **Export Ogg…**, **Export movie…**, **Export PDF…**, **Open instrument folder…**, **Open recent instrument folder…**, **Preferences…** |
| **Edit** | Undo, redo, select all, delete, copy, paste, **Merge overlaps**, **Transpose…** |
| **View** | **Fit**, **Reference edge**, **Color by pipe stop**, **Color by pitch** |
| **Tools** | **Instrument editor…**, **Model Editor**, **Recognition** |
| **Language** | English, French, Dutch, German |
| **About** | The version, and **Help** |

**File → Preferences…** shows or hides the words beside the toolbar icons. A hidden word stays when the pointer rests on the icon. Menus always keep the word. Its **Assistant** page also starts the MCP server with the studio, for an assistant outside the program; it is off until you tick it.

### The book

The canvas is the carton. Each band is one track, colored by its pipe stop. The ruler along the carton is time. Play starts from the playhead.

The editing toolbar, from left to right:

| Control | What you do with it |
|---|---|
| **Pan** | Drag to move the view. |
| **Create** | Drag along a track to add a hole. The other button cuts that span. |
| **Punch** | Click to punch a hole. **+** and **−** change the width. |
| **Select** | Drag a rectangle around the holes you want. |
| **Space** | Drag to insert or close a gap. Holes at or after the press move. |
| **Scale** | Drag to stretch every hole’s start and length on this book. |
| **Zoom** | Drag a rectangle to zoom in. Hold Shift to zoom out. **Zoom in**, **Zoom out**, and **Fit** sit beside it. |
| **Undo**, **Redo**, **Clear selection** | One edit at a time. Clear selection leaves the holes where they are. |
| **Script** | Opens the Lua dock under the book. See [Scripts](#3-scripts-are-lua). |

**Issues** sits beside the book. A row is a hole that is too short, a gap that is too short, or two holes that overlap on the same track. Choose a row and those holes are the ones on screen. **Edit → Merge overlaps** joins holes that overlap or touch, as one undo.

The hearing toolbar is the filled **Play** button, then **Rewind** and **Stop**. The clock next to them is the playhead. **Play at time** is a tool: drag along the book to hear the holes open at that moment, and release to stop. Play, stop, and rewind need an open book. Rewind waits until playback has stopped. While the sound of a long book is being prepared, the window stays usable and **Preparing audio…** shows the progress beside the clock. **Stop** cancels it.

**File → Export PDF…** writes the printed book, one page per slice, at 100%. One millimetre on the page is one millimetre of the carton, so the sheet can be punched. When the carton is wider than the page, the window names a taller paper and leaves the file unwritten. The default page is A4 portrait. A3, Letter, and landscape are the other formats. `aprint export-pdf` writes the same pages. **Export WAV…**, **Export Ogg…**, and **Export movie…** sit on that same menu. The movie is the book scrolling while it plays.

### The instrument

**Tools → Instrument editor…** opens the bundle on its own. Five pages, in this order:

| Page | What you edit |
|---|---|
| **General** | The name, and the picture of the organ. |
| **Scale** | The paper speed, the pipe stops, and the tracks. Saving the instrument writes this scale into the bundle. |
| **Sounds** | Which recording plays each note. A sample covers a span of the keyboard. The line under the page name says the stop you are editing. |
| **Drums** | One recording for each percussion note on the scale. |
| **Scripts** | The import and export texts stored inside the bundle. Saving the instrument writes them back. |

**File → New book…** builds a book on the scale of an instrument from the open folder. The title, author, arranger, and genre are stored with the book. The instrument file stays as it is.

### The model editor

**Tools → Model Editor** opens a graph. A palette on the left holds the boxes. Drag a box onto the canvas and link an output to an input. Double-click a script box to edit its Lua. **File** there starts a blank graph, a MIDI-load template, or a book-change template, and opens or saves a `.model` file.

## 3. Scripts are Lua

Book scripts, canvas tools, and model-editor script boxes are Lua 5.4. The same engine runs all three. The reference and the tutorial are the [scripting guide](https://barrelorgandiscovery.github.io/aprintproject-rust/en/). The site opens the [French book](https://barrelorgandiscovery.github.io/aprintproject-rust/) first.

A Groovy quick script (`.aprintbookgroovyscript` in the Java studio’s `quickscripts` folder) stays where you left it. This studio reads `scripts/*.lua` in the instrument folder, beside the bundles.

Jobs that used to be a shipped Groovy script are commands on the book window:

| What the old script did | Where it is now |
|---|---|
| Color the notes by pitch | **View → Color by pitch** |
| Merge holes that overlap | **Edit → Merge overlaps** |
| Stretch every hole in time | **Scale** on the editing toolbar |
| Transpose | **Edit → Transpose…** |

A script you wrote yourself is rewritten once. Open a book, open the instrument folder, and press **Script** on the editing toolbar. The dock along the bottom is the whole console:

1. The source is the Lua you are editing. The list of saved scripts is a narrow column beside it.
2. Fields appear when the script declares `parameters()`. They sit with the source.
3. **Run** is the filled button. It applies the text in the editor, including edits you have not saved, as one undo on the open book. A script that fails leaves the book as it was. **Save** writes `scripts/<name>.lua`. **New** clears the editor and leaves the files on disk alone.
4. Output is under that row: the `print` lines, then the error when the run failed.

A book script has this shape. The copy shipped in `data/repository/scripts/Shift holes.lua` moves every hole by one second:

```lua
function title()
    return "Shift holes"
end

function parameters()
    return {
        { name = "shift_us", label = "Shift", type = "integer", default = 1000000 },
    }
end

function run(book, parameters)
    local shifted = {}
    for _, note in ipairs(book:holes()) do
        shifted[#shifted + 1] = hole(
            note:track(),
            note:start() + parameters.shift_us,
            note:length()
        )
    end
    return { replace_holes = shifted }
end
```

`run` returns `{ replace_holes = ... }` to replace every hole, or `{ replace_selection = ... }` to replace the holes that were selected. Times are microseconds. Track 0 is the first track. The title, the events, and the metadata stay. Undo restores the holes from before the run.

Two more examples sit beside that file: `Short holes.lua` lengthens holes under a minimum in millimetres, and `Merge overlaps.lua` is the same join as **Edit → Merge overlaps**.

A script box in the model editor is the other entry point. It declares `ports()` and `run(inputs)`, and the source is stored in the `.model` file. A book script’s `run(book, parameters)` is the entry point of the dock. The [guide](https://barrelorgandiscovery.github.io/aprintproject-rust/en/) says which names each place can call.

A canvas tool is a third entry point. **Tools → Lua tools** edits `tools/*.lua` in the instrument folder. **Use** loads that Lua onto the open book. The canvas then calls `mouse_moved`, `mouse_released`, `key_typed`, and `paint`. Each edit is one undo. The shipped `data/repository/tools/Punch.lua` punches on a left click, fills on a right click, and changes width with plus and minus. Saved tools also appear as modes on the editing toolbar. A callback copies the book and the scales already in memory. It does not reopen the instrument bundles. `paint` can draw a hole contour, a label, a line, a rectangle, or a circle on the book for that frame.
