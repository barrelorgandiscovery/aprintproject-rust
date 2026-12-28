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

`command` `play.start` or `play.stop`. Hearing needs an instrument with samples. A silent book is not a missing hole.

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

## Analyze holes or add chords

French: fondamentale, accords, analyse, ajoute les bons accords.

1. `query` target `holes` once. Each hole has `track`, `midi`, `start_us`, and `length_us`.
2. `query` target `scale` once. Each track has `index`, `kind`, `midi`, and `group`.
3. If the person asked to add chords, `command` `hole.add` for each needed note on an existing track.
4. Reply with the fundamental and what changed. Say that Undo restores the book.

There is no query target `tracks`, `notes`, `groups`, `fundamental`, or `chord`. Use `scale` and `holes`.

## List the library

French: quels cartons, quels instruments, bibliothèque.

`query` target `library`. List instrument names and book names. Change nothing.
