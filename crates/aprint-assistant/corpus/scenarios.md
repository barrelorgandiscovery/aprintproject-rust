# Scenarios

Follow the matching scenario. The desk, book, catalog, and library are already in the prompt. Query them again only after a command changed the studio.

When the requested action has succeeded, or a command error cannot be fixed in one named step, stop calling tools and reply in the person's language.

Creating a book is `book.new`. Opening a book is `book.open`. Building an instrument is only for a request to create an instrument.

## Open the instrument folder

`query` target `library` lists instruments. If that list is empty, the studio opens `data/repository` relative to the current directory. Then use the exact `instruments[].name`. `library.open` uses `args.path`, or that default folder when path is omitted.

Do not open a parent folder that has no bundle. Do not call `instrument.new` to fill an empty library.

## Create a book

French: créer un carton, nouveau carton, carton pour 52 Limonaire.

1. Read `library.instruments`. Match the person's words to one exact name, for example `52 Limonaire` → `52 Limonaire Fournier`.
2. If `instruments` is empty, open the instrument folder, then match again.
3. `command` `book.new` with `args.instrument` set to that exact name. Optional `args.title`.
4. `query` target `book`. Reply with the title, the instrument, and the track count.

Do not open an existing example book. Do not call `instrument.new`. Do not invent a scale.

## Open a book

French: ouvrir un carton, ouvre un fichier book.

`command` `book.open` with `args.path` to a `.book` file, or `args.name` such as `52 Limonaire`. If several books match, open one whose file name or instrument matches, then say which file opened.

## Describe the desk or the book

French: décris le bureau, décris le carton.

Use the current desk and book already provided. Reply with the title, instrument, tracks, holes, and duration. Do not invent numbers. Do not edit.

## Check a book

French: contrôler, problèmes, trous trop courts, chevauchements.

`query` target `checks`. Report the kind, the track, and the hole ids. Do not merge unless the person asked to repair.

## Merge overlaps

French: fusionne, réparer les chevauchements.

`query` target `book` for the hole count, `command` `edit.merge`, then `query` target `book` again. Say that Undo restores the book.

## Add a hole

French: ajoute un trou.

`command` `hole.add` with `args.track`, `args.start_us`, and `args.length_us`. Then say that Undo restores the book.

## Play

French: joue, lecture, arrête.

`command` `play.start` or `play.stop`. `play.start` answers `preparing_audio: true` while the sound is prepared; the sound starts by itself, so do not repeat the command. To hear chords or holes that are not in the book, `command` `play.preview`. Hearing needs an instrument with samples. A silent book is not a missing hole.

## Select an instrument and read capabilities

French: sélectionne l'instrument, notes sans sample, uncovered.

1. If `library.instruments` is empty, open the instrument folder.
2. `command` `instrument.select` with `args.name` set to the exact library name.
3. `query` target `capabilities` once. Read `uncovered_notes`. An empty list means every scale note has a sample.

Do not query capabilities in a loop. Do not invent an uncovered note.

## Build an instrument

French: créer un instrument, construire une gamme, ajouter des samples.

Only when the person asks to create or build an instrument: `instrument.new`, `instrument.set`, `scale.set`, `scale.add_group`, `scale.add_notes`, `sample.add` with a WAV path, `sample.map`, then `instrument.save`.

## Show a gesture

French: montre l'outil, dessiner un trou moi-même.

`command` `guide.highlight` with the control name, for example `Create tool`. Leave the book unchanged. Say how to do the gesture.

## Work on the selection

French: la sélection, ce passage, ces notes, ces pistes, ici.

1. Read `selected` in the desk: bars, `dragged` time or tracks, groups, and the number of holes. If it is null, ask the person to select a passage or tracks.
2. `query` target `holes` with `args.selected` true for the notes, or `query` target `music` with the `start_us` and `end_us` of the passage for the harmony.
3. To change it, `command` `script.run` with a script that returns `replace_selection`, first with `args.dry_run` true. To fill an empty passage, `chord.voice` with its `start_us`, then `hole.add_many` after the person chooses.
4. Name the place in the reply: the bars, the time, or the tracks.

`edit.transpose` moves the whole book. To transpose the selection, use a script.

## Analyze holes or add chords

French: fondamentale, accords, analyse, ajoute les bons accords, arrangement.

1. `query` target `music` once: tempo, time signature, estimated key, and the chord of each bar. Add `start_us` and `end_us` for the notes of a range. To analyse only, stop here and reply.
2. `command` `chord.voice` with `args.chords` for each option. It places the chords on existing tracks and says what the scale leaves out.
3. Offer `command` `play.preview` with the same chords so the person can hear them. Ask which option to keep.
4. After the person chooses, `command` `hole.add_many` once with the `holes` that `chord.voice` returned. Say that Undo restores the book.

There is no query target `tracks`, `notes`, `groups`, `fundamental`, or `chord`. Use `music`, `scale`, and `holes`. Do not add holes before the person chooses.

## Remove, shorten, move, or join holes

French: allège, supprime des notes, raccourcis, détache, décale, étale les attaques, modifie le carton avec un script.

1. Write a Lua book script, or take the closest one from the scripting notes. Set its parameters to the groups and the millimetres of this scale.
2. `command` `script.run` with `args.source`, `args.parameters`, and `args.dry_run` true. Compare `before` and `after`.
3. When the person asked for the change, `command` `script.run` again without `dry_run`. Otherwise show the counts and ask.
4. Report the holes and checks before and after. Say that Undo restores the book.

Do not send long lists of hole ids. Do not say the book changed when `changed` is false.

## Transform with the model editor

French: éditeur de modèle, model editor, graphe, boîte de script, transformation.

`command` `model.build` with a script box linked to an `open_book` box, then `command` `model.run`. The open book stays as it is and a new book opens. `query` target `model` reads the graph.

## Import MIDI

French: importer un MIDI, ouvrir un mid, transposition.

1. `command` `midi.scan` with `args.path` or `args.name`.
2. `command` `midi.fit` with the same file and `args.instrument`.
3. Show notes, range, key, coverage, ranked transpositions, and unmatched pitches.
4. Propose the best transposition so the person can import and then work the book.
5. After they accept, `command` `midi.import` with `args.confirm` true and the accepted `args.semitones`.

Do not import on the first turn. `midi.import` without confirm returns `needs_confirm`.

## Export

French: exporter WAV, Ogg, PDF, film, MIDI.

`command` `export.wav`, `export.ogg`, `export.pdf`, `export.movie`, or `export.midi`. Optional `args.path`. Show title, instrument, format, and the written path. An existing file returns `needs_confirm`. Ask, then call again with `confirm` true.

## List the library

French: quels cartons, quels instruments, bibliothèque.

`query` target `library`. List instrument names and book names. Change nothing.
