# Functional review

APrint Studio prepares books (cartons) for barrel organs, fair organs, and music boxes. A book is a strip of holes. Each hole sits on a track and has a start and a length. The scale (gamme) says how wide the strip is, where the tracks are, how fast the strip moves, and which hole lengths are legal. An instrument is a scale plus the sounds used to hear it.

The Java product is about 1,300 main sources across the modules that `settings.gradle` builds. The domain that those screens sit on is small: `Scale`, `VirtualBook`, `Hole`, a handful of events, and `Instrument`. The dry version builds that domain first and hangs screens and machines off it.

Time in the Java model is an integer number of microseconds from the start of the book (`Hole`, `AbstractEvent`). Lengths and positions on the scale are millimetres (`Scale`: width, first-track axis, perforation width, inter-track distance, speed in mm/s). Those units stay, so a file round-trip keeps the same integers.

## Objects

**Book.** Ordered holes, plus events. Events in the current code are a marker (a name), a tempo change (crotchet length in microseconds), and a time signature (numerator, denominator). The book also carries a name, free notes, and metadata used later by search. Holes are indexed per track and in time tiles of 3 seconds (`HoleSpatialIndex`, tile size 3_000_000 µs) so hit-testing and overlap checks stay cheap.

**Scale.** File `.gamme`, text `key=value`, versions 0 through 6. Writing always produces version 6. A track is one of:

- a note (MIDI note, and the pipe-stop group it belongs to, such as melody, accompaniment, bass);
- a percussion (MIDI note, delay and standard length in millimetres);
- a register command: start one stop, or reset a stop group.

Constraints today are a minimum hole length and a minimum gap between two holes on the same track (`ConstraintMinimumHoleLength`, `ConstraintMinimumInterHoleLength`). Pipe-stop groups, a free property map, a contact, a state (`INPROGRESS` / `COMPLETED`), and two view flags (preferred inverted view, book moving right to left) travel with the scale.

**Instrument.** One `.instrumentbundle` (`Instrument`): a name, a scale, the samples grouped by pipe stop, an optional picture, a description, and the MIDI import and export scripts. The link from registers to sounds is `RegisterSoundLink`. Playback hears a SoundFont built from those samples and cached beside the repository. The Java class also builds a Swing thumbnail inside the constructor. The thumbnail is a screen concern. The kernel instrument is the name, the scale, the description, and a handle to the SoundFont bytes.

**Extension (Java).** A jar named `*.extension`, discovered by `ExtensionManager`, exposing `ExtensionPoint`s. The studio window (`APrintNG`) and each book window call those points to add menus, toolbar buttons, and welcome-panel actions. Loaded today: punch (GRBL, laser G-code, CAD export), scan, disk recognition, and recognition from a book window. `APrintRecognitionExtension` is listed and not loaded. `aprint-synth-plugin` is outside the build. The live player is `GervillPlaySubSystemWithRegisterInstruments`.

The dry extension is a crate behind a Cargo feature, registered into the host. The first cut builds the registry and does not add an extension crate. See [Rules](00-rules.md).

## What the user can do

The table follows `spec/description-fonctionnelle.md`. “When” is the phase in [Implementation steps](04-implementation-steps.md).

| Capability | Where it lives today | When |
|---|---|---|
| Open a book, pan, zoom, fit, time ruler | `JEditableVirtualBookComponent`, book frame | Studio view, then editing |
| Select, copy, paste, undo | Book frame; undo clones the whole book | Editing. Undo stores commands |
| Transpose | Book tools | Editing |
| Find overlapping holes | Book tools | Kernel checkers, shown in the studio |
| Check scale constraints, jump to the error | `TooShortHole`, `InterHoleMinLength`, `OverlappingHole` | Kernel, then studio |
| Punch-path optimisation and the punch trajectory | `aprint-machine-control` plan visitors | Punch crate |
| Print and on-screen preview | Java2D printing | On-screen view is the canvas. Paper export is its own step |
| Save, save as, save as 2010 | `VirtualBookXmlIO` writes 2016, and can write 2010 | Formats, as soon as the kernel exists |
| Read XML 2016, 2014, 2012, 2010 | `VirtualBookXmlIO` tries each schema in that order | Formats |
| Import MIDI and KAR, report notes with no track | `MidiFileIO` | Formats, before the GUI |
| Play with the instrument, stop, return to start | Gervill + the book frame | Playback crate, first as a command, then in the studio |
| Play to a MIDI port chosen in options | `MidiDevicePlaySubSystem` | Same `Player` trait, `midir` backend |
| Export WAV | Audio render of the instrument | Playback |
| Export Ogg | Encoded from that render | `vorbis-enc` in playback. MP3 still waits on the LAME license |
| Export a flat MIDI file | `MidiIO` | Formats |
| Export a movie of the scrolling book | `aprint-gui` movies | `aprint-video`: a `.mp4` of AV1 and Opus, or a `.mov` of JPEG frames and PCM |
| Scale editor, print a scale, instrument library | GUI scale and instrument packages | After the book canvas |
| Personal folder of scales and instruments, restore shipped scales, filter the list | `Repository2`, storage managers | Repository crate |
| Sync that folder with the web warehouse | `gaerepositoryclient` | Later HTTP crate |
| Groovy console and quick scripts | `QuickScriptManager`, official scripts under `bundle/` | Built-in commands first, then a Lua console. The files are `scripts/*.lua` in the instrument repository. See [Book scripts](07-book-scripts.md) |
| Model editor (MIDI in, concentrator, distributor, open a window, script block) | `model.Model`, `ModelEditor` | Later `aprint-pipeline`. The operations exist as functions before any graph editor |
| Search books in the work folder | Lucene, `BookIndexing`, `SearchPanel` | Search crate (`tantivy`) |
| Punch / laser / CAD from the book window, and standalone PerfoCommander | `aprint-punch-extension`, `aprint-machine-control-gui` | Punch crate, file export before serial |
| Scan wizard (camera, folder, video, merge a strip) | `aprint-book-scanner`, lazy native bundle ~888 MB | Later scan crate |
| Disk recognition and recognition on a book | `aprint-recognition-extension` (Weka, image UI) | Later recognition crate. Behavior and the bake-off that replaces Weka are in [Recognition](functionnalities/recognition.md) |
| MCP server, off unless enabled | `aprint-mcp`, 33 tools, HTTP SSE on port 9090 | MCP crate: three tools over the session and the desk. No widget walk. See [Agent access](09-agent-access.md) |
| Language, theme, MIDI output, bug report, about, translation helper | Options and help menus | Studio options for language and MIDI port. Bug report and the translation helper wait |

Shipped scripts, rewritten as commands the menus call. Groovy source is not executed.

- **Color the notes.** `Ajouter des Couleurs sur les notes.aprintbookgroovyscript` builds one `GraphicsLayer` per pitch name (C, C#, …) and adds a rectangle in millimetres for each note hole. Layers are a display overlay (`GraphicsLayer` in the editor). They are not fields of `Hole` and they are not in `VirtualBook2016.xsd`. The studio draws the same overlay from the scale’s MIDI note. Nothing is written into the book file.
- **Tempo, convert to another scale, merge overlapping holes.** These change the book, so they are kernel commands.

## File compatibility

This is a requirement, because the dry program has to open the libraries people already have.

| Format | Read | Write |
|---|---|---|
| `.gamme` versions 0, 1, 2, 3, 4, 5, 6 | yes | version 6 |
| Book XML namespace `…/virtualbook/2016` | yes | yes, the normal save |
| `…/virtualbook/2014`, `2012`, `2010` | yes | 2010 only, as “save as old version” |
| MIDI / KAR | yes | flat MIDI export |
| Punch plan XML (`…/punch/2020`) | with the punch crate | with the punch crate |
| SoundFont 2 heard for an instrument | the cache built from the bundle | the cache, rewritten when samples, ranges, loops, or percussion samples change |
| `.bookimage` (zip of `image_NNNN.jpg` tiles) | with the recognition work | when a photograph is stored as a strip. The `.book` file does not contain it |

Schemas live in the Java tree at `aprint-core/specifications/` (`VirtualBook.xsd`, `VirtualBook2012.xsd`, `VirtualBook2014.xsd`, `VirtualBook2016.xsd`, `Metadata.xsd`, `PunchPlan.xsd`). The Rust readers are written against those files and against fixtures, not generated from XMLBeans.

A round-trip test compares domain values (holes, events, scale fields). It does not compare XML bytes. The Java writer is XMLBeans and its whitespace is not a contract.

## Behavior the Rust model settles

These are facts about the Java code that the kernel is designed around. They are listed so the port does not copy an accident.

- `AbstractEvent.shift` mutates a timestamp while the event can sit in a `TreeSet` ordered by that timestamp. The Rust book stores events in a map keyed by `(time, id)`. Changing the time removes the entry and inserts it again.
- `VirtualBook.equals` compares the scale and the metadata by pointer, because those types have no value equality. `Scale` and `Book` in Rust compare by value.
- Undo (`GlobalVirtualBookUndoOperation`) copies every hole and clones every event on each snapshot. The studio pushes a command (add hole, move hole, delete, paste, transpose) onto a stack.
- `GervillPlaySubSystem.stop` and `MidiDevicePlaySubSystem.stop` call `Thread.stop()`. The live Gervill player already uses a flag. Playback stop is a flag.
- `Instrument` renders a thumbnail through `ScaleComponent`, which is Swing and lives in `aprint-core`. Pictures are drawn by the studio.
- `SoundSample` and related types release files from `finalize()`. Rust types release in `Drop`.
- Extension jars can be constructed twice, and the class loader is not closed. The binary registers each extension once.
- MCP tools such as `get_component_property` walk Swing fields. The Rust server exposes the session and the desk: books, scales, instruments, playback, scripts, search, named windows, and a highlight on a named control. It does not walk widgets. A picture of a named window confirms the desk.
- `VirtualBookXmlIO` and `ScaleIO` have no round-trip tests in `src/test`. The formats crate exists to hold those tests.

## Left for a later decision

Scan, recognition, the model editor, the online warehouse, MP3 export, native print dialogs, and a dynamic plugin loader (the Java `.extension` jars) are real features of the current studio. They are named in the crate layout so they have a place. They are not on the path to the first studio described in the [index](README.md). Ogg and the movie export are in place. A `.mp4` is AV1 and Opus. A `.mov` is JPEG frames and PCM. The commands are in [Hearing and exchange](functionnalities/hearing.md).
