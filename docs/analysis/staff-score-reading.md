# Staff score reading

This note records why the staff under the carton is hard to read, what a precise reading of a barrel-organ book requires, and which changes would lighten the notation while keeping every hole, pitch, and onset. It is an analysis for review. It does not change the conception in [Staff score](../../specs/10-staff-score.md).

The measurements come from `52 Surprise fox.book` on the 52 Limonaire scale, opened in APrint Studio. The book has 3,770 holes and no tempo or signature event.

## Current reading

The staff is a derived view of the holes. The `.book` stays the source of truth. Quantization belongs to the reading and does not rewrite the holes.

What the studio draws today:

- One staff per pipe-stop group, in the scale’s group order, then percussion.
- A bass clef when the highest track of the group is below MIDI 67 (`G5` in APrint numbering, where 60 is `C5`). Otherwise a treble clef.
- One note head per hole. Pitch is the track pitch. Horizontal position is carton time, at the carton zoom.
- Duration from the hole length, quantized to the nearest thirty-second. When the book has no tempo, the crotchet is 500,000 µs (120 BPM).
- A sharp on every chromatic track (`C#`, `D#`, `F#`, `G#`, `A#`).
- A stem and, for short notes, a flag on every hole.
- Rests in gaps, all drawn on the middle of the staff.
- Register holes as text marks above the system.
- Stop colour on the heads when **Colour by stop** is on.

The glyphs come from `guido2.ttf`, with the character codes of GUIDO `MusicalSymbols.h`. GUIDOLib itself is not linked. The layout and engraving rules of that engine are not in the paint path: glyph reference points, musical spacing, chord stems, beams, accidental columns, rest positions, and collision handling.

## Why the staff is hard to read

The screenshots of *Classical 52 Limonaire* and *Surprise Fox* show the same causes.

**Carton density.** Time on the staff is the carton millimetre scale. When the carton shows more than ten seconds, heads, flags, and sharps collapse into a band. The densest 8 seconds of *Surprise Fox* hold 289 notes.

**Small staves.** Each staff is 56 points high, with 6 points between lines. Stems are 22 points long, so they run into the next staff. The default strip height is 240 points for four staves.

**One flagged note per hole.** Simultaneous holes each get a stem and a flag. Seconds overlap. There is no beam.

**Hole length as written duration.** A barrel-organ hole is shorter than the beat, because of the gap before the next hole. On *Surprise Fox* the most common hole is 134,615 µs. At the book’s own pulse, an eighth note is about 288,462 µs. Quantizing the hole length therefore under-reads the rhythm, and almost every note becomes a flagged sixteenth or a 3/32.

**Default tempo.** The book stores no tempo. The staff assumes 120 BPM. The kick and the bass of *Surprise Fox* pulse every 576,924 µs, about 104 BPM. At 120 BPM, bass quarters read as 9/32 and accompaniment eighths read as 5/32.

**Glyphs centred as text.** Music glyphs sit on a reference point. The painter centres them. Clefs miss their staff line, heads sit slightly off the line or space, and flags hang beside the stem.

**Accidentals on every chromatic hole.** A sharp is drawn even when the previous note already had that sharp. There is no key signature and no cancel natural.

**Rests on one height.** A whole rest hangs from the fourth line. A half rest sits on the middle line. The painter puts every rest on the middle of the staff. Rest generation walks holes in start order, so overlapping chord holes can swallow or invent a gap.

**Percussion as pitched notes.** Drum MIDI values are placed with bass-clef steps, so kick and snare appear at several heights, each with a stem and a flag.

**Stop colour.** CHANT is red and ACCOMPAGNEMENT is green. That helps the carton. On the staff it reads as a coloured lane plot.

**Staff order.** The system follows pipe-stop group order. On this scale that is BASSE, ACCOMPAGNEMENT, CHANT, Percussion.

**Register marks.** 54 of the 107 register marks on *Surprise Fox* sit within 400 ms of the next one, so names such as VIOLONS, CLARINETTE, and FLUTE pile up.

## What GUIDOLib would add

GUIDOLib compiles GMN into a graphic representation, then draws symbols through `VGDevice::DrawSymbol` using font metrics. Layout uses bounding boxes, a spring-rod spacer, and collision avoidance. Stems follow the middle staff line. Beams follow the meter. Accidentals stack in a column. Rests have fixed staff positions.

APrint needs a staff reading of holes, scrolled with the carton, with a click that still selects the hole. The useful part of GUIDOLib for that reading is the engraving stage: glyph origins, spacing, chords, beams, accidentals, rests, and percussion lines. A full rewrite of the C++ engine, GMN, and page breaking stays out of scope.

## Precision a musician needs

A lighter staff stays exact when these remain true:

| Kept | Meaning |
|---|---|
| Hole | Every hole stays a head, or a named part of a chord, and a click still selects that hole |
| Pitch | The head sits on the staff step of the track pitch |
| Onset | The note starts at the hole start |
| Sounding length | Hover and the carton still show the hole length in millimetres |
| Accidental | A pitch that is not the staff spelling of that step carries a sharp, or a cancel natural when the sharp is no longer in force |
| Octave | Two pipes an octave apart stay two heads |
| Register | Every register hole stays a mark at its start time |
| Playhead | The staff and the carton name the same instant |

Written duration is a reading of the rhythm. It can follow the next onset. The hole length stays available as the mechanical sounding length.

## *Surprise Fox* census

APrint numbering: MIDI 60 is `C5`. On this scale, BASSE runs from `C4` to `B4`, ACCOMPAGNEMENT from `G4` to `F#5`, CHANT from `G5` to `F7`. With the current clef rule, BASSE and ACCOMPAGNEMENT take a bass clef, and CHANT takes a treble clef.

| Staff | Holes | Onsets | Typical chord | Sharps |
|---|---:|---:|---|---:|
| BASSE | 272 | 272 | single notes | 18 |
| ACCOMPAGNEMENT | 1,290 | 466 | 3 or 4 notes | 203 |
| CHANT | 1,593 | 790 | 2 or 3 notes | 430 |
| Percussion | 386 | 361 | kick and snare | 0 |

CHANT has 197 octave pairs at the same start. 387 of the 466 accompaniment onsets are chords.

Pitch-class counts show a chromatic book. CHANT uses every pitch class. A guessed key signature would change the reading.

### Pulse

| Candidate crotchet | Bass onset steps | Accompaniment onset steps |
|---|---|---|
| 500,000 µs (current default, 120 BPM) | mostly 9/32 and 5/32 | mostly 5/32 |
| 576,924 µs (kick and bass pulse, about 104 BPM) | 147 quarters, 71 eighths | 352 eighths |

At the book pulse, CHANT still has 468 successive onsets about a thirty-second apart. Only 49 of those are octave-related. Those heads have to stay. Lightening CHANT is chords, beams, and a readable zoom.

In the 1:55–2:08 window the staff currently draws about 427 heads, each with its own stem, most of them with a flag.

### Hole length against onset step

At the 104 BPM pulse:

| Staff | Common hole-length reading today, at 120 BPM | Common onset step at 104 BPM |
|---|---|---|
| BASSE | 2/32, 3/32, 5/32 | quarter, eighth |
| ACCOMPAGNEMENT | mostly 2/32 | eighth |
| CHANT | mostly 2/32 and 3/32 | thirty-second, eighth, dotted sixteenth |
| Percussion | every stroke 2/32 | quarter and thirty-second |

The hole length is the sounding length. The onset step is the written rhythm.

## Ways to lighten the staff

These keep every hole. They change the reading and the drawing.

### 1. Read the pulse that is in the book

When the book has no tempo event, take the crotchet from the bass and kick grid. On *Surprise Fox* that turns bass 9/32 values into quarters and accompaniment 5/32 values into eighths. Onset times stay the hole times.

A book that already stores a tempo event keeps that event.

### 2. Write duration from the next onset

The written duration of a chord is the time until the next onset on that staff, or until the holes end when a rest follows. Quantize that span to the pulse. Keep the hole length on hover.

A picked hole is a hole that is short relative to that written beat. The current rule, quantized length of 2/32 or less, marks almost every note on this book.

### 3. One stem per chord

Heads that share a staff and a start share one stem. ACCOMPAGNEMENT falls from 1,290 stems to 466. CHANT falls from 1,593 stems to 790. A second keeps a sideways head offset. Both pitches stay visible and clickable.

### 4. Beam inside the beat

After the pulse is right, eighths and shorter notes of one staff beam inside the beat of the meter. Beaming groups the same durations. It does not merge notes.

### 5. Percussion on instrument lines

Kick and snare are strokes. One line per drum, at the exact onset, replaces the pitched stems now hanging under that staff. Two bass-drum tracks on this scale can share a line or keep two lines. The onset stays exact either way.

### 6. Ink on the staff

Stop colour stays on the carton. Selection can still mark the chosen heads.

### 7. Accidentals with measure memory

Repeat a sharp already in force on that staff step in the same bar only when a courtesy mark is wanted. Draw a natural when the pitch returns. Do not invent a key signature from a chromatic count.

On *Surprise Fox*, measure memory changes accompaniment sharps from 203 to 169. CHANT needs cancel naturals, so the gain there is a correct reading. The count of marks does not fall.

### 8. Register names that collide

Stack labels that share nearly the same time. Keep every mark and its time.

### 9. A readable score zoom

The staff can show a few bars at note-head size, while the playhead and the click stay on the same instant as the carton. At carton overview, even a correct engraving cannot be read.

This is a view choice. It does not change pitch or onset.

### 10. Glyphs on the staff lines

Clefs, heads, rests, and flags sit on their reference points, so `F4` is on the F line. Stem direction follows the middle line. Stem length stays inside the staff.

### 11. Staff order and the start of the system

High voices above low voices, percussion at the bottom, match a usual score. Clef, then meter, then the first bar, give the staff a start. On this book the meter is absent, so 4/4 is an assumption until a signature is stored or chosen.

## What stays visible

- Every hole, including both notes of an octave doubling.
- Track pitch and hole start.
- Hole length in millimetres, on hover and on the carton.
- A short hole, marked as picked against the written beat.
- Register marks.
- The playhead, shared with the carton.

## Suggested order

The first precise lightening is the pulse, the onset duration, chord stems, and beams. That turns the accompaniment wall into eighth-note chords and leaves every hole in place.

Then: ink, glyph placement, percussion lines, stacked register marks, and a score zoom that can leave the carton overview.

Then: measure-memory accidentals, rest positions, staff order, and the meter at the start of the system.

## Questions for the next decision

1. When a book has no tempo event, should the staff infer the crotchet from the bass and kick grid, or keep 120 BPM until a tempo is stored on the book?
2. Should written duration follow the next onset, with hole length kept on hover, or should the staff continue to quantize the hole length?
3. Should the score keep the carton zoom, or take its own readable zoom while sharing the playhead?
4. Should stop colour stay on the staff, or stay on the carton only?
5. Should percussion stay one staff of pitched-looking heads, or become one line per drum?
6. Should staff order stay the pipe-stop group order, or become high voice to low voice?
7. When the book has no signature, should the staff keep 4/4, or leave the meter unset until someone stores one?
8. Should octave doublings stay two heads, or may a later reading add an `8` mark while still keeping both holes clickable?
9. Should a sharp already in force in the bar be omitted, or drawn every time for a mechanical reading of the track?
10. Should CHANT thirty-seconds stay fully engraved at overview zoom, or may overview drop flags and beams while a closer zoom restores them?

## Sources

- `crates/aprint-kernel/src/staff.rs`: staff model, default crotchet, hole-length quantization, clef rule, rest gaps.
- `crates/aprint-studio/src/score_view.rs`: carton time, glyph centring, per-hole stems and flags, stop colour, staff size.
- `crates/aprint-studio/src/score_symbols.rs`: GUIDO font and symbol codes.
- `specs/10-staff-score.md`: current conception. Full engraving is listed as out of scope.
- Book: `/home/use/aprint_contributions/plf/52 Surprise fox.book`.
