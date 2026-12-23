# Staff score

The score under the carton is a staff reading of the open book. APrint draws that staff in Rust. This document is the conception for replacing the piano-roll. The observable result stays [F-79](functionnalities/book.md). Binding choices that already exist stay in [Rules](00-rules.md) and [Libraries](02-libraries.md).

GUIDOLib is not linked, vendored, or ported. The studio stays independent of that C++ engine. The staff layout, the paint, and the click mapping are APrint code.

A complete rewrite of GUIDOLib is out of scope. That library is a general notation compiler: GMN, abstract and graphic representations, page breaking, and several graphic devices. APrint needs a staff reading of barrel-organ holes, scrolled with the carton.

## Decision

| Topic | Choice |
|---|---|
| Drawing | Staff notation painted by the studio, in Rust, on the existing wgpu surface |
| Source of truth | The `.book` holes. The staff model is derived, rebuilt when the holes, the tempo, or the signature change |
| Engine | No GUIDOLib, no C++ FFI, no GMN round-trip |
| Graphic path | egui painter: staff lines, clefs, note heads, stems, rests, bar lines, playhead |
| Click | Hit-test the painted note heads, then the hole that produced that note |
| Browser | The same Rust staff runs in the WebAssembly studio. No native library |

The piano-roll was the first score because a `.book` stores holes, not voices. The staff is the reading a person asked for. Quantization belongs to that reading. It does not rewrite the holes.

## What the staff shows

One system, scrolled with the carton. Time runs left to right. The playhead is the same instant as on the carton.

Staves, top to bottom:

1. One staff per pipe-stop group that has note tracks, ordered by the mean MIDI pitch of that group, highest first. Bass therefore sits under the higher voices. A group whose notes sit below C4 uses a bass clef. Any other note group uses a treble clef.
2. One percussion staff, when the scale has percussion tracks, after every note staff.
3. Register holes are not notes. They appear as text marks above the system at their start time: the stop name, or `reset` and the group. Marks that would overlap move to the next row.

A note hole becomes one note head on the staff of its pipe-stop group. Heads that share a staff and a start share one chord stem. A hole whose track has no group goes on a staff named for the scale.

Octave: APrint MIDI 60 is the label `C5`. Staff pitch uses that same MIDI number. The staff position follows the clef.

## From holes to a staff model

The converter lives outside the kernel. It reads a book and builds a staff model. It does not write GMN and it does not open a foreign library.

Time on the book is microseconds. Staff duration is a fraction of a whole note. The converter needs a tempo map:

- A `Tempo` event gives the crotchet length in microseconds from that instant.
- A book with no tempo event takes the crotchet from the bass and kick pulse, when that pulse can be read. Otherwise the crotchet is 500 000 µs, the same default as MIDI import.
- A `Signature` event sets the meter. A book with no signature uses `4/4`.

The written duration of a chord is the time until the next onset on that staff, when the silence after the holes is at most half a crotchet. Otherwise the written duration is the sounding hole length. That span is quantized on a grid of eighths, sixteenths, thirty-seconds, and triplets. The hole itself keeps its microseconds. Hover still shows the hole length in millimetres.

Eighths and shorter chords in the same beat share a beam. Three triplet eighths, or six triplet sixteenths, that fill a beat carry a tuplet 3. A sharp or a natural appears when the accidental on that staff step changes in the bar.

A gap on a staff becomes a rest of the quantized gap. A gap shorter than 1/16 of a crotchet is omitted.

The staff model is derived. It is not saved in the `.book`. Saving still writes holes, events, and metadata.

Each painted note keeps the `HoleId` that produced it. That identity is the click map.

## Layout and paint

The staff is one horizontal system, not a printed page. The width follows the book length at the current zoom. The height follows the staves. The strip scrolls vertically when the staves need more room.

Paint uses the egui painter on the wgpu surface. Count every staff line, clef, note head, stem, rest, bar line, label, and the playhead in the HUD shapes. Submit only the notes whose time meets the visible span, widened by the current drag, the same rule as the carton holes.

The layout is rebuilt when the book changes, when the zoom changes, or when the strip is resized. Pan of the carton or the score moves the same time origin on both. The score keeps its own horizontal zoom, so the staff can show a few bars while the carton stays on a longer overview. The playhead stays on the same instant.

Note heads, clefs, rests, accidentals, flags, and staccato dots are glyphs from the GUIDO `guido2.ttf` font. That is the symbol representation GUIDOLib uses. The C++ engine is not linked. The font license is recorded in [Libraries](02-libraries.md).

The staff is drawn in ink. Stop colour stays on the carton. Clefs sit on their staff lines. When an eighth note is narrower than 28 points, the staff draws heads and bar lines only, so a long span stays a readable overview. A closer score zoom restores stems, beams, rests, and sharps. The playhead and the click stay on the same instant as the carton.

A book with no note holes leaves the strip with one sentence: there is no staff to draw, and the carton is unchanged.

## Click mapping

A click on a note head selects the hole stored on that note. When several heads overlap, the nearest centre wins. A click on a rest, a clef, or an empty staff places the playhead and clears the selection, unless Shift is held.

Selection is drawn on the carton as today. On the staff, the selected heads take the selection colour.

A picked note carries a staccato dot. An octave doubling carries an `8` above the staff. Hovering a note, or selecting one note, writes the pitch, the nuance, and the hole length in millimetres. That sentence is how the staff explains the listening.

Play at time uses the time under the pointer, converted with the same tempo map and the carton zoom.

## Arranging commands

Octave up, octave down, pick notes, and ligature stay hole edits, one undo step each. They sit in the Edit menu. They apply to the selected holes. After the edit, the staff model is rebuilt and drawn again. The commands do not edit a notation file.

The arrangement brief stays on **This book**. Markers stay the local cues.

## Independence

The studio does not link GUIDOLib, does not ship its C++ sources, and does not load its WebAssembly build. The score stays inside the Rust workspace, under the same GPL-3.0-or-later license as the rest of APrint.

GUIDO Music Notation remains a published reference for what a staff reading looks like. It is not a runtime dependency.

## Desktop and browser

| Build | Score |
|---|---|
| Desktop studio | Rust staff under the carton |
| Browser studio | The same Rust staff, because the painter is already egui and wgpu |

## Crates

`aprint-kernel` may name the staff of a track. Quantization, layout, and paint stay further out.

| Place | Job |
|---|---|
| `aprint-kernel` | Staff index of a track. No layout |
| `aprint-formats` or a small score module | Book to staff model, tempo map, quantization. No egui |
| `aprint-studio` | Layout, paint, click, playhead, score strip |

No `aprint-guido` crate. No FFI.

## Implementation order

1. Convert a fixture book to a staff model and check pitches, durations, and hole ids, without a window.
2. Lay that model out and paint it in the score strip. Keep View → Score, the brief, and the three arranging commands.
3. Click a note head and select the hole. Play at time on the staff.
4. Desktop and browser check: open the 52 Limonaire book, see the staves, click a note, pick a phrase, undo, play.

## Out of this conception

- Linking or rewriting GUIDOLib.
- Saving GMN, MusicXML, or the staff model beside the `.book`.
- Editing a note by dragging it on the staff. Hole edits stay on the carton and on the arranging commands.
- Beams across voices, ossia, lyrics, and printed page layout.
- Linking or rewriting the GUIDOLib C++ engine.
