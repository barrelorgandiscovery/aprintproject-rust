# Libraries

Versions are pinned in `Cargo.toml` when the crate is added, from the current crates.io release. This document names the crate and the job. The kernel crate depends on `thiserror` and nothing that opens a device, a window, or a socket.

## GUI — `eframe` and `egui`

The book window is a custom drawing: thousands of rectangles, a time ruler, a playhead, selection, zoom and pan. That is a painter with a few panels beside it (errors, hole inspector, transport). `egui`’s painter and immediate panels match that screen. One process, no web view, and the same binary on Linux, macOS, and Windows, which is the set the Java bundle already ships.

`iced` is the fallback if immediate mode gets in the way of a large editor. It has a canvas and a stricter message loop. Switch only the studio crate; the kernel does not mention either toolkit.

Set aside:

- **Slint** — strong for forms. The book view is the product, and Slint’s license is GPL or commercial.
- **GTK 4** — native on this Linux machine. The book painter and the macOS/Windows ship target are a worse fit.
- **Tauri** — the canvas would be a second rendering stack in a web view, beside a Rust kernel.

Dialogs that are ordinary forms (options, scale fields, file pickers) are egui windows. `rfd` is used when the platform file dialog is needed.

Paper: `aprint-print` writes the printed book with `printpdf` (default features off). Each page is one slice of the strip at 100%, on A4, A3, or Letter, so the sheet can be punched. A carton wider than the page is refused, with the taller pages that still fit. egui has no print dialog. The PDF is what the user opens and prints from the operating system, which covers the Java “print the book” action without a print API in the kernel.

## Sound and MIDI

| Crate | Job |
|---|---|
| `fluidsynth-rs` | SoundFont 2 synthesizer. Replaces Gervill. Pure Rust, fills an interleaved stereo `f32` buffer |
| `cpal` | Plays that buffer on the output device |
| `midly` | Reads and writes standard MIDI files, including KAR (a MIDI file with text events) |
| `midir` | Opens an external MIDI port when the user picks one in options |
| `hound` | Writes the WAV export |
| `vorbis-enc` | Ogg Vorbis of that same render. Pure Rust port of aoTuV, BSD-3-Clause |

Playback is a trait (`play`, `stop`, `seek`, `position`) implemented twice: SoundFont render, and MIDI port. The studio and the future MCP server call the trait.

WAV is the first export. Ogg Vorbis uses `vorbis-enc` (BSD-3-Clause). MP3 encode goes through LAME, which is LGPL, so it waits for an explicit license choice. WAV samples inside an instrument bundle are decoded with `symphonia` when the SoundFont is built.

The scrolling-book movie is written in `aprint-video`. A `.mov` is JPEG frames and 16-bit PCM. A `.mp4` is AV1 (`rav1e`) and Opus (`opus-pure`). Both encoders are pure Rust. The movie does not use ffmpeg.

## Files and errors

| Crate | Job |
|---|---|
| `quick-xml` | Book XML for the four namespaces in `aprint-core/specifications/` |
| (none) | `.gamme` is line-oriented `key=value` text, read with `BufRead` |
| `thiserror` | Error types in every library crate |
| `anyhow` | The binary only, where errors are shown to the user |
| `tracing` | Log. Replaces log4j 1.2 |

The `.gamme` writer emits UTF-8, `version=6`, and the same keys `ScaleIO.writeGamme` writes (`width`, `name`, `intertrack`, `firsttrackoffset`, `perforationwidth`, `speed`, `tracknumber`, pipe-stop groups, track lines). Newlines inside values stay escaped as `<EOL>`, because that is what the Java writer does and what old files contain.

Book XML is parsed by hand per namespace (`http://barrelorgandiscovery.org/virtualbook/2016` and the 2014, 2012, 2010 namespaces). XMLBeans is not ported. The reader detects the namespace and dispatches. It does not try 2016, catch, and fall through, which is what `VirtualBookXmlIO.read` does today.

## Studio services

| Crate | Job |
|---|---|
| `mlua` | Lua 5.4, vendored. Script boxes in the model editor, and the book console. Scripts call host functions; they do not touch widgets. See [Script engine](05-script-engine.md) and [Book scripts](07-book-scripts.md) |
| `tantivy` | Index of books in the work folder. Replaces Lucene |
| `serde` + `toml` | Preferences (language, MIDI port, last folder) |
| `directories` | Locates the personal folder under the platform config dir, overridable by the same kind of flag the Java app calls `mainfolder` |
| `rmcp` | MCP server. Official Rust SDK. Loopback Streamable HTTP on port 9090, and stdio |
| `tokio` | Runtime for the MCP crate and, later, the warehouse client. The kernel stays synchronous |

## Machines (punch crate)

| Crate | Job |
|---|---|
| `serialport` | GRBL and the laser controller, once file export is already tested |
| `quick-xml` | Punch-plan XML, namespace `http://barrelorgandiscovery.org/punch/2020` |

G-code and CAD export are text written by the punch crate. Mock machines from the Java module become tests that collect the command stream, which is what the existing GRBL and laser tests already check.

## Images (only when scan or recognition starts)

`image` for reading a folder of scans, for writing a merged strip, and for decoding one JPEG tile of a `.bookimage`. The studio already uses it for instrument pictures. `imageproc` for the geometry those features need.

Hole recognition does not link Fiji, ImageJ, or Weka. The bake-off and the runtime that replaces Trainable Weka Segmentation are in [Recognition](functionnalities/recognition.md): a balanced random forest, trained outside the studio with scikit-learn, shipped as ONNX through `ort` if it passes the gate. `smartcore` is the pure-Rust fallback. A U-Net is tried only when the forest loses that gate. OpenCV stays out unless a later measurement shows a filter `image` cannot do, and this file’s license line is updated first.

Video uses the same document. The container reader is the pure-Rust `mp4` crate, which builds for wasm. Pixel decode on the native studio is `openh264` (BSD), built from source so the build does not download Cisco’s binary, on H.264 samples only. The wasm crate parses the same container and does not decode. WebCodecs (`web-sys`) remains the browser decoder when a wasm window needs those pixels, and it is not linked in this cut. ffmpeg is not a dependency.

Camera capture is chosen when the scan crate is started (`nokhwa` or a V4L binding on Linux). It is not selected now.

## Extension loading

Rules are in [Rules](00-rules.md). Short form: Cargo features only, registered from `aprint-app` with `#[cfg(feature = "...")]`. Every feature that exists is in the default set. The first cut has the registry and no extension crate yet. A jar, `dlopen`, or Wasm loader is outside this conception.

## Score

The staff under the carton is painted in Rust on the existing egui and wgpu surface. GUIDOLib is not linked. Score symbols use the GUIDO `guido2.ttf` font, Mozilla Public License 2.0, shipped under `crates/aprint-studio/assets/score/`. The conversion and the click mapping are [Staff score](10-staff-score.md).

## License note

Prefer MIT or Apache-2.0 crates in the kernel and the studio. LGPL encoders (LAME) and GPL toolkits (Slint, and some native vision stacks) stay out until the phase that needs them and the license is accepted in this file. The GUIDO symbol font is MPL-2.0. Shipping that font with the GPL-3.0-or-later studio is accepted. The font file stays under MPL-2.0.
