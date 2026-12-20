# Scale editor component

[Index](README.md). The scale being edited is defined in [Objects and files](objects.md). Two hosts open this same panel: the scale window ([F-39](scales.md)) and the scale page of the instrument editor ([F-71](scales.md)).

The component edits one scale. It does not open a file, save a file, print, or export a picture. The host passes the scale in and writes version 6 when the user saves ([F-06](objects.md)). Each accepted edit replaces the scale at once. The component does not keep an undo stack. When the host replaces the scale, the panel shows that scale, including a field the user was typing.

The right-to-left flag has no control. An edit leaves it as it was.

A note is shown as its name and its MIDI number together, `C5 (60)`. MIDI 60 is `C5`. A stored state is shown as **Not set**, **In progress**, or **Completed**. Those three store an empty state, `INPROGRESS`, and `COMPLETED`. A state that is none of those is shown as stored and stays in the list.

## Screen

The panel is a strip of tabs, one aspect at a time. Each block on a tab has a title and one sentence that says what it is for. The list of tracks and the form of the selected track sit side by side when the panel is wide enough, and one under the other when it is not. A control that cannot run stays on the screen and is disabled. The hover text says why.

An edit the scale refuses is a banner at the top of the panel, above the tabs. The banner names the problem and what to do. The previous value stays in use. A successful edit clears the banner. After a run of notes is added, the same place says how many notes were added and from which note.

The tabs, from left to right:

1. **Scale.** Name and notes. A line under them says how many tracks the scale has. **More about this scale** sits under that block, closed until the user opens it. Contact, state, rendering name, inverted view, and the free properties. The book window uses the inverted-view flag to place the reference edge at the start of the strip: on puts that edge at the bottom, off leaves it at the top. The scale drawing uses the same flag. It does not need the contact, the state, the rendering name, or the free properties to draw the strip. **Add property** stays disabled until the new name is not blank. The instrument editor also puts the scale-file actions on this tab.
2. **Paper.** Width, first-track offset, distance between tracks, perforation width, and speed. Lengths are millimetres. Speed is millimetres per second.
3. **Checks.** Minimum hole length and minimum gap. Each one is off until the user turns it on. The book window reports holes that break a limit that is on ([F-04](objects.md)).
4. **Pipe stops.** One block per group. The group has a name, then its stops. A stop has a name and a **Register** mark. That mark is the register-controlled stop in [Objects and files](objects.md). **Add stop** adds a stop to that group. **Remove group** sits under the stops. **Add pipe-stop group** sits after every group and stays disabled until the new name is not blank.
5. **Tracks.** The scale drawing, then **Insert empty track** and **Remove track**, then the list, then the selected track. **Add several notes** is its own block under the list. The drawing is the paper at its millimetre size: at zoom 1, one millimetre of the scale is one millimetre on a 96 dpi screen. The left half writes the name, the paper measures, the speed, the pipe stops, and the hole limits. The right half draws each track as a band of the perforation width, labelled with its number, its kind, and for a note the name, the MIDI number, and the pitch in hertz. The reference edge is marked. An arrow shows the direction the book moves. Pointing at a track on the right half highlights it. Clicking it selects that track in **Tracks**. **Zoom in**, **Zoom out**, **Fit**, the zoom slider, and Ctrl with the wheel change the drawing size.

An empty list says what to do next. No groups yet points at **Add pipe-stop group**. A group with no stops says so. No selected track asks for a row in the list.

## Tracks

Track 0 is the first row of the book. The list numbers every track and names its kind. A note or a percussion also shows `C5 (60)`. A register-on track shows its group and its stop. A register-off track shows its group.

Selecting a row, or clicking that track on the scale drawing, opens that track. The form titles it with its number and offers the kind:

| On the form | What is stored |
|---|---|
| Empty | An empty track. The form says the track has no holes |
| Note | A MIDI note, and a pipe-stop group or **None** |
| Percussion | A MIDI note, an optional delay, and an optional length |
| Register on | A register start: group, stop, optional length, optional delay. The form says it turns that stop on |
| Register off | A register reset: group, optional length, optional delay. The form says group `ALL` turns every stop off |

**Delay** is the retard: millimetres of paper before the hole takes effect. **Length** is how long the hole stays open, in millimetres. Each is off until the user turns it on.

**Insert empty track** inserts an empty track after the selected one, or at the end when none is selected. It is disabled at 300 tracks.

**Remove track** removes the selected track and selects the track that takes its place. It is disabled when no track is selected, and when the scale has only one track.

**Add several notes** appends note tracks at the end, one per step from the starting note. The user sets the first note, the count, and a pipe-stop group or **None**. The button is disabled at 300 tracks. The run stops at 300 tracks or at MIDI 127, and the notice says it stopped short. A run that cannot add a note asks for a lower starting note.

## Refusals

The scale keeps the previous value.

| What was attempted | What the banner says |
|---|---|
| A blank name | The scale needs a name. Type one to keep this change. Leaving the name field restores the previous name and clears this banner |
| A width, offset, perforation, inter-track distance, or speed that is not greater than zero | That measure must be greater than zero. The previous value is still in use |
| A scale with no tracks | A scale needs at least one track |

The paper fields do not offer a value that is not greater than zero. Remove and insert stay disabled at the track limits above, so those banners are the fallback when an edit arrives another way.
