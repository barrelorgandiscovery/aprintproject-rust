# Scripts and search

[Index](README.md).

## Scripts

The original studio runs Groovy on the current book. Quick scripts are files named `.aprintbookgroovyscript` in the `quickscripts` folder of [the application folder](workstation.md). The book window lists them, and choosing one runs it. The four scripts shipped with the installation have these results. A script that changes a book is one undo step on the window that ran it, taken before the script starts. A script that opens a new book leaves the original window as it was.

This studio runs Lua on the open book. The files are `scripts/*.lua` in the repository that holds the instruments, specified in [Book scripts](../07-book-scripts.md). The `quickscripts` folder is not read. The four results below stay menu commands. A person can write the same kind of hole transformation as a Lua file and run it from the book window.

| Id | Function | Slice |
|---|---|---|
| F-42 | Color notes by pitch name on a display layer, without changing the saved book | First cut (the overlay). A script console that does the same is Later |
| F-43 | Scale every hole’s start and length by a factor chosen on a slider, and open the result as a new book on the same instrument. Events are left on the original book | First cut |
| F-44 | Convert the book toward another instrument’s scale and open that book. Notes with no target track are reported. The original book stays | First cut |
| F-45 | Merge overlapping holes on a track, with undo, on the current book | First cut |
| F-46 | Open a console, run a saved quick script on the current book, and undo it as one change | Later |

The console is only required for F-46. The console button is on the [book toolbar](book.md). The pitch overlay of F-42 is the same display as [F-25](book.md). The console edits and runs `scripts/*.lua` from the open repository. Run applies one undo step, or opens a new book and leaves this window as it was. A script that fails leaves the book unchanged. The source, the parameters, and the storage rules are in [Book scripts](../07-book-scripts.md).

**Colors.** No dialog. Twelve layers are added to the window, one per pitch class. Percussion and register tracks are skipped. The bar sits on the note’s track, starts 2 mm after the hole, and is one track-spacing high.

| Pitch | Color | Pitch | Color |
|---|---|---|---|
| C | blue | F# | orange |
| C# | pink | G | magenta |
| D | red | G# | cyan |
| D# | white | A | green |
| E | yellow | A# | gray |
| F | black | B | light gray |

**Tempo.** The slider runs from 1 to 100 and starts at 50. The factor is `0.5 + (slider − 1) / 100 × 1.5`, so the left edge is one half and the right edge is 1.985. The default is 1.235. A factor below 1 is labeled as speeding the book up. Each hole is copied with its start and its length multiplied by the factor, into a new book. Markers, tempo events, and time signatures are not copied. The new book opens on the current instrument.

**Convert.** The user picks a destination instrument. The source scale must have melody notes typed as melody, accompaniment, or bass; otherwise the script stops and explains that. Melody maps onto destination tracks of the same MIDI note in the melody group (`CHANT`), or onto any group when the destination has no melody notes. Accompaniment maps the same way onto `ACCOMPAGNEMENT`. Bass is mapped twice: once by pitch class, then again by exact MIDI note, both onto `BASSE`. Where those two destination tracks differ, successive holes on that source track alternate between them. Percussion and register tracks are not mapped. A note with no destination is omitted and reported. Other unmapped holes are omitted quietly. Events and metadata are copied. The destination’s short-hole and short-gap checks are added to the report. The new book opens on the destination instrument.

**Merge.** No dialog. On each track, holes that overlap or touch become one hole from the earliest start to the latest end. Other tracks stay separate. Events, the title, and the metadata stay. One undo restores the holes from before the merge.

## Search

| Id | Function | Slice |
|---|---|---|
| F-47 | Search books already indexed in the work folder by name, notes, metadata, and instrument, and open a result | Later |

Until a work folder is chosen, the search says none and indexes nothing. Further folders can be added. The index stores, for each `.book` that has metadata: name, scale name, genre, author, arranger, description, the instrument named in the file, and the file location. A book with no metadata is skipped. The query searches all of those texts. An empty query lists the indexed books, up to 500. The result shows the score, the name, the scale, the genre, the instrument, the description, and the path. Opening a result reads that file into a new book window.

## Model editor

| Id | Function | Slice |
|---|---|---|
| F-48 | Open the model editor and run a graph that turns a MIDI file or a book into holes, and can open the result as a new book | Later |

The model editor is its own window, titled **Model Editor**. Tools → Model Editor opens a new one, and so does the Model Editor button on the welcome side. Opening a `.model` file opens a new one and loads that file. Several can be open at once.

The window is a graph. A palette on the left, titled Standard, holds the blocks. They are dragged onto the canvas. A link runs from an output port to an input port, on two different blocks. The output’s type must be acceptable to the input. A link cannot be left hanging, and a block cannot link to itself. One link joins a given pair of ports. Double-clicking a block opens its configuration. Undo, redo, copy, cut, and paste apply to the graph. Zoom in, zoom out, and actual size are on the toolbar.

**File.** New starts from a blank graph, from the MIDI-load template, or from the book-change template. After a template the window checks the graph, and if something is missing it says to complete and configure the model. Open and Save use a file dialog filtered to `.model`. Save adds that extension and asks before overwriting. Close disposes the window. The file is the graph, blocks, links, and configuration included.

**Play.** The toolbar button prints `Execute the Model`, then checks the graph. Each problem is printed as `ERROR IN Model >>` followed by the text, the console is shown, and a message says the model still has errors. The graph does not run. A required input with no link is `Parameter {port} in {block} is not connected`. A block whose configuration is empty or rejected is `Step {block} is not configured`. A concentrator or a distributor with no scale, and an open-book block with no instrument, are not configured.

A valid graph runs in the background, so the window stays usable. Only blocks that lead to a sink are run. A sink is an output terminal, the open-book block, or a script that has inputs and no outputs. A block that leads nowhere is drawn as unscheduled and is skipped; that is not reported as an error. A block runs after every block that feeds it. Blocks at the same depth run in an unspecified order. When several links arrive at one input, the value written last is the one the block sees.

The console is a dock at the bottom, titled Execution Console, with a Clear button. A run prints `Start Model execution`, then `Executing {label}` and `Step {label} executed` for each block, then `End Model execution` and `Model executed in {seconds} s`, with two digits after the point. A failure prints the exception. A cancelled run prints `User Cancel the job`.

**MIDI file.** Label `Midi File Reading`. The required input is a file. The output, Events, is the events the studio’s MIDI reader returns for that file. The block does not choose an instrument and does not open a window.

The standalone `aprint-model-editor` takes `--repository`, a folder of scales and instruments. That folder’s scales are the ones a concentrator or a distributor can use. The window does not choose the folder. Opened from the studio, the editor uses the scales the studio already supplies.

**Concentrator.** Label `Concentrator`, or `Concentrator-{scale name}` once a scale is chosen. The scale is picked from the library. One optional input per track, labeled `Track {n} {track name}`, with `n` starting at 1. The output, Virtual Book, is the holes collected from those inputs. Each hole’s track is the input’s place on the scale, starting at 0, and its start and length are the note’s start and length, in the same microseconds as a book. An input with nothing on it adds no holes. The block does not open a window.

**Distributor.** Label `Distributor`, or `Distributor-{scale name}` once a scale is chosen. The required input, Virtual Book, accepts a book or a list of holes. One optional output per track, labeled `Track {n}-{track name}`, with `n` starting at 1. Each output carries that track’s holes. A hole whose track is outside the scale is not placed on an output.

**MIDI distributor.** Label `Midi Distributor`. The configuration is a first note, a last note, and a channel list. A new block uses 0, 127, and an empty list. The required input is Midi In. One optional output per MIDI note in that range, labeled with the note name the studio shows for that number and the number in parentheses, as in `Do 0(0)` under the French labels. Only note events are kept. Notes outside the range are dropped. The channel list is comma-separated numbers. An empty list accepts every channel. A note on a channel that is not listed is dropped. A list that is not made of numbers fails the block.

**Open a book.** Label `Open VirtualBook in Frame`. One input, a book or a list of holes. The configuration is an instrument name, chosen from the library. An empty name fails the check with `no instrument selected`. Running loads that instrument, builds a new book on its scale from the holes, and opens it in a new book window. Events on an incoming book are not copied. A missing instrument fails the block with `instrument {name} not found`. Nothing on the input opens no window.

**Terminal.** A named value. The configuration is a name, a type, whether it is an entry, and the value. The types are text, an integer, a decimal, yes or no, a scale, a book, a file, and a list of holes. An entry has an output and supplies its value. An output has an input, keeps what arrives, and its label shows the name and the first 20 characters of the value. A file value is a path: it can be typed, or Browse… picks a file and writes that file’s full path into the field. A book value is the same, limited to `.book` files. Run reads that file and the entry supplies the book. An empty path supplies nothing. A path that cannot be read fails the block.

**Script.** Label taken from the script, otherwise `Script Box`. Double-click opens an editor. Its File menu can fill a basic template, or import a `.scriptbox` file. The script names its own ports and returns the outputs by name. Text it prints goes to the execution console. A script that does not compile does not run.

**MIDI-load template.** An entry named `Input Midi File`, a file, linked to Midi File Reading, linked to a MIDI distributor from note 0 to note 127 with an empty channel list. A concentrator with no scale is linked to an open-book block with no instrument. The note outputs are not linked. The check asks for the scale and the instrument.

**Book-change template.** An entry named `Fichier book en entrée`, a file, linked to a script that reads that file as a book. The script’s book output is linked to a distributor with no scale. A concentrator with no scale is linked to an open-book block with no instrument. The distributor has no track outputs until a scale is chosen.
