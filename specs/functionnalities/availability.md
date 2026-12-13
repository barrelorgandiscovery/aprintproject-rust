# Availability

[Index](README.md). This is what a person can reach in APrint Studio **2022.12.1384**, in the bundle built on 5 December 2026. The result of each function is in the document that owns it. The First cut and Later marks live there and in [Rules](../00-rules.md). This page only says whether this build offers the command.

**Reachable** means a menu, a toolbar, a dock, or the first-launch question leads there. **Absent** means this version does not offer it. **Incomplete** means the command is offered and does not produce the result.

## Reachable

| Area | What this build opens |
|---|---|
| Books | New book for an instrument, open `.book`, save, save as, save as the 2010 namespace, several books at once |
| View | Pan, zoom, zoom-to-rectangle, fit, time ruler, pipe-stop colors, length, layers, measure |
| Edit | Create and cut, select, copy, paste, delete, space, scale, undo, redo, markers and the marker list |
| Hearing | MIDI and KAR import with `Midi vers {scale}`, play from the playhead, speed slider, stop, rewind, WAV, flat MIDI, Ogg, movie |
| Library | Instrument bundles in `private`, warehouse copies in `bwebrepository`, name filter, scale editor, instrument editor, import a bundle, import a `.gamme` into a bundle |
| Scripts | The four shipped scripts from the book window, the Groovy console, the quick-script list |
| Checks | Short holes and short gaps on the book window. Overlaps and missing notes on a book produced by MIDI import. Missing notes on a book produced by the convert script |
| Machines | Punch and laser wizard, G-code, CAD (DXF and SVG), PerfoCommander as its own program, scan wizard, disk recognition, book-edge recognition, recognition on the open book |
| Agent | The server, only when the process is started with it enabled. Local HTTP on port 9090, or standard input and output |
| Help | Help in the browser, About, send a report, save a report, the label translator |
| Options | Language, appearance, MIDI port |

Print and print preview are buttons on the book window. The model editor and the library search are on the Tools menu and the welcome side of the studio.

## Absent from the menus

| Item | What the sources still contain |
|---|---|
| [F-16](workstation.md) | A reset that would forget the repository path. No shipped scale archive is loaded |
| Change the repository folder | A directory chooser. The menu item that opened it is not installed |
| Synchronize the warehouse from a menu | The download routine. The first-launch question still asks, once, and writes bundles into `bwebrepository` |
| A recognition project browser | An entry point listed so that startup does not load it |
| MP3 | An export button that is built and never added. The encoder throws and writes no file |
| Semitone transpose on the book | Transposition is the MIDI translator and the convert script |

## Defects of this build

These are what this build does. The function documents state the result to match, and these defects are not that result.

- The Ogg export reads the WAV from the first byte, so the file header is encoded as sound. [F-36](hearing.md) is the audio of the WAV export.
- Save as the 2010 namespace leaves the dirty mark set. [F-11](objects.md) clears that mark for a save of the current format.
- The scale tool’s factor is the release position divided by the press position. A press at the origin has no factor. [F-66](book.md) states the multiplication for a press that has a position.
- Snapping a new marker moves the guide line and stores the click time. [F-69](book.md) stores the marker at the click.
- The space tool’s preview draws holes that are already open at the press. The edit moves holes and events whose start is at or after the press. [F-65](book.md) states the edit.
- When playback reaches the end, the Play button stays on Stop until it is clicked. [F-33](hearing.md) is play, stop, and rewind.
- The Layers menu’s tempo checkbox also shows and hides the markers, and the marker checkbox is not added to that menu. [F-21](book.md) and [F-69](book.md) are independent layers.
