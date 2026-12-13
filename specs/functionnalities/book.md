# Book window

[Index](README.md). The objects being edited are defined in [Objects and files](objects.md). Hearing uses the playhead defined here.

This window is the editor for one book. It shows the strip, hears the holes, selects and edits them, and moves along the book. Time runs from left to right, in millimetres on the strip and in microseconds on the holes. The width of the strip, across the tracks, runs vertically. The scale’s inverted-view flag flips which edge is track 0. The same flag names the reference edge: on, that edge is the bottom of the view; off, it is the top.

The window has four bars, shown or hidden from a Toolbar menu: view, playback, export, and editing. A marker bar sits with them. One tool is active at a time, and clicking the active tool turns it off. While the button is down, the tool draws its gesture on the book. The middle button always pans along the book and leaves the playhead where it is. The wheel scrolls across the tracks. Shift and the wheel scroll in time. Ctrl and the wheel zoom by two about the point under the cursor.

The press track is the nearest track axis. A press that falls outside the tracks is ignored. Screen position becomes millimetres, then microseconds with the scale speed, truncating toward zero.

## View

| Id | Function | Slice |
|---|---|---|
| F-20 | Show the book. Toolbar: pan, zoom in, zoom out, zoom to a dragged rectangle, and fit the strip to the window. A label shows the length in metres, to two decimals | First cut |
| F-21 | Show time along the book in minutes and seconds | First cut |
| F-24 | Color the tracks by pipe-stop group | First cut |
| F-25 | Show the pitch-color overlay (one color per note name). This overlay is not written into the file | First cut |

Pan follows the horizontal drag and also places the playhead. Zoom in shows half the previous length of book. Zoom out shows twice that length. Both change the time scale only. Zoom-to-rectangle fits the dragged box, then steps slightly back and centers it. Fit places the strip’s width, plus 2 mm of margin on each side, into the height of the window and leaves the time position where it was. A book can be many metres long. Showing that whole length in the window would draw the holes too small, so fit keeps the tracks at that height and time is scrolled. While the book is playing, the view keeps the playhead in the center, as [F-33](hearing.md) states.

A Layers menu shows or hides the time ruler, the track lines, the pipe-stop colors, the markers, the barlines, the tempo events, the registration, and the errors. The time ruler and the error layer follow a saved preference. Pipe-stop colors, barlines, tempo events, and registration start hidden. Markers and track lines start shown.

The reference edge is drawn at the start of the strip: a short stroke on that edge, an arrow pointing at it, and the word Reference. The scale’s inverted-view flag puts the reference on the bottom. When the flag is off, the reference is the top edge. The View menu shows or hides this mark. That choice is a saved preference, and it starts shown. Scrolling away from the start takes the mark with the strip.

A photograph of the carton can sit behind the holes ([F-73](recognition.md)). Editing, selection, and hearing keep working on the book. Only the tiles under the window are decoded ([F-74](recognition.md)).

The time ruler is a blue line every whole second, labeled `minutes:seconds` without padding. Pipe-stop colors are a band at 30% opacity, half a track wide, keyed by the group name: `ACCOMPAGNEMENT` green, `CHANT` red, `CHANT3` cyan, `CONTRECHAMP` blue, `BASSE` dark gray. Any other note group, including `FIORITURE`, is light gray. A register command is orange. A register reset is pink. The pitch-color overlay is the display built by [F-42](scripts.md): twelve layers, notes only, a bar on that track starting 2 mm after the hole.

Holes are drawn by the scale’s rendering. The usual rendering is a white rounded rectangle, red when the hole is selected. A music-box rendering draws circles along the hole. A paper rendering draws punch segments. The tooltip names the track, counting from 1, and the track’s label.

## Playhead

| Id | Function | Slice |
|---|---|---|
| F-68 | Place the playhead by clicking the book. Playback, paste, and the create tool use that position. Rewind clears it and returns the view to the start | First cut |
| F-70 | Play-at-time tool. Drag along the book to move the playhead and hear the holes open at that time. Releasing the button stops the sound and leaves the playhead where the drag ended | First cut |

Any click except the middle button sets the playhead, including a click that starts a tool. The playhead is remembered in millimetres. Rewind does this only while playback is stopped. [F-33](hearing.md) reads the same position.

Play-at-time is a tool on the playback bar, and it works while playback is stopped. The drag sets the playhead to the time under the cursor. The sound is the performance of [F-33](hearing.md) at that instant: the holes that contain the playhead, and no others. Those holes are drawn in the selection color while the button is down. Moving the drag replaces that set. Releasing the button stops the sound, leaves the playhead at the release, and restores the selection from before the drag. A press outside the tracks is ignored.

## Editing

Undo, redo, and clear-selection are buttons on the editing bar. Delete and the clipboard are keys on the book.

| Id | Function | Slice |
|---|---|---|
| F-62 | Create tool, left button. Drag along a track to add a hole. The new hole merges with holes it overlaps on that track. A drag shorter than two screen pixels is ignored. Shift snaps the dragged edge | First cut |
| F-63 | Create tool, right button or Ctrl. The same drag cuts that span out of the holes already on the track | First cut |
| F-64 | Select tool. Drag a rectangle and select the holes inside it. Shift adds to the selection. Ctrl removes from it. A click selects the holes on that track at that instant. A toolbar button clears the selection | First cut |
| F-22 | Select all, copy, and paste | First cut |
| F-67 | Delete or Backspace removes every selected hole, then clears the selection. Events stay. One undo step | First cut |
| F-65 | Space tool. Drag along the book to shift every hole and every event whose start is at or after the press, on every track, by the drag amount | First cut |
| F-66 | Scale tool. Drag to multiply the start and the length of every hole by the release position divided by the press position. Events stay. The selection is ignored | First cut |
| F-23 | Undo and redo from the toolbar. Each toolbar edit is one undo step. Ctrl+Z undoes. Redo is the button | First cut |

Create locks the track under the press. A drag that runs backward is stored as a positive length. Shift snaps the time to the nearest hole start or hole end within 1 mm, on any track. The rubber band shows the unsnapped point. The hole that is written uses the snapped time. Merge and cut use the overlap rule in [F-04](objects.md), on that track only. Merge replaces the intersecting holes with one hole from the earliest start to the latest end. Cut removes a hole it covers, splits a hole it sits inside, and trims a hole it overlaps at one end.

The selection is a set of holes. It does not include events. It stays in place so a later edit can use those holes, including deleting them. Select all is Ctrl+A. Clear selection is Ctrl+Shift+A and the toolbar button. Copy (Ctrl+C) copies the holes and the scale. Paste (Ctrl+V) requires a clipboard from this studio and the same number of tracks. The earliest hole, by time then by track, is placed on the playhead. The other holes keep their time offsets and their track numbers. Overlaps with holes already on the track are left as they fall, and the selection stays as it was. A playhead that has never been set pastes before the origin.

The space tool ignores the selection. A hole that started before the press and is still open stays put. Events at or after the press move by the same amount. The scale tool replaces every hole. A press at the origin has no scale factor.

One undo step restores the holes and the events from before the edit. Redo restores the book from the moment of the undo. A new edit clears the redo stack. Loading a book clears the undo stack and the selection. Saving the current format clears the dirty mark and keeps the undo stack.

While the book is playing, the selection is replaced on each position by the holes that contain the playhead. Stopping leaves that selection as it is.

## Markers

| Id | Function | Slice |
|---|---|---|
| F-69 | Create a marker with a name, move it, and delete it. From the marker list, drag a marker to move the span up to the next marker, or Ctrl-drag to copy that span. Removing a marker from the list deletes that span and closes the gap | First cut |

Create asks for a name. An empty name or a cancelled dialog leaves the book unchanged. The marker is stored at the click time. Move and delete snap the press to a nearby marker. The list edits holes and events inside the span. Each of these edits is one undo step.

## Checks, transpose, measure

| Id | Function | Slice |
|---|---|---|
| F-26 | Transpose a book onto another scale by a track map. A hole with no destination is omitted and reported as a missing note. Events are copied. MIDI import and the convert script are the two commands that do this | First cut |
| F-27 | Find overlapping holes | First cut |
| F-28 | Run the checkers and jump to the time of a chosen error | First cut |
| F-29 | Measure tool on the view toolbar: drag to read a length in millimetres, shown while the button is down | Later |
| F-30 | See the optimized punch path on the book | Later |
| F-31 | Export the printed book as a PDF, one page per slice, at 100% | First cut |

The map used by [F-32](hearing.md) and by [F-44](scripts.md) sends each source track to one or more destination tracks. When several destinations are listed, successive holes on that source track rotate through them. A missing note is drawn at its time on the destination track whose pitch is nearest, when the destination has note tracks.

Overlap uses [F-04](objects.md). Each hole that meets another hole on its own track is listed, so a pair appears twice. This version fills that list when a MIDI file is imported. The book window’s constraint check lists holes that are too short and gaps that are too short, and it asks extensions for further issues. A single click thickens that issue’s outline. A double click scrolls the issue to the center and shows the error layer. The hole selection stays as it was.

The script-console button sits on the editing toolbar once [F-46](scripts.md) exists. The dock, the Lua files, and the undo step are specified in [Book scripts](../07-book-scripts.md). The punch path is [F-49](machines.md). Export PDF is on the File menu and on the export toolbar. Each page is one slice of the book along its length, at 100%, so the sheet can be punched. A carton wider than the page stops the export, which names a taller page that still fits at 100%. Time runs from right to left when the scale says the book moves that way. The page number and the next page sit in the top margin. The reference edge is the top of the sheet. The default paper is A4 portrait. A3, Letter, and landscape are the other page formats. `aprint export-pdf` writes the same file.
