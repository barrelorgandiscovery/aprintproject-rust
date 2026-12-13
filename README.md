# APrint Studio

Desktop studio for barrel-organ books. It opens the carton files and instrument bundles of the APrint studio, draws the holes, and lets you edit, check, and hear them.

The interface is English, French, Dutch, and German. A book is a `.book` XML file (namespaces 2010, 2012, 2014, and 2016). A scale is a `.gamme` file, usually inside an `.instrumentbundle` with the instrument’s SoundFont.

Copyright (C) 2026 Patrice Freydiere. Licensed under the GNU GPL v3.0 or later. See [License](#license).

## What you can do

- Open a book, edit the holes, undo and redo, and save (including the 2010 namespace).
- Import MIDI, play the book through the instrument SoundFont, and export WAV or MIDI.
- Open an instrument folder, edit an instrument, and run Lua scripts stored with that folder.
- Build a processing graph in the model editor, including Lua script boxes.
- Train and read holes from a carton scan.

The scripting guide is published at <https://barrelorgandiscovery.github.io/aprintproject-rust/>.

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

The scripting reference and tutorial live in `docs/scripting` and are an [mdBook](https://rust-lang.github.io/mdBook/). GitHub Actions publishes that book, with a short home page, to GitHub Pages on every push to `main` that changes `docs/` or the pages workflow.

To read it locally:

```bash
cargo install mdbook
mdbook serve docs/scripting
```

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
