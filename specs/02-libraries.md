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

Paper: the canvas is the preview. A later step writes SVG from the same geometry the canvas uses, then PDF with `printpdf` if a printable file is required. egui has no print dialog, and a PDF the user prints from the OS covers the Java “print the book” action without binding a print API into the kernel.

## Sound and MIDI

| Crate | Job |
|---|---|
| `fluidsynth-rs` | SoundFont 2 synthesizer. Replaces Gervill. Pure Rust, fills an interleaved stereo `f32` buffer |
| `cpal` | Plays that buffer on the output device |
| `midly` | Reads and writes standard MIDI files, including KAR (a MIDI file with text events) |
| `midir` | Opens an external MIDI port when the user picks one in options |
| `hound` | Writes the WAV export |

Playback is a trait (`play`, `stop`, `seek`, `position`) implemented twice: SoundFont render, and MIDI port. The studio and the future MCP server call the trait.

WAV is the first export. MP3 encode goes through LAME, which is LGPL, so it waits for an explicit license choice. Ogg Vorbis encode waits with it. WAV samples inside an instrument bundle are decoded with `symphonia` when the SoundFont is built.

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
| `rhai` | Script console. Scripts call book commands; they do not touch widgets |
| `tantivy` | Index of books in the work folder. Replaces Lucene |
| `serde` + `toml` | Preferences (language, MIDI port, last folder) |
| `directories` | Locates the personal folder under the platform config dir, overridable by the same kind of flag the Java app calls `mainfolder` |
| `rmcp` | MCP server. Official Rust SDK. Loopback HTTP and stdio |
| `tokio` | Runtime for the MCP crate and, later, the warehouse client. The kernel stays synchronous |

## Machines (punch crate)

| Crate | Job |
|---|---|
| `serialport` | GRBL and the laser controller, once file export is already tested |
| `quick-xml` | Punch-plan XML, namespace `http://barrelorgandiscovery.org/punch/2020` |

G-code and CAD export are text written by the punch crate. Mock machines from the Java module become tests that collect the command stream, which is what the existing GRBL and laser tests already check.

## Images (only when scan or recognition starts)

`image` for reading a folder of scans and for writing a merged strip. `imageproc` for the geometry those features need. OpenCV is added only when an algorithm in the recognition crate actually needs it. Fiji / ImageJ is the bulk of `aprint-book-scanner-all.extensionlazy` (~888 MB) and is not a dependency of this repository.

Camera capture is chosen when the scan crate is started (`nokhwa` or a V4L binding on Linux). It is not selected now.

## Extension loading

Rules are in [Rules](00-rules.md). Short form: Cargo features only, registered from `aprint-app` with `#[cfg(feature = "...")]`. Every feature that exists is in the default set. The first cut has the registry and no extension crate yet. A jar, `dlopen`, or Wasm loader is outside this conception.

## License note

Prefer MIT or Apache-2.0 crates in the kernel and the studio. LGPL encoders (LAME) and GPL toolkits (Slint, and some native vision stacks) stay out until the phase that needs them and the license is accepted in this file.
