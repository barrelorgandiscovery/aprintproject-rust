# Hearing and exchange

[Index](README.md). Playback uses the SoundFont built from the instrument’s bundle, as defined in [Objects and files](objects.md). The playhead is defined on the [book window](book.md).

| Id | Function | Slice |
|---|---|---|
| F-32 | Import a MIDI or KAR file with the instrument’s translator. Notes with no destination track are reported and are not punched. Lyrics are ignored. Tempo and time signature become book events | First cut |
| F-33 | Play the book with the selected instrument, from the playhead, at the speed slider, and stop. Rewind returns to the start. The playhead follows the playback position | First cut |
| F-34 | Play the same book to a MIDI port chosen in Options, with the flat listening rather than the SoundFont | Later |
| F-35 | Export WAV of the instrument playing the book | First cut |
| F-36 | Export the same performance as Ogg. MP3 is named by the product, and this version writes no MP3 file | Later |
| F-37 | Export a flat MIDI file of the book | First cut |
| F-38 | Export a movie (`.mov`) of the book scrolling while it plays | Later |

Default playback uses the instrument. A MIDI port is another way to hear the same book. Choosing that port is [F-18](workstation.md).

## Import

Opening a `.mid` or `.kar` file opens the importer. The user chooses the instrument, then a translator. The translator shipped for each instrument is `Midi vers` plus the scale name. When that list has one entry it stays selected without a prompt. A file named `aprint_mid.properties` beside the MIDI file can name the instrument and start the import at once. An instrument bundle can also carry a script importer; that script may ask for parameters before it runs.

The file is read as one sequence. A file whose time is SMPTE rather than ticks per quarter is refused. Until a tempo meta event, time runs at 60 BPM (one million microseconds per quarter). A tempo meta event becomes a tempo change at that time and changes the tick rate from there. A time signature becomes a signature event. Lyrics, track names, and other text are dropped. No lyric is stored on the book.

A hole is the time from note-on to note-off. Velocity is ignored. A note-on with velocity 0 is a note-off. A second note-on on the same MIDI track, the same channel, and the same pitch ends the previous note and starts another. The same pitch on another track or another channel is a separate note. A note still sounding at the end of the file is dropped and is not reported. A note-off with no note-on is reported as a read error.

Those notes are first placed on a 256-track scale at 60 mm/s. Tracks 0–127 are the MIDI pitches. Tracks 128–255 are percussion. Channel 10 (the channel numbered 9 in the file) goes to the percussion tracks. Every other channel goes to the pitch tracks. Control changes and program changes are dropped.

The translator then builds the book on the instrument scale:

- A note track on the instrument receives the MIDI pitch of that track. Several tracks that share a pitch all receive it, rotating hole by hole, in track order.
- A percussion track receives channel-10 notes of its percussion code. The destination retard shifts the hole earlier. A destination length, when the scale defines one, replaces the MIDI duration.
- Register tracks are left empty by this built-in translator.
- A pitch or a drum code with no destination is omitted. Each omitted note becomes a missing-note mark: the time, then the source name. The mark is drawn on the destination track whose pitch is nearest. The book name is the file name.

After the translation, overlaps, short holes, and short gaps are listed on the new book.

## Play

Play starts at the playhead. With no playhead, or with the playhead within 10 ms of the end or past it, play starts at 0. The speed slider runs from 0 to 200 and defaults to 100, which is normal speed. The value divided by 100 is the playback speed for the current performance. The Space key toggles play and stop when the book has focus. Stop leaves the playhead where it is. Playback runs through once. Rewind clears the playhead and scrolls to the start, and it waits until playback has stopped.

The playhead follows the position in microseconds. The view keeps that line in the center. The selection becomes the holes under the playhead, as specified in the [book window](book.md).

The presets are the ones built for that bundle ([Objects and files](objects.md)). The performance merges overlapping holes, then each hole is heard as follows.

Register holes are not notes. They change which stops are latched, and that latch is the registration a note hears. The track’s delay shifts both edges of the hole. The hole’s own length is how long the hole is held. The track’s standard length is not used.

- A register-start hole turns its stop on at the start of the hole. The stop stays on when the hole ends.
- A register-reset hole turns off, at its start, every register-controlled stop in its group that is not held by an open register-start hole. A reset of `ALL`, or a reset with no group, does that for every group.
- While a reset hole is still open, a register-start hole that ends clears every stop latched in that group.
- The end of a reset hole does not change the latch. It only releases the reset.
- The registration heard at a time is the latch after the latest change whose time is strictly earlier. A note that begins on the same microsecond as a change still hears the previous stops.

A note hole then plays the `DEFAULT` preset. When the note’s track names a pipe-stop group, it also plays `{group}-DEFAULT`, and `{group}-{stop}` for each stop the registration has open in that group. A note track with no group plays only `DEFAULT`. A percussion hole plays the drum preset for its MIDI code, delayed by the track’s retard when the scale defines one, for the hole’s own length. When the instrument has no sample for that code, the hole plays the default noise burst for that code. A music-box scale holds every hole for at least 1.5 seconds. The speakers use 44 100 Hz, 16-bit, stereo. Reverb is off.

## Export

WAV uses that same performance. The file lasts until the last event plus 4 seconds.

The flat MIDI file is one track, format 0, 120 ticks per quarter, with a tempo at the start so the file’s time matches the book. Book tempo events and time signatures are not written again. Overlapping holes are merged. Melodic notes are written on MIDI channel 2, velocity 127, with the track’s MIDI note and the hole’s length. Percussion is written on MIDI channel 10, with the percussion code and a length of 2 seconds. A retard, when the track defines one, is added to the start. Register tracks are omitted. A hole with no MIDI note is omitted. When the instrument bundle contains a MIDI export script, the user picks that script and the script writes the file.

The MIDI port uses the same start position and the same speed slider. Its messages are the flat listening: melodic notes on MIDI channel 1, percussion on MIDI channel 10 with a length of 2 seconds. It does not use the SoundFont or the pipe-stop channels.

Ogg is that WAV encoded as Vorbis. The movie is a `.mov` of the book from the start through the book length plus 3 seconds, at 25 frames per second, with the same audio as the WAV export. The dialog sets the picture size and which layers are drawn. The picture defaults to 600 by 400.
