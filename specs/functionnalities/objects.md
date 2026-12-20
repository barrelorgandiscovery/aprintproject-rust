# Objects and files

[Index](README.md). Time on a book is an integer number of microseconds from the start. Lengths and positions on the scale are millimetres. Speed is millimetres per second. `time_mm = time_µs × speed / 1_000_000`, and the reverse conversion truncates toward zero.

## Purpose

APrint Studio prepares books (cartons) for barrel organs, fair organs, and music boxes. The user builds a virtual book, listens to it on an instrument, checks it against that instrument’s scale, then prints, punches, or cuts it.

The physical book is a strip. Holes on the strip command notes, percussion, or registers. The scale says which tracks exist, where they sit, how fast the strip moves, and which hole lengths are legal.

| Id | Function | Slice |
|---|---|---|
| F-01 | Create a book for one instrument, then hear it, check it, and save it. New book asks for the instrument and shows that instrument’s definition. The book’s scale is that instrument’s scale | First cut |
| F-02 | Print, punch, or cut that book | Later |

## Book

A book is an ordered set of holes plus events.

- A hole belongs to one track and has a start and a length, both in microseconds. The edits are the [book window](book.md) tools: create, cut, delete, paste, space, and scale.
- An event is a marker (a name), a tempo change (crotchet length in microseconds), or a time signature (numerator, denominator).
- The book has a title, free notes, and metadata: author, arranger, genre, designed instrument, description. Editing the title in the book window marks the window dirty. After the book is created, the side panel **This book** edits those fields. The description is the arrangement brief for the wished listening: the target organ, the jeux, the register plan, and techniques such as octaves, picked notes, and ligatures.
- Two holes on the same track overlap when it is false that one lies strictly after the other. A hole that ends on the same microsecond the next one starts overlaps.
- A hole is too short when its length in millimetres is strictly below the scale minimum.
- A gap is too short when another hole on the same track intersects the window that starts one microsecond after the hole and lasts `mm_to_time(minimum − minimum × 0.01)`.

| Id | Function | Slice |
|---|---|---|
| F-03 | Keep holes, events, title, notes, and metadata on one book | First cut |
| F-04 | Report holes that are too short, gaps that are too short, and overlaps, with the 1% gap rule and endpoint contact | First cut |

## Scale

A scale is the text format of a `.gamme` file. The same text is stored inside an instrument bundle under the extension `.scale`. The [scale editor component](scale-editor.md) edits that scale. Saving from the scale editor writes version 6.

- It has a name, a width, the first-track axis, the perforation width, the distance between tracks, a speed, and one definition per track. A missing track index is an empty track.
- A track is a note (MIDI note and optional pipe-stop group), a percussion (MIDI note, optional delay and standard length), a register start (group, stop, optional delay and length), a register reset (a group, or `ALL`), or an empty track.
- Pipe-stop groups have names and a list of stops. A stop may be marked register-controlled. Only those stops are latched and cleared by the book’s register holes, and only those stops have a `{group}-{stop}` preset. A note track can name the group it belongs to. The names used by the shipped conversion are melody (`CHANT`), accompaniment (`ACCOMPAGNEMENT`), and bass (`BASSE`).
- Constraints are a minimum hole length and a minimum gap, both in millimetres. Those are the only constraints the file can store.
- It also carries a free property map, a contact, a state (`INPROGRESS` or `COMPLETED`), a text note, a rendering name, and two view flags: preferred inverted view, and the book moving from right to left. The inverted view flips which screen edge is track 0, and it names the reference edge: on, that edge is the bottom of the view; off, it is the top. The book window draws that edge at the start of the strip. The right-to-left flag is stored and the book window still draws time toward the right.
- Versions 0 through 6 open. Saving writes version 6.
- In versions 0 and 1 the note label is the MIDI number. From version 2 on, the label stored in the file is one octave below the MIDI number kept on the track. MIDI 60 is the label `C5` in the editor and `C4` in the file.

| Id | Function | Slice |
|---|---|---|
| F-05 | Open a `.gamme` of version 0, 1, 2, 3, 4, 5, or 6, including the octave rule. The same text opens from inside an instrument bundle | First cut |
| F-06 | Save a scale as `.gamme` version 6. Saving an instrument writes the same text into the bundle | First cut |

## Instrument

An instrument the studio loads is one `.instrumentbundle` file in the [repository](workstation.md). That file is a zip. It holds the scale (the same text as a `.gamme`, under the extension `.scale`), the samples used to hear it, a picture, a name, a description, and the MIDI import and export scripts written for that instrument. The picture is only for display. [Hearing and exchange](hearing.md) runs those scripts on import and on flat MIDI export.

Note recordings are grouped by pipe stop, using the groups and stops named on the scale.

- The group key is `DEFAULT`, `{group}-DEFAULT`, or `{group}-{stop}`. `DEFAULT` sounds on every note. `{group}-DEFAULT` sounds on every note of that group. `{group}-{stop}` sounds only while [hearing](hearing.md) has that stop latched.
- A sample is a WAV. It has a name, a MIDI root note, and an optional loop (start and end). A sample with no loop is legal. The root note and the loop travel in the sample’s file name inside the bundle.
- Each sample is mapped onto a MIDI range, from a first note to a last note.
- Each percussion of the scale can have its own WAV. A percussion sample whose MIDI code is not on the scale is ignored. A percussion code with no WAV is still heard: [Hearing and exchange](hearing.md) plays the General MIDI drum for that code.

Playback uses a SoundFont (SF2) built from these definitions. [Hearing and exchange](hearing.md) states which preset a hole uses, and the timing.

- Melodic presets are bank 0, in this order. `DEFAULT` is program 0. Then each pipe-stop group, in the scale’s order: `{group}-DEFAULT`, then each register-controlled stop of that group, in the group’s stop order, as `{group}-{stop}`. A name with no samples still occupies its program. A sample whose key is not one of those names is left out.
- Each sample becomes a region on the preset of its group key, with that key range, that root note, and that loop when both loop ends are set.
- Percussion samples become one drum preset on bank 128. Its program is the next number after the melodic presets. Each key is the percussion’s MIDI code.
- The generated SoundFont is cached beside the repository, in the folder [F-14](workstation.md) names. Each cached file is named from the bundle and its digest. A valid cache is reused. Changing a sample, a range, a loop, or a percussion sample means the next load builds the bank again. A bundle whose samples cannot be read is left out of the instrument list.

| Id | Function | Slice |
|---|---|---|
| F-07 | Choose an instrument and hear the open book through the SoundFont built from its bundle | First cut |
| F-08 | Edit the samples, their MIDI ranges, the loops, the percussion samples, and the picture, and save them back into the bundle. The editor is [F-41](scales.md), [F-71](scales.md), and [F-72](scales.md) | Later |

## Extension

An extension adds punch and laser, scan, or recognition. The original studio loads them from installed `.extension` files at startup. The reimplementation loads them at compile time, as described in [Rules](../00-rules.md). Punch, laser, and scan are in [Punch, scan, recognition](machines.md). Recognition is in [Recognition](recognition.md).

| Id | Function | Slice |
|---|---|---|
| F-09 | Run the studio with no extension and with each extension that exists in the build | First cut (registry only; no extension crate yet) |

## Book files

| Id | Function | Slice |
|---|---|---|
| F-10 | Open a book file whose extension is `.book`. The contents are XML in the 2016, 2014, 2012, or 2010 namespace | First cut |
| F-11 | Save the open book as `.book` in the 2016 namespace. A path without that extension gains `.book`. Saving clears the dirty mark and keeps the undo stack | First cut |
| F-12 | Save a copy in the 2010 namespace, still with the `.book` extension | First cut |
| F-13 | The Java studio can open a book this program saved, and this program can open a book the Java studio saved | First cut |

A round-trip keeps holes, events, and the scale fields the file actually stores. Book XML does not carry the scale constraints; those live on the scale. The title can show a dirty mark for the metadata and a second mark when the holes or the events differ from the last save of the current format.
