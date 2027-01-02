# Hearing and exchange

[Index](README.md). Playback uses the SoundFont built from the instrument’s bundle, as defined in [Objects and files](objects.md). The playhead is defined on the [book window](book.md).

| Id | Function | Slice |
|---|---|---|
| F-32 | Import a MIDI or KAR file with the instrument’s translator. Notes with no destination track are reported and are not punched. Lyrics are ignored. Tempo and time signature become book events | First cut |
| F-33 | Play the book with the selected instrument, from the playhead, at the speed slider, and stop. Rewind returns to the start. The playhead follows the playback position | First cut |
| F-34 | Play the same book to a MIDI port chosen in Options, with the flat listening rather than the SoundFont | Later |
| F-35 | Export WAV of the instrument playing the book | First cut |
| F-36 | Export the same performance as Ogg. MP3 is named by the product, and this version writes no MP3 file | In place |
| F-37 | Export a flat MIDI file of the book | First cut |
| F-38 | Export a movie (`.mp4` or `.mov`) of the book scrolling while it plays | In place |

Default playback uses the instrument. A MIDI port is another way to hear the same book. Choosing that port is [F-18](workstation.md).

## Import

Opening a `.mid` or `.kar` file opens the importer. The user chooses the instrument, then a translator. The translator shipped for each instrument is `Midi vers` plus the scale name. When that list has one entry it stays selected without a prompt. A file named `aprint_mid.properties` beside the MIDI file can name the instrument and start the import at once. An instrument bundle can also carry a script importer; that script may ask for parameters before it runs.

The file is read as one sequence. A file whose time is SMPTE rather than ticks per quarter is refused. Until a tempo meta event, time runs at 60 BPM (one million microseconds per quarter). A tempo meta event becomes a tempo change at that time and changes the tick rate from there. A time signature becomes a signature event. Lyrics, track names, and other text are dropped. No lyric is stored on the book.

A hole is the time from note-on to note-off. Velocity is ignored. A note-on with velocity 0 is a note-off. A second note-on on the same MIDI track, the same channel, and the same pitch ends the previous note and starts another. The same pitch on another track or another channel is a separate note. A note still sounding at the end of the file is dropped and is not reported. A note-off with no note-on is reported as a read error.

Those notes are first placed on a 256-track scale at 60 mm/s. Tracks 0–127 are the MIDI pitches. Tracks 128–255 are percussion. Channel 10 (the channel numbered 9 in the file) goes to the percussion tracks. Every other channel goes to the pitch tracks. Control changes and program changes are dropped.

The translator then builds the book on the instrument scale:

- A note track on the instrument receives the MIDI pitch of that track. Several tracks that share a pitch all receive it, rotating hole by hole, in track order.
- A percussion track receives channel-10 notes of its percussion code. The book holds the holes that drive the organ, so the destination retard shifts the hole earlier, and never before the start of the book. A destination length, when the scale defines one, replaces the MIDI duration.
- Register tracks are left empty by this built-in translator.
- A pitch or a drum code with no destination is omitted. Each omitted note becomes a missing-note mark: the time, then the source name. The mark is drawn on the destination track whose pitch is nearest. The book name is the file name.

After the translation, overlaps, short holes, and short gaps are listed on the new book.

## Play

Play starts at the playhead. With no playhead, or with the playhead within 10 ms of the end or past it, play starts at 0. The speed slider runs from 0 to 200 and defaults to 100, which is normal speed. The value divided by 100 is the playback speed for the current performance. The Space key toggles play and stop when the book has focus. Stop leaves the playhead where it is. Playback runs through once. Rewind clears the playhead and scrolls to the start, and it waits until playback has stopped.

On the desktop, the sound is prepared in the background and the window keeps answering. Until it is ready, the transport shows “Preparing audio…” with its progress beside the clock, and Play and Rewind are unavailable. Stop, switching to another book, and closing the book cancel that preparation.

The playhead follows the position in microseconds. The view keeps that line in the center. The selection becomes the holes under the playhead, as specified in the [book window](book.md).

The presets are the ones built for that bundle ([Objects and files](objects.md)). The performance merges overlapping holes, then each hole is heard as follows.

Register holes are not notes. They change which stops are latched, and that latch is the registration a note hears. The track’s delay shifts both edges of the hole. The hole’s own length is how long the hole is held. The track’s standard length is not used.

- A register-start hole turns its stop on at the start of the hole. The stop stays on when the hole ends.
- A register-reset hole turns off, at its start, every register-controlled stop in its group that is not held by an open register-start hole. A reset of `ALL`, or a reset with no group, does that for every group.
- While a reset hole is still open, a register-start hole that ends clears every stop latched in that group.
- The end of a reset hole does not change the latch. It only releases the reset.
- The registration heard at a time is the latch after the latest change whose time is strictly earlier. A note that begins on the same microsecond as a change still hears the previous stops.

A note hole then plays the `DEFAULT` preset. When the note’s track names a pipe-stop group, it also plays `{group}-DEFAULT`, and `{group}-{stop}` for each stop the registration has open in that group. A note track with no group plays only `DEFAULT`. A percussion hole plays the drum preset for its MIDI code, delayed by the track’s retard when the scale defines one, for the hole’s own length. When that code has no sample, the hole plays the General MIDI drum for the code, as set out under [Drums without a sample](#drums-without-a-sample). A music-box scale holds every hole for at least 1.5 seconds. The speakers use 44 100 Hz, 16-bit, stereo. Reverb is off.

## Drums without a sample

A percussion code that has a WAV in the bundle plays that recording. A code with no WAV plays a General MIDI drum from the Standard kit embedded in the program. That kit is the Fluid R3 drum bank, MIT licensed. A book played with no instrument uses the same drums for every percussion hole. Play, play-at-time, and the WAV export all use these drums. A bundle that records some codes and omits others keeps the recorded codes on the drum preset and uses a General MIDI drum only for a missing code.

The drum starts when the hole starts, after the track retard. It is one stroke. A second hole on the same code starts the stroke again. Play-at-time follows the same reading: the stroke starts when the playhead is past the start of the hole by the track retard. The stroke is centered in the stereo field and mixes with the notes.

The code selects the stroke from the General MIDI percussion map, notes 35 through 81. A code below 35 plays 35. A code above 81 plays 81. Codes in one row are the same stroke, pitched or damped as that row says. Codes in different rows are different strokes: a bass drum, a snare, a closed hat, a crash, and a wood block are five different sounds. A 50 ms burst of white noise is none of these strokes.

| Codes | Stroke | What is heard |
|---|---|---|
| 35, 36 | Bass drum | A low body and a short attack. 35 sits lower and rings a little longer than 36. The body is still heard after 80 ms and is quiet by 400 ms. |
| 37 | Side stick | A bright click, quiet by 40 ms. |
| 38, 40 | Snare | A pitched body with a band of snare noise. 40 is brighter and shorter than 38. The stroke is still heard after 40 ms and is quiet by 400 ms. |
| 39 | Hand clap | Several short bursts in a row. |
| 41, 43, 45, 47, 48, 50 | Tom | A falling pitch and little snare noise. Lower codes are lower and longer. |
| 42, 44 | Closed hat | A short metallic tick. 44 is the same tick, a little duller. Quiet by 80 ms. |
| 46 | Open hat | The same metal as the closed hat, still heard after 200 ms and quiet by 800 ms. A closed hat or a pedal hat (42 or 44) that starts while it rings cuts it off. |
| 49, 52, 55, 57 | Cymbal | A bright wash. Crash (49, 57) and Chinese (52) are still heard after 400 ms. Splash (55) is the same wash and is quiet by 400 ms. |
| 51, 59 | Ride | A metallic ping and a quieter wash behind it. 59 sits lower than 51. |
| 53 | Ride bell | A clearer, higher ping than the ride, with little wash. |
| 54 | Tambourine | A short jingle. |
| 56 | Cowbell | Two close metal pitches, and no noise bed. |
| 58 | Vibraslap | A rattle that speeds up and dies, quiet by 400 ms. |
| 60, 61 | Bongo | A hand drum. 60 is higher than 61. |
| 62, 63, 64 | Conga | A hand drum. 63 rings; 62 is that drum muted and cuts 63 off when it starts. 64 sits lower than 63. |
| 65, 66 | Timbale | A hand drum, higher than the congas. 65 is higher than 66. |
| 67, 68 | Agogo | Two metal pitches and no noise bed. 67 is higher than 68. |
| 69 | Cabasa | A short grainy scrape. |
| 70 | Maracas | A short rattle. |
| 71, 72 | Whistle | A tone. 71 is a short chirp and cuts 72 off when it starts. 72 holds and is quiet by 500 ms. |
| 73, 74 | Guiro | A scrape. 73 is short and cuts 74 off when it starts. 74 lasts longer. |
| 75 | Claves | A very short woody click with a clear pitch. |
| 76, 77 | Wood block | A short woody tone. 76 is higher than 77. |
| 78, 79 | Cuica | A pitch that sweeps. 78 is short and cuts 79 off when it starts. 79 rings longer. |
| 80, 81 | Triangle | A high metal ping. 80 dies at once and cuts 81 off when it starts. 81 rings. |

## Export

WAV uses that same performance. The file is 44 100 Hz, 16-bit, stereo, and lasts until the last hole, or until a delayed percussion that still sounds after it, rounded up by at most one render block of 64 frames.

The flat MIDI file is one track, format 0, 120 ticks per quarter, with a tempo at the start so the file’s time matches the book. Book tempo events and time signatures are not written again. Overlapping holes are merged. Melodic notes are written on MIDI channel 2, velocity 127, with the track’s MIDI note and the hole’s length. Percussion is written on MIDI channel 10, with the percussion code and a length of 2 seconds. A retard, when the track defines one, is added to the start. Register tracks are omitted. A hole with no MIDI note is omitted. When the instrument bundle contains a MIDI export script, the user picks that script and the script writes the file.

The MIDI port uses the same start position and the same speed slider. Its messages are the flat listening: melodic notes on MIDI channel 1, percussion on MIDI channel 10 with a length of 2 seconds. It does not use the SoundFont or the pipe-stop channels.

Ogg is that WAV encoded as Vorbis, about 128 kbps. The movie is the book from the start through the book length plus 3 seconds, at 25 frames per second, with the same audio as the WAV export. A `.mp4` is AV1 video and Opus audio, about 128 kbps. A `.mov` is JPEG frames and 16-bit PCM. Silence fills the picture when that sound is shorter, and the last frame holds when the sound is longer. The dialog, and the command-line flags, set the picture size and which layers are drawn. The picture defaults to 600 by 400. Each side is from 16 to 4096 pixels. An MP4 needs an even width and height. Holes and the playhead are always drawn. The time ruler, track lines, and markers start on. Pipe-stop colors, barlines, tempo, registration, and errors start off.

`aprint export-wav`, `aprint export-ogg`, and `aprint export-movie` take `--sf2` for the SoundFont. Without it, notes are tones and percussion is the embedded General MIDI drum kit. `aprint export-midi` writes the flat MIDI file and takes no SoundFont. `aprint export-movie` uses `--width` and `--height`, `--no-ruler`, `--no-track-lines`, and `--no-markers` to hide those layers, and `--pipe-stops`, `--barlines`, `--tempo`, `--registration`, and `--errors` to draw them. `aprint help export-movie` prints the list.

`aprint export-pdf` writes the printed book. One page is one slice of the strip, at 100%. A carton wider than the page stops the command, which names a taller page that still fits at 100%. `--paper` is `a4`, `a3`, or `letter`. The default is A4 portrait. `--landscape` turns the page. The File menu command asks for the same choices. The layout is the one in [F-31](book.md).
