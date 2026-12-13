# APrint Studio

A desktop studio for barrel-organ books. Open a carton, see the holes on the scale, edit them, and hear the instrument.

**This is a new implementation, and it is in progress.** The studio people already use is a Java application. This repository is that studio rewritten in Rust. The book window, the instrument editor, playback, and scripting are far enough along to use on a desktop. A WebAssembly build opens that book window in a browser, with no install, and that path is not ready for a first visit yet. Machine punching, the online instrument warehouse, and an agent interface are still ahead.

The interface is English, French, Dutch, and German. A book is a `.book` XML file (namespaces 2010, 2012, 2014, and 2016). A scale is a `.gamme` file, kept with the instrument’s picture and SoundFont in an `.instrumentbundle`.

Copyright (C) 2026 Patrice Freydiere. Licensed under the GNU GPL v3.0 or later. See [License](#license).

## This version (in progress)

![Carousel of this version: the book on its scale, the organ in its bundle, the keyboard of recordings, and a graph of MIDI, book, and script](docs/images/features.gif)

Four frames from this build, held a few seconds each. The book shows the holes on the scale and the overlaps the checker found. The bundle keeps the organ’s picture with the scale and the samples. The Sounds page chooses the recording for each note. The model editor places a MIDI file, the book, and a script box on one graph.

## A book on the scale

![Book window for Les pantins: colored tracks of holes, a time ruler, and a list of overlaps](docs/images/book.png)

*Les pantins* on a 49-note Limonaire scale. Each band is a track, colored by its pipe stop. The ruler is time along the carton. The list on the right is the checker: here, holes that overlap on the same track. Play starts from the playhead.

## An instrument, and the notes it plays

![Instrument editor for 49 Limonaire, with a photograph of the organ](docs/images/instrument.png)

An instrument bundle holds the name, a picture, the scale, the samples, and the Lua scripts that travel with it. The figures beside the picture are that bundle: 49 tracks, five pipe-stop groups, 60 mm/s.

![Sounds page: a keyboard used to map recordings onto the scale notes](docs/images/sounds.png)

The Sounds page chooses which recording plays each note. A sample covers a span of the keyboard, and each scale note names the pipe stop it belongs to.

## Where the rewrite stands

| | In this build | Still ahead |
|---|---|---|
| Books | New book, open, save, and save as the 2010 namespace. Several books at once. Undo, copy, paste, delete, merge overlaps, transpose. | |
| View | Pan, zoom, fit, a time ruler, pipe-stop colors, the playhead. | |
| Hearing | Play from the playhead, stop, and rewind. Import MIDI into a book. `aprint` exports WAV and MIDI. | Ogg and movie export. |
| Checks | Short holes, short gaps, and overlaps, listed beside the book. Choosing one shows those holes. | |
| Instruments | Open a folder of bundles. Edit the scale, the picture, the sounds, the drums, and the scripts stored in the bundle. | The online warehouse that copies bundles down. |
| Scripts | Lua on the open book, and the same engine in a model-editor script box. The [scripting guide](https://barrelorgandiscovery.github.io/aprintproject-rust/) is the reference. | |
| Model editor | A graph of boxes: MIDI in, a scale’s tracks, an open book, a script. | |
| Recognition | A window that reads holes from a carton picture, trains on labels you paint, and can save a book. | |
| Machines | | Punch and laser output, G-code, and the scan wizard that builds a strip from a camera or a film. |
| Library | The bundles you point the studio at, including the ones shipped in `data/repository`. | Search across that library. |
| Web | A WebAssembly build of the book window. Open a `.book` from the File menu, or drop one on the page. Hearing uses the browser’s audio. | A hosted page whose first session is complete: an instrument already there, the carton audible, and nothing to install. |
| Agent | | A local server another program can call. |

## In the browser

The same studio compiles to WebAssembly and starts on a page canvas (`WebHandle` in `crates/aprint-studio/src/web.rs`). The aim is a hosted service: someone opens the page and works on a carton without installing the program on the computer.

That build is not feature-complete, and it is not a good first session yet. The model editor, the book scripts, recognition, and film capture are desktop-only. The instrument folder, which is how the desktop studio loads a scale and a SoundFont, is part of the desktop build, so a visitor cannot yet open the page and hear a book the way the screenshots do.

A contribution that makes this first visit work — a book, an instrument, and sound, with nothing to install — is welcome.

Languages, preferences, and the command-line tool `aprint` (check, play, export) are in this build.

## Compared with the original studio

The original is APrint Studio **2022.12.1384**, the Java application. This rewrite keeps the same books and the same instrument bundles. The matrix is that application against this repository today.

| | Original studio | This rewrite |
|---|---|---|
| Books | New book, open, save, save as 2010, several books at once | The same |
| Editing | Create, cut, select, copy, paste, delete, space, scale, undo, redo | The same, and merge overlaps. Transpose is a command on the book; the original does that through MIDI import and a convert script |
| Markers | Named markers, and a list that moves or copies a span | Ahead |
| View | Pan, zoom, zoom to a rectangle, fit, time ruler, pipe-stop colors, pitch colors, measure | Pan, zoom, zoom to a rectangle, fit, ruler, pipe-stop colors, pitch colors. Measure is ahead |
| Hearing | Play, a speed slider, stop, rewind, and a MIDI port | Play, stop, rewind, and play-at-time. The speed slider and a MIDI port are ahead |
| Exchange | MIDI and KAR import. Export WAV, MIDI, Ogg, and a movie | MIDI import. `aprint` exports WAV and MIDI. Ogg and movie are ahead |
| Checks | Short holes and short gaps. Overlaps come out of a MIDI import | Short holes, short gaps, and overlaps on the open book |
| Instruments | Bundles, a scale editor, an instrument editor, warehouse copies, a name filter | A folder of bundles and the instrument editor (scale, picture, sounds, drums, scripts). The warehouse is ahead |
| Scripts | A Groovy console and the shipped book commands | Lua on the open book, and the same engine in a model-editor box. The [scripting guide](https://barrelorgandiscovery.github.io/aprintproject-rust/) is the reference |
| Model editor | A graph from MIDI or a book to holes | The same idea, in this build |
| Recognition | Disk unwrap, book-edge straightening, recognition on the open book, a scan wizard | A trainer on a carton picture, and Book image from a video. The wizards are ahead |
| Machines | Punch plan, laser, G-code, CAD, and PerfoCommander | Ahead |
| Print | Preview and print | Ahead |
| Search | Search the library and open a result | Ahead |
| Agent | A local server, only when the process is started with it on | Ahead |
| Help | Help, About, a defect report, a label translator | About. Help, reports, and the translator are ahead |
| Languages | English, French, German, Italian, Spanish | English, French, Dutch, German |
| Browser | A desktop application | A WebAssembly book window. A hosted first session, with an instrument and sound and nothing to install, is ahead |

## Programs

| Program | What it is |
|---|---|
| `aprint-studio` | The studio window |
| `aprint` | Check a book, play it, or export WAV and MIDI |
| `aprint-model-editor` | The model graph on its own |
| `aprint-recognize` | Terminal player for a carton picture |
| `aprint-recognize-gui` | The same recognition window as Tools → Recognition |

Release archives for Linux (x86_64), Windows (x86_64), and macOS (Apple Silicon) are built by GitHub Actions. Pushing a tag `v*` (for example `v0.1.0`) also attaches those archives to a GitHub release. Each archive contains the five programs, this file, `LICENSE`, and `data/repository`.

On Linux the studio links against ALSA (`libasound.so.2`), which is the usual desktop sound library.

## Build from source

Install a stable Rust toolchain from <https://rustup.rs>. On Linux, also install a C compiler, `pkg-config`, and the ALSA headers:

```bash
sudo apt-get install build-essential pkg-config libasound2-dev
```

Then, from this directory:

```bash
cargo run --release -p aprint-studio -- --repository data/repository
```

`--repository` is a folder of `.instrumentbundle` files. The studio lists those instruments at startup. Without the flag, choose the folder from the File menu.

`--language` selects the interface language and overrides the saved one. The codes are `en`, `fr`, `nl`, and `de`. The studio remembers that choice for the next launch.

```bash
cargo run --release -p aprint-studio -- --repository data/repository --language fr
```

A path on the command line opens that file. A file manager can pass it on double-click. A `.book` opens in the studio. An `.instrumentbundle` opens in the instrument editor.

```bash
cargo run --release -p aprint-studio -- --repository data/repository tunes/plain.book
```

The command-line tool:

```bash
cargo run --release -p aprint-cli -- check tune.book
cargo run --release -p aprint-cli -- export-midi tune.book tune.mid
cargo run --release -p aprint-cli -- export-wav tune.book tune.wav --sf2 instrument.sf2
```

## Documentation

The published guide is French first, then English, German, and Dutch. French is the version the site opens. The pages are the scripting reference and tutorial, an [mdBook](https://rust-lang.github.io/mdBook/). GitHub Actions publishes them, with a short home page in each language, on every push to `main` that changes `docs/` or the pages workflow.

- [Français](https://barrelorgandiscovery.github.io/aprintproject-rust/)
- [English](https://barrelorgandiscovery.github.io/aprintproject-rust/en/)
- [Deutsch](https://barrelorgandiscovery.github.io/aprintproject-rust/de/)
- [Nederlands](https://barrelorgandiscovery.github.io/aprintproject-rust/nl/)

The English book that the binding test checks is `docs/scripting`. French, German, and Dutch are `docs/l10n/fr`, `docs/l10n/de`, and `docs/l10n/nl`.

To read one language locally:

```bash
cargo install mdbook
mdbook serve docs/l10n/fr
```

`scripts/build-docs-site.sh` assembles all four into `site/`.

In the repository settings, GitHub Pages must use **GitHub Actions** as the source. The first push of `.github/workflows/docs.yml` to `main` creates the site.

## Development

The quality gate is Clippy, and it fails on any warning:

```bash
./check.sh
```

Tests:

```bash
cargo test --workspace
```

`third_party/egui-snarl` and `third_party/egui-scale` are vendored so they build against this studio’s egui. `./check.sh` does not lint them. Do not edit `third_party/`.

## License

This program is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.

The license text is [`LICENSE`](LICENSE).

Two trees keep their own licenses:

- `third_party/egui-snarl` and `third_party/egui-scale` are MIT OR Apache-2.0.
- The icons under `crates/aprint-studio/assets/icons/` are Phosphor Icons, MIT.
