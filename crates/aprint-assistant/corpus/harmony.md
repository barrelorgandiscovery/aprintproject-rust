# Harmony under a scale

Adding notes is `hole.add_many`. Removing, shortening, or moving notes is a Lua script with `script.run`.

An arrangement is playable only when every added hole sits on an existing track of the open book.

## Read first

- `query` target `scale`: each track has `index`, `kind`, `midi`, and `group`.
- `query` target `holes`: each hole has `track`, `midi`, `start_us`, and `length_us`. A time range uses `start_us` and `end_us`.
- `query` target `book`: instrument, groups, minima.
- `query` target `music`: tempo, time signature, estimated key, and the chord of each bar. With `start_us` and `end_us`, also the notes and the melody of that range.

There is no query target `fundamental`, `chord`, or `tracks`. The chords are in `music`.

The key and the chords are estimates. A key with `certain` false, or a chord with a field `or`, has a second reading that is close: give both. A tempo or a time signature whose `source` is `assumed` is not in the book, so the bar numbers are a guess.

## Voice and hear a chord

- `command` `chord.voice` with `args.chords`, for example `["Dm7", "G7", "C"]`, places each chord on existing tracks. It returns `holes` and what the scale leaves out. It writes nothing.
- `command` `play.preview` with the same `chords`, or with `holes`, plays the idea for at most 30 seconds. `with_book` true adds the book under it. It writes nothing.
- `query` target `tuning` measures the recordings of an instrument in cents. It describes the samples, not the pipes of the real organ.

## Constraints

- A 52 Limonaire has twelve pitch classes on the whole scale. The bass group often lacks C#, D#, F#, and G#.
- A 49 Limonaire has no D#, G#, or A# on any group.
- A pipe-stop group can miss a class that another group has.
- A register track is not a note. Do not put a chord tone there.
- Punch minima still apply: hole length and gap, in millimetres, converted with the paper speed.

## Propose, then ask

Read `music` over the chosen time range. Name the notes that sound, the bass, and the chord it gives. If two readings are close, say so.

Propose two or three options, for example:
- keep the holes and add a missing chord tone that the target group can play;
- move a note to the same pitch class in another octave of that group;
- leave a note out when the class is absent.

Offer `play.preview` so the person can hear an option. For each option, say which group receives the hole, which pitch is added or left out, and what the scale cannot play.

Ask the person which option to keep, which group, and whether to transpose. Do not call `hole.add` in a loop. After they choose, one `hole.add_many` writes the accepted holes.

## MIDI

`midi.fit` ranks transpositions. Propose the best shift: more matched notes, then the smaller shift. Say how many notes still miss the scale, and whether octave folding places more notes. The person can then import and work the book. Import only after they accept.
