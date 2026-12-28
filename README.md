# APrint Studio

See a barrel-organ book the way the instrument reads it: holes on the carton, a staff score of those same holes, and the organ’s own sound on the red line.

This Pierre Louis version is a new generation of APrint Studio. Features are implemented and tested with AI.

The demonstration book is *Surprise Fox*, arranged by Tom Meijer, the Dutch originator of this creation. APrint Studio shows a view of his book. The holes, the arrangement, and the music are his.

**Try it in the browser, with nothing to install:** [https://barrelorgandiscovery.github.io/aprintproject-rust/studio/](https://barrelorgandiscovery.github.io/aprintproject-rust/studio/)

<video controls poster="docs/images/surprise-fox.jpg" src="docs/images/surprise-fox.mp4"></video>

*Surprise Fox* on a 52-note Limonaire, scrolling while the organ plays. Tom Meijer arranged the book. The studio is the view: carton, score, and the red line.

<video controls poster="docs/images/new-features.jpg" src="docs/images/new-features.mp4"></video>

New features in this generation: the carton and the staff score share the red playhead, the instrument bundle keeps the organ’s picture with its scale and samples, and the model editor turns a MIDI file into a 52 Limonaire book on a wired graph. The same book window runs in the browser.

![Surprise Fox on a 52 Limonaire: the carton of holes above, the staff score of those same holes below, and the red playhead through both.](docs/images/score.png)

*Surprise Fox* on a 52-note Limonaire. The carton is the strip the organ reads. The staff under it is the same holes, one staff per pipe stop, plus percussion. The red line is the moment being played.

A synthesizer plays notes. A sequencer stores MIDI events. APrint keeps the `.book` a barrel organ, street organ, or fairground organ will play: paper speed in millimetres per second, pipe stops, register holes, and the gaps a punch needs. Import MIDI, arrange the holes, hear the Limonaire samples, then export WAV, a scrolling movie, or a PDF at 1 mm = 1 mm.

This repository is the next APrint Studio, written in Rust. The Java studio people already use is [APrint Studio](https://github.com/barrelorgandiscovery/aprintproject). The association site is [barrel-organ-discovery.org](https://www.barrel-organ-discovery.org). The same books and instrument bundles open here. Punching machines and the online instrument warehouse are still ahead. Start the desktop studio with `--mcp` to let an LLM host read the open books and windows; the [MCP tutorial](docs/mcp/README.md) lists the prompts. The optional in-studio assistant is described in the [assistant guide](docs/assistant/README.md). The crate layout, MCP channel, and preference storage are in the [implementation notes](docs/implementation/README.md).

The interface is English, French, Dutch, and German. Open source, GNU GPL v3.0 or later. See [License](#license).

Copyright (C) 2026 Patrice Freydiere.

## See the studio

<video controls poster="docs/images/new-features.jpg" src="docs/images/new-features.mp4"></video>

A short film of this build. *Surprise Fox* plays with the carton above and the staff score below. Then the 52 Limonaire Fournier bundle, and the model editor graph that reads a MIDI file onto that scale.

![Carousel of this version: carton and score, the organ in its bundle, the keyboard of recordings, and a graph of MIDI, book, and script](docs/images/features.gif)

Four frames from this build. Carton and score share the playhead. The bundle keeps the organ’s picture with the scale and the samples. The Sounds page chooses the recording for each note. The model editor places a MIDI file, a script box, and a MIDI distributor on one graph.

| Carton and score | The organ in its bundle |
|---|---|
| ![Carton above, staff score below, red playhead through both](docs/images/score.png) | ![52 Limonaire Fournier bundle: street organ photograph, paper width, pipe-stop bars](docs/images/instrument.png) |
| Click a note and the hole is selected. The score has its own zoom. Octave, pick, and ligature edit those holes. | Picture, scale, samples, drums, and scripts travel with the instrument. |

| Recordings on the keyboard | MIDI, book, and script on one graph |
|---|---|
| ![Sounds page: piano keyboard mapping samples onto scale notes](docs/images/sounds.png) | ![Model editor: MIDI File Reading, Script Box, and Midi Distributor on the graph](docs/images/model-graph.png) |
| A sample covers a span of keys. Each note names its pipe stop. | Drag a box, link the pins, and turn MIDI into holes. |

![Surprise Fox on the 52 Limonaire carton, pipe-stop bands, red playhead at 0:03](docs/images/book.png)

The carton view alone: *Surprise Fox*, Tom Meijer’s book, with chant, accompaniment, bass, and drums as colored bands.

## Why this domain needs its own studio

| | What it is built for | What a barrel-organ book still needs |
|---|---|---|
| Synthesizer | Play samples or oscillators from notes | The organ’s scale, pipe stops, and register changes |
| Sequencer or DAW | Arrange MIDI or audio on a timeline | Millimetres of carton, paper speed, hole length, and the gap before the next hole |
| Notation editor | Write a page of music | The punchable strip the instrument actually reads |
| APrint Studio | Keep the book, show the score, hear the organ | Carton, staff, samples, checks, and export in one window |

Search terms that land here: barrel organ, street organ, fairground organ, orgue de Barbarie, orgue Limonaire, draaiorgel, Drehorgel, book music, carton, MIDI to book.

## What you can do in this build

| See | Do |
|---|---|
| ![Carton and score](docs/images/score.png) | Open a `.book`, edit holes, read the staff, hear the samples |
| ![Instrument bundle](docs/images/instrument.png) | Edit scale, picture, sounds, drums, and scripts |
| ![Model graph](docs/images/model-graph.png) | Turn MIDI, a book, and Lua into holes |
| ![Sounds keyboard](docs/images/sounds.png) | Map each recording onto the organ’s notes |

Also in this build: MIDI import, checks for short holes, short gaps, and overlaps; recognition from a carton photograph; WAV, Ogg, MIDI, movie, and PDF export; the book window in the browser.

## Vision

The book stays the file the organ plays. The score is how a musician reads that book. The next steps keep that pair: punch and laser from the same carton, a warehouse of instruments, library search, and an arranging desk where a person and an agent work on the same holes. The browser page is the public door. The desktop studio is the workshop.

## Video and share copy

Paste this when you publish the repository, a release, or a film of the studio.

**Title.** APrint Studio — a view of Tom Meijer’s Surprise Fox

**One line.** A new generation of APrint Studio, tested and built with AI. The film is *Surprise Fox*, Tom Meijer’s book. The studio shows a view of that creation.

**Description.**

```
APrint Studio is the barrel-organ workshop: carton, staff score, and the instrument’s own samples. This Pierre Louis version is a new generation, tested and built with AI.

The demonstration is Surprise Fox, arranged by Tom Meijer, the Dutch originator of this book. The software shows a view of his creation: the carton the organ reads, the staff of those same holes, and the Limonaire samples.

A synthesizer plays notes. A sequencer stores MIDI. This studio keeps the book the organ reads — paper speed, pipe stops, register holes — and draws those holes as a score under the carton.

Try it with nothing to install:
https://barrelorgandiscovery.github.io/aprintproject-rust/studio/

Source:
https://github.com/barrelorgandiscovery/aprintproject-rust

Open Surprise Fox. Press Play. The red line is the moment the organ is reading. Import MIDI. Arrange octaves, picked notes, and ligatures. Export WAV or a scrolling movie.

Barrel organ · street organ · orgue de Barbarie · draaiorgel · Drehorgel · book music
```

**Suggested chapters for a screen film of Surprise Fox.** 0:00 Open Tom Meijer’s book. 0:12 Carton and red line. 0:28 Staff score under the book. 0:45 Hear the 52 Limonaire. 1:05 The arrangement as holes. 1:25 Export the movie of that same book.

**GitHub About.** A new generation of APrint Studio, tested and built with AI. Demonstration: Surprise Fox, Tom Meijer’s book. The studio shows a view of that creation.

**GitHub topics.** `barrel-organ` `street-organ` `book-music` `mechanical-organ` `midi` `rust` `webassembly` `soundfont`

## A book on the scale

![Surprise Fox on the 52 Limonaire scale. The reading line crosses a descending chant, with accompaniment, bass, and drums, and the side panel names the instrument that plays it.](docs/images/book.png)

*Surprise Fox* is Tom Meijer’s 52-note book, the demonstration for this version. Play is at 0:03, on the red line: that is the moment the instrument is reading. Chant, accompaniment, bass, and drums are the colored bands. The side of the window names the scale, the hearing bank, and the title, names, and arrangement brief stored with the book. Hearing uses the 52 Limonaire Fournier bank, which is the synthesizer for that organ. The studio shows a view of the book. The creation stays Tom Meijer’s.

A book is a `.book` XML file (namespaces 2010, 2012, 2014, and 2016). A scale is a `.gamme` file, kept with the instrument’s picture and SoundFont in an `.instrumentbundle`. What the browser can do, and what stays on the desktop, is in [specs/online.md](specs/online.md). The steps for leaving the Java studio are in the [changelog](CHANGELOG.md).

## An instrument, and the notes it plays

![Instrument editor for 52 Limonaire Fournier, with a photograph of the street organ, paper width, and pipe-stop bars](docs/images/instrument.png)

An instrument bundle holds the name, a picture, the scale, the samples, and the Lua scripts that travel with it. This bundle is the 52 Limonaire Fournier: 200 mm paper, 52 tracks, 60 mm/s, with bass, accompaniment, and chant as colored bars.

![Sounds page: a keyboard used to map recordings onto the scale notes](docs/images/sounds.png)

The Sounds page chooses which recording plays each note. A sample covers a span of the keyboard, and each scale note names the pipe stop it belongs to.

## The synthesizer in the program

The synthesizer is compiled into the studio. It is the Rust crate `fluidsynth-rs`, a SoundFont player, in the playback crate. The original studio heard a book through Gervill, inside the Java runtime. Here the synthesizer, the window, and `aprint` are one binary. On Linux that binary links ALSA (`libasound.so.2`) so the samples can reach the sound device.

The studio and `aprint` share one player: play from a time, stop, and read the position. Play opens the SoundFont from the instrument bundle, with 256 voices and 128 channels, at 44,100 Hz, stereo. It renders the carton once into a buffer. The device then copies samples out of that buffer and publishes how far it has read. That published time is the playhead. The WAV export is the same buffer. In the browser the same render is given to the page's audio context, and the playhead is that context's clock.

The footprint is that buffer and that position. Hearing lives in the program that already draws the carton. The synthesizer is a crate in that binary, beside the window.

The synthesizer runs while the buffer is built, on the thread that asked to play. The device callback only copies, and it publishes the playhead as it goes. The book window is a wgpu surface. A frame draws the holes in view, the time ruler, and the playhead, and it keeps drawing while the device plays the buffer. The paint path borrows the open book. It submits the holes on screen.

Because the sound and the window share the process, the carton follows the samples. While a book plays, the view scrolls so the playhead stays on screen. Press a track and drag along the carton: the holes open at that instant light up and keep sounding until that set changes, or until you release. On the desktop the synthesizer holds that chord from the note list the window just computed. Pipe stops latched at that time are part of the chord. In the browser the same drag holds oscillators. The bundle's SoundFont is loaded with the instrument folder, on the desktop.

## A learned reader, in the same program

Tools → Recognition paints hole and paper on a carton photograph. Train and read fits a small pixel network in this process, by backpropagation, on those labels. A fit uses at most 2,000 samples of each class. The default window is 5 by 5 pixels: the centre, the inner mean, the window mean, and the change across those five pixels. A hole on a carton is wider than one pixel and only slightly lighter than the paper, so that change is the signal. The other windows are a 3 by 3 contrast, a 3 by 3 patch of grey samples, and a 5 by 5 patch. The weights stay in memory as ordinary floating-point values. The network writes one probability image. The column reader already used for a grey threshold turns the bright pixels into holes, and those holes can be saved on the book.

The original studio classified those pixels with Fiji and Trainable Weka. This reader is the network above, in the same binary as the synthesizer and the book window. The terminal `aprint-recognize` still reads by grey threshold. A saved network is not loaded on that command yet. The learning in this build is the hole reader.

## Where the rewrite stands

| | In this build | Still ahead |
|---|---|---|
| Books | New book, open, open recent, save, and save as the 2010 namespace. Several books at once. Undo, copy, paste, delete, merge overlaps, transpose. Title, names, and arrangement brief on **This book**. | |
| View | Pan, zoom, fit, a time ruler, pipe-stop colors, the playhead. Staff score under the carton, sharing that playhead, with its own zoom. | |
| Hearing | Play from the playhead, stop, and rewind. Import MIDI into a book. `aprint` and the File menu export WAV, Ogg, MIDI, a scrolling movie, and a PDF of the printed book. | |
| Checks | Short holes, short gaps, and overlaps, listed beside the book. Choosing one shows those holes. | |
| Instruments | Open a folder of bundles. Edit the scale, the picture, the sounds, the drums, and the scripts stored in the bundle. | The online warehouse that copies bundles down. |
| Scripts | Lua on the open book, and the same engine in a model-editor script box. The [scripting guide](https://barrelorgandiscovery.github.io/aprintproject-rust/) is the reference. | |
| Score | Staff reading of the holes. Fold, zoom in, and zoom out on that staff. Octave up, octave down, pick notes, ligature. | Printed page layout of that staff. |
| Model editor | A graph of boxes: MIDI in, a scale’s tracks, an open book, a script. | |
| Recognition | A window that reads holes from a carton picture, trains on labels you paint, and can save a book. | |
| Machines | | Punch and laser output, G-code, and the scan wizard that builds a strip from a camera or a film. |
| Library | The bundles you point the studio at, including the ones shipped in `data/repository`. | Search across that library. |
| Web | A WebAssembly build of the book window, with the shipped instruments. Open a `.book` from the File menu, or drop one on the page. Hearing uses the browser’s audio and the instrument samples. | |
| Agent | Start with `--mcp`. An LLM host reads the desk and runs the same commands as the menus. | |

## In the browser

Open [APrint Studio online](https://barrelorgandiscovery.github.io/aprintproject-rust/studio/). The same studio compiles to WebAssembly and starts on a page canvas (`WebHandle` in `crates/aprint-studio/src/web.rs`). GitHub Pages publishes that build. The page loads the instrument bundles in `data/repository`, so a visitor can open a book, see the carton and the staff score, choose its instrument, and hear the samples with nothing to install.

The working address is that Pages URL. GitHub lists the source files of this repository.

The model editor, the book scripts, recognition, film capture, and the desktop exports stay on the desktop studio. A local folder of instruments is also desktop-only: the browser uses the shipped bundles. The full split is [Online and local studio](specs/online.md).

To build and serve the page from this directory:

```bash
./launch-web-studio.sh
```

Languages and preferences are in this build. With no saved language, the page follows the browser locale among English, French, Dutch, and German. The command-line tool `aprint` (check, play, export) stays a native program.

## Compared with the original studio

The original is [APrint Studio](https://github.com/barrelorgandiscovery/aprintproject) **2022.12.1384**, the Java application on [barrel-organ-discovery.org](https://www.barrel-organ-discovery.org). This rewrite keeps the same books and the same instrument bundles. The matrix is that application against this repository today.

| | Original studio | This rewrite |
|---|---|---|
| Books | New book, open, save, save as 2010, several books at once | The same, and open a recent book |
| Editing | Create, cut, select, copy, paste, delete, space, scale, undo, redo | The same, and merge overlaps. Transpose is a command on the book; the original does that through MIDI import and a convert script |
| Markers | Named markers, and a list that moves or copies a span | Ahead |
| View | Pan, zoom, zoom to a rectangle, fit, time ruler, pipe-stop colors, pitch colors, measure | Pan, zoom, zoom to a rectangle, fit, ruler, pipe-stop colors, pitch colors. Staff score under the carton, with its own zoom. Measure is ahead |
| Hearing | Play, a speed slider, stop, rewind, and a MIDI port | Play, stop, rewind, and play-at-time. The speed slider and a MIDI port are ahead |
| Exchange | MIDI and KAR import. Export WAV, MIDI, Ogg, and a movie | MIDI import. `aprint` and the File menu export WAV, MIDI, Ogg, a movie, and a PDF of the printed book |
| Checks | Short holes and short gaps. Overlaps come out of a MIDI import | Short holes, short gaps, and overlaps on the open book |
| Instruments | Bundles, a scale editor, an instrument editor, warehouse copies, a name filter | A folder of bundles and the instrument editor (scale, picture, sounds, drums, scripts). The warehouse is ahead |
| Scripts | A Groovy console and the shipped book commands | Lua on the open book, and the same engine in a model-editor box. The [scripting guide](https://barrelorgandiscovery.github.io/aprintproject-rust/) is the reference |
| Model editor | A graph from MIDI or a book to holes | The same idea, in this build |
| Recognition | Disk unwrap, book-edge straightening, recognition on the open book, a scan wizard | A trainer on a carton picture, and Book image from a video. The wizards are ahead |
| Machines | Punch plan, laser, G-code, CAD, and PerfoCommander | Ahead |
| Print | Preview and print | PDF of the printed book, one page per slice, at 100% |
| Search | Search the library and open a result | Ahead |
| Agent | A local server, only when the process is started with it on | The same idea: `--mcp`, three tools, loopback port 9090 |
| Help | Help, About, a defect report, a label translator | About, with Help and the language choice. Reports and the translator are ahead |
| Languages | English, French, German, Italian, Spanish | English, French, Dutch, German |
| Browser | A desktop application | A WebAssembly book window, with the shipped instruments, published on the project site |

## Programs

| Program | What it is |
|---|---|
| `aprint-studio` | The studio window |
| `aprint` | Check a book, play it, or export WAV, Ogg, MIDI, and a movie |
| `aprint-model-editor` | The model graph on its own |
| `aprint-recognize` | Terminal player for a carton picture |
| `aprint-recognize-gui` | The same recognition window as Tools → Recognition |

Release archives for Linux (x86_64), Windows (x86_64), and macOS (Apple Silicon) are built by GitHub Actions. Pushing a tag `v*` (for example `v0.3.0-beta.1`) also attaches those archives to a GitHub release. Each archive contains the five programs, this file, `LICENSE`, and `data/repository`.

On Linux the studio links against ALSA (`libasound.so.2`), which is the usual desktop sound library.

## Build from source

Install a stable Rust toolchain from <https://rustup.rs>. On Linux, also install a C compiler, `pkg-config`, and the ALSA headers:

```bash
sudo apt-get install build-essential pkg-config libasound2-dev
```

Then, from this directory:

```bash
cargo run --release -p aprint-studio --bin aprint-studio -- --repository data/repository
```

`--repository` is a folder of `.instrumentbundle` files. The studio lists those instruments at startup. Without the flag, choose the folder from the File menu.

The model editor on its own takes the same flag. That folder supplies the scales and instruments the graph can use. The window does not choose the folder.

```bash
cargo run --release -p aprint-model-editor -- --repository data/repository
```

`--language` selects the interface language and overrides the saved one. The codes are `en`, `fr`, `nl`, and `de`. The studio remembers that choice for the next launch.

```bash
cargo run --release -p aprint-studio -- --repository data/repository --language fr
```

A path on the command line opens that file. A file manager can pass it on double-click. A `.book` opens in the studio. An `.instrumentbundle` opens in the instrument editor.

```bash
cargo run --release -p aprint-studio -- --repository data/repository data/52-surprise-fox.book
```

The command-line tool is `aprint`. A release archive names that program `aprint`. From this directory the same arguments follow `cargo run --release -p aprint-cli --`. `aprint help export-movie` lists every movie flag.

`export-wav` and `export-ogg` write the performance the studio plays: 44,100 Hz, stereo, until the last hole. The WAV file is 16-bit. The Ogg file is that sound as Vorbis, about 128 kbps. `--sf2` is a SoundFont 2 file. Without it, notes are tones and percussion is the embedded General MIDI drum kit.

`export-midi` writes a standard MIDI file of the holes. It does not use a SoundFont.

`export-pdf` writes the printed book. Each page is one slice of the strip at 100%: 1 mm on the page is 1 mm of carton, so the sheet can be punched. A carton wider than the page stops the command, which names a taller page that still fits at 100%. Time runs from right to left when the scale moves the book that way, and the next page continues where the previous page stopped. The default page is A4 portrait. `--paper` is `a4`, `a3`, or `letter`. `--landscape` turns the page. File → Export PDF… asks for the same choices, then a path.

`export-scale-pdf` writes one page of a `.gamme` drawing at 100%: 1 mm on the page is 1 mm of the paper. A drawing larger than the page stops the command, which names a page that still fits. The default page is A4 portrait. The instrument editor File menu and the Scale page offer the same PDF.

`export-movie` writes a film of the book scrolling while it plays, at 25 frames per second, from the start through the book length plus 3 seconds. A `.mp4` is AV1 video and Opus audio. A `.mov` is JPEG frames and 16-bit PCM. The soundtrack is the same as the WAV export. Silence fills the picture when the sound is shorter, and the last frame holds when the sound is longer. The picture defaults to 600 by 400 pixels. `--width` and `--height` set the size, from 16 to 4096 pixels. An MP4 needs an even width and height. Holes and the playhead are always drawn. The time ruler, track lines, and markers start on. `--no-ruler`, `--no-track-lines`, and `--no-markers` leave those out. `--pipe-stops`, `--barlines`, `--tempo`, `--registration`, and `--errors` draw those layers.

```bash
cargo run --release -p aprint-cli -- check data/52-surprise-fox.book
cargo run --release -p aprint-cli -- export-midi data/52-surprise-fox.book surprise-fox.mid
cargo run --release -p aprint-cli -- export-wav data/52-surprise-fox.book surprise-fox.wav --sf2 instrument.sf2
cargo run --release -p aprint-cli -- export-ogg data/52-surprise-fox.book surprise-fox.ogg --sf2 instrument.sf2
cargo run --release -p aprint-cli -- export-movie data/52-surprise-fox.book surprise-fox.mp4 --sf2 instrument.sf2
cargo run --release -p aprint-cli -- export-movie data/52-surprise-fox.book surprise-fox.mov --width 1280 --height 720 --pipe-stops --no-ruler
cargo run --release -p aprint-cli -- export-pdf data/52-surprise-fox.book surprise-fox.pdf
cargo run --release -p aprint-cli -- export-pdf data/52-surprise-fox.book surprise-fox.pdf --paper a3 --landscape
cargo run --release -p aprint-cli -- export-scale-pdf crates/aprint-repository/assets/demo.gamme demo.pdf
```

## Documentation

The published guide is French first, then English, German, and Dutch. French is the version the site opens. The pages are the scripting reference and tutorial, an [mdBook](https://rust-lang.github.io/mdBook/). GitHub Actions publishes them, with a short home page in each language, the MCP tutorial, and the browser studio, on every push to `main` that changes the guide, the studio, the shipped instruments, or the pages workflow. Each home page includes the `aprint` export commands and a link to the studio.

- [Français](https://barrelorgandiscovery.github.io/aprintproject-rust/)
- [English](https://barrelorgandiscovery.github.io/aprintproject-rust/en/)
- [Deutsch](https://barrelorgandiscovery.github.io/aprintproject-rust/de/)
- [Nederlands](https://barrelorgandiscovery.github.io/aprintproject-rust/nl/)
- [Studio in the browser](https://barrelorgandiscovery.github.io/aprintproject-rust/studio/)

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
- The score symbol font `crates/aprint-studio/assets/score/guido2.ttf` is the GUIDO font, Mozilla Public License 2.0.
