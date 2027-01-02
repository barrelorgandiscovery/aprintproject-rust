# Online and local studio

The same book window runs in two places. **Local** is the desktop program `aprint-studio`, with a folder on the computer. **Online** is the WebAssembly build on a page. GitHub Pages publishes that page at [https://barrelorgandiscovery.github.io/aprintproject-rust/studio/](https://barrelorgandiscovery.github.io/aprintproject-rust/studio/). A local copy of the same page is `./launch-web-studio.sh`.

The working address is the Pages URL above. GitHub lists the source files. That address exists after a push to `main` that rebuilds the site (`.github/workflows/docs.yml`).

The kernel, the book formats, and the hole edits are the same in both places. What changes is how files, sound devices, and desktop-only tools are reached.

## What a person can do online

The page starts the book window on a canvas. It then loads the instrument bundles shipped in `data/repository` (`repository/index.json` beside the page). The status line reports how many instruments arrived.

| Area | Online |
|---|---|
| Books | New book from a shipped instrument. Open a `.book` from the File menu, drop one on the page, or open one with `studio/?book=`. The value is an example file name, a URL relative to the player, or an absolute `http`/`https` URL. Save and save as 2010 download a file. Several books at once |
| Edit | Create, cut, select, copy, paste, delete, space, scale, undo, redo, merge overlaps, transpose. Octave up, octave down, pick notes, and ligature in the Edit menu |
| View | Pan, zoom, zoom to a rectangle, fit, time ruler, pipe-stop colors, pitch colors, playhead, staff score under the carton |
| Hearing | Play, stop, rewind, play at a time. The page audio context plays the rendered book. When the book names a shipped instrument, hearing uses that bundle’s samples |
| MIDI | Import a `.mid` or `.kar` file chosen in the browser |
| Checks | Short holes, short gaps, and overlaps on the open book |
| Instruments | The shipped bundles. New book lists them, with the picture when the bundle has one |
| Language and preferences | English, French, Dutch, German. With no saved language, the page follows the browser locale. A choice in the Language menu stays in `localStorage` |
| Desktop download | Under the menus, a line says the online version is limited. **Download the full version** opens the GitHub releases |

A first visit needs no install. The visitor opens the Pages URL, waits until the instruments are loaded, then opens or creates a book. The example pages link each public book to `studio/?book=` so the online studio fetches that carton from `exemples/books/`. `book=` also accepts a path relative to the player page, and an absolute `http` or `https` URL. A book on another site opens only when that site allows the studio page to read the file.

## What stays local

These commands need a folder, a native library, or a window the browser build does not open.

| Area | Local only |
|---|---|
| Instrument folder | **File → Open instrument folder…** and `--repository`. The online studio uses the shipped bundles. The File menu does not offer a folder |
| Instrument editor | Scale, picture, sounds, drums, and scripts stored in a bundle on disk. The online window has no Tools menu |
| Restore shipped scales | Writes `.gamme` files into the open folder |
| Scripts | Lua on the open book, and Lua canvas tools. `mlua` with vendored Lua 5.4 does not build for `wasm32-unknown-unknown` |
| Model editor | The graph of MIDI, scales, books, and scripts |
| Recognition | Tools → Recognition, and `aprint-recognize-gui` |
| Film capture | Tools → Book image. Native H.264 decode. WebCodecs is the browser decoder and is not linked yet |
| Exports | WAV, Ogg, movie, and PDF from the File menu |
| Command line | `aprint` check, play, and export |
| Agent | A local server another program can call |
| Machines | Punch, laser, G-code. Still ahead on the desktop as well |

Help, a defect report, and the label translator are ahead on both.

## Hosting

| Piece | Role |
|---|---|
| `crates/aprint-studio/src/web.rs` | Page entry: `WebHandle.start(canvas)` |
| `crates/aprint-studio/web/index.html` | Canvas, capability log, wasm load |
| `scripts/build-web-studio.sh` | Release wasm, `wasm-bindgen`, copy of `data/repository` |
| `.github/workflows/ci.yml` | `cargo check` of the studio for `wasm32-unknown-unknown` |
| `.github/workflows/docs.yml` | Builds the guide and `site/studio`, then deploys GitHub Pages |

The wasm studio links `aprint-app` without the `pipeline` feature, so Lua stays out of the browser binary. Firefox uses the wgpu WebGL2 backend: WebGPU there presents a black canvas.

GitHub Pages serves the files. A personal instrument folder, a MIDI port, and a local agent port stay on the desktop studio. Saving a book downloads a file. Preferences stay in that browser.

## Host a book for the online player

A site can keep its own `.book` files and send visitors to the player with `?book=`. The published player is `https://barrelorgandiscovery.github.io/aprintproject-rust/studio/`. A relative path is resolved from that player page, so a book on another site needs an absolute `http` or `https` URL. The other host must allow the studio origin to read the file. GitHub Pages does not send that CORS header. Hosting `site/studio` beside the books keeps player and file on one origin. The visitor page is [lecteur.html](../docs/pages/lecteur.html).

## Local page

```bash
./launch-web-studio.sh
```

The script builds the release wasm studio, copies the shipped bundles next to `index.html`, and serves `http://127.0.0.1:8080/`. That page is the same online studio, on this computer.
