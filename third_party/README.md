# Vendored egui crates

`egui-snarl` 0.13.0 and `egui-scale` 0.7.0, from crates.io, with the `egui` dependency set to 0.38 so they share the studio's egui. Upstream still declares egui 0.37. Drop these copies when a release depends on egui 0.38.

`egui-snarl` also keeps the graph glued to its widget: when the window moves, the viewport translation moves by the same amount. That is the fix from upstream commit `0c05e8b` (issue 76), applied here because 0.13.0 does not contain it.

Both crates are MIT OR Apache-2.0. `egui-snarl` includes its license files. `egui-scale` publishes the same license in its crate metadata.
