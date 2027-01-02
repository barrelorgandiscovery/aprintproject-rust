# APrint Studio NG, dry Rust reimplementation

Source reviewed: `/home/use/aprintproject`, version **2022.12.1384** (version file dated 2 May 2026). Behavior is taken from `spec/description-fonctionnelle.md` and from the modules in `settings.gradle`. The application was not started for this review.

This folder is the plan for a dry reimplementation in this repository. Dry means the product behavior a user needs to open, edit, hear, check, save, and later punch a book, with a kernel that has no widgets, no audio device, and no serial port. Existing `.gamme` files and virtual-book XML still open. Swing, Abeille forms, in-process Groovy, jar class loaders, Gervill, ImageJ/Fiji, Lucene, and XMLBeans stay in the Java application.

## Decision

| Topic | Choice |
|---|---|
| Kernel | Pure domain: scale, book, holes, events, checkers, instrument description |
| GUI | `eframe` + `egui`, because the hard screen is a custom 2D book |
| Sound | `fluidsynth-rs` (SoundFont 2) played through `cpal`; external MIDI through `midir` |
| Files | Hand-written readers: `.gamme` versions 0–6, book XML 2010 / 2012 / 2014 / 2016 |
| Extensions | Compile-time Cargo features. Registry in the host. A crate appears when that extension is implemented, and it is on by default. See [Rules](00-rules.md) |
| Scripts | Lua (`mlua`) over the same book commands the menus call. The model editor already uses that engine. Book-view scripts live in the instrument repository. Canvas tools written in Lua live beside them. See [Script engine](05-script-engine.md), [Book scripts](07-book-scripts.md), [Lua tools](11-lua-tools.md), and the guide in `docs/scripting` |
| Agent access | `rmcp`, linked with the other extensions once that crate exists. The listener starts only when asked. Three tools over the session and the desk. See [Agent access](09-agent-access.md) |
| First cut | Through the studio (play, canvas, edit, instruments), then stop at the feature hook |

## Documents

0. [Rules](00-rules.md) — binding conception: first cut, extension features, checkers, file offsets.
1. [Functional specification](functionnalities/README.md) — what the original studio does, split by area, identifier by identifier.
2. [Functional review](01-functional-review.md) — how that behavior sits in the Java modules.
3. [Libraries](02-libraries.md) — crates, why each one, and the alternatives that were set aside.
4. [Crates](03-crates.md) — workspace layout, dependency direction, and the extension trait.
5. [Implementation steps](04-implementation-steps.md) — phases, each one leaving something that runs.
6. [Script engine](05-script-engine.md) — Lua in the pipeline, and how the application maps it.
7. [Graph blocks](06-graph-blocks.md) — what a box stores, and what appears only while it runs.
8. [Book scripts](07-book-scripts.md) — Lua on the open book, stored in the instrument repository.
9. [Construction de l'interface](ux-construction.md) — composants communs, règles d'interface, et accompagnement, tels qu'ils existent.
10. [Instruments et gammes](functionnalities/instruments.md) — le format et les capacités lus sur une gamme, et les écrans qui s'y réfèrent.
11. [Online and local studio](online.md) — what the browser page can do, and what stays on the desktop.
12. [Repository catalog](08-repository-catalog.md) — in-memory names and scales, and when a full bundle is loaded.
13. [Agent access](09-agent-access.md) — MCP tools, the studio desk, and the command catalog.
14. [Staff score](10-staff-score.md) — staff reading of the book, Rust layout, and click mapping. GUIDOLib is not linked.
15. [Lua tools](11-lua-tools.md) — canvas tools written in Lua, stored in the instrument repository.

## What “done” means for the first studio

A person can point the program at an existing personal folder of scales and instruments, open a 2016 book (and a 2010 book), see the holes, edit them with undo, hear the book through the instrument’s SoundFont, see constraint errors, and save a 2016 file the Java studio can read back.

That studio is the end of the first cut, together with the extension registry. Punch, search, scripts, and the MCP server are crates added afterwards, each as a default Cargo feature. Scan, recognition, the model editor, video, and the online instrument warehouse come after those.
