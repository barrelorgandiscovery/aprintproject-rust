# Functional specification

This is what APrint Studio **2022.12.1384** lets a person do. The source is `/home/use/aprintproject`, read against the studio that `spec/description-fonctionnelle.md` describes and against the windows, files, and scripts that studio actually opens. It describes the product, not the Java classes and not the Rust crates.

Use the identifiers (`F-01`, `F-02`, …) when a change claims to cover a function. **First cut** is the slice fixed in [Rules](../00-rules.md). **Later** is still part of the product and waits until that function is implemented. **Absent** means this version does not offer the command, so it is not a target.

A function is done when the observable result in its document holds on a file the Java studio can also open. New product behavior is a change to the document that owns that function. [Availability](availability.md) says which of these results a person can reach in the build of 5 December 2026, and which defects of that build are not part of the result.

## Documents

| Document | What it covers | Identifiers |
|---|---|---|
| [Objects and files](objects.md) | Book, scale, instrument bundle, SoundFont, `.gamme`, `.book` | F-01 – F-13 |
| [Workstation](workstation.md) | Application folder, instrument bundles, open books, options | F-14 – F-19 |
| [Book window](book.md) | Toolbars, hole editing, playhead, markers, score under the carton. The strip image behind the holes is [Recognition](recognition.md) | F-20 – F-31, F-62 – F-70, F-79 – F-81 |
| [Hearing and exchange](hearing.md) | MIDI, play, WAV, and the other exports | F-32 – F-38 |
| [Scales and instruments](scales.md) | Scale window, printing a scale, instrument editor, sound mapping | F-39 – F-41, F-71 – F-72 |
| [Instruments and scales](instruments.md) | The format and the capabilities a screen reads from a scale, and where that definition is shown | — |
| [Scale editor component](scale-editor.md) | The panel that edits one scale, shared by the scale window and the instrument editor | — |
| [Scripts and search](scripts.md) | Shipped book commands, console, library search, model editor. The book-view console is [Book scripts](../07-book-scripts.md) | F-42 – F-48 |
| [Punch, scan, recognition](machines.md) | Punch, laser, and scan | F-49 – F-54 |
| [Recognition](recognition.md) | Strip image on the book, video to a book image, disk and book-edge wizards, hole recognition | F-55, F-56, F-73 – F-78 |
| [Agent, help, and limits](agent.md) | External control of the session and the desk, help, and what this version does not include | F-57 – F-61 |
| [Availability](availability.md) | What this build reaches, and the defects that are not requirements | — |

## First cut

F-01, F-03 through F-07, F-09 (the registry), F-10 through F-15, F-17, F-20 through F-28, F-32, F-33, F-35, F-37, F-39, F-42 through F-45, and F-62 through F-70.

Everything tagged **Later** stays until it is implemented.
