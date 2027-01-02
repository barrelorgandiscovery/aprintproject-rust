# Display metrics reference

## Files

| File | Role |
|---|---|
| `crates/aprint-studio/Cargo.toml` | native eframe features: `default_fonts`, `wgpu`, `x11`; wasm: `default_fonts`, `wgpu` |
| `crates/aprint-studio/src/studio.rs` | `Renderer::Wgpu`, canvas timing, HUD, `visible_ids` |
| `crates/aprint-studio/src/display_metrics.rs` | Ring, percentiles, budgets, HUD line |
| `crates/aprint-studio/src/view.rs` | `track_overlaps_view`, `spans_overlap` |
| `crates/aprint-kernel/src/book.rs` | `Book::hole_count` |

## HUD line

```
wgpu  60 fps  paint 0.80 ms (p50 0.70 p95 1.10)  frame p95 8.40 ms  holes 840/12040  shapes 1704
```

Suffixes, only after 20 samples in the window:

- `PAINT` — paint p95 > 4 ms
- `FRAME` — frame p95 > 16.667 ms

`fps —` and `frame p95 —` mean the integration has not reported a positive CPU time yet (the first frame, or a dropped sample).

`holes` is drawn/total for the latest frame, not an average. Percentiles are over the ring only.

## Shape count

Counted: paper fill and stroke, each visible track lane, the axis rule on a lane tall enough to hold one, a section rule where the pipe stop changes, one mesh for the hole fills (a selected hole's rim is another rect in that mesh), a stroke for each unselected hole large enough to show one, the reference edge at the start of the strip when that preference is on and the start is in view (edge, shaft, two sides of the head, and the word: five shapes), the rubber-band stroke, the create preview fill and its label, the punch ghost stroke, each Lua tool overlay (hole contour and its label, text, line, rectangle, or circle), the ruler fill and its baseline, each visible ruler tick (line and label), the playhead. When the score is shown, also the score paper, each score lane fill, label, and rule, each visible score bar, and the score playhead.

Not counted: the desk background behind the book, the HUD plate and its text, menus, side panel.

## Culling

`visible_ids` queries `Book::holes_intersecting` per track that overlaps the view in millimetres. The time window is the visible x span, expanded by the absolute horizontal drag so a hole sliding into view is submitted. Tracks outside `track_overlaps_view` are not queried and their bands are not filled.

## Tests without a window

```bash
cargo test -p aprint-studio display_metrics
cargo test -p aprint-studio offscreen_tracks
cargo test -p aprint-kernel hole_count
```
