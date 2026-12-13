---
name: display-performance
description: >-
  Keeps APrint Studio on the wgpu backend and records continuous canvas
  metrics (frame time, paint time, holes drawn, shapes). Use when changing
  the book canvas, egui paint path, eframe renderer, viewport, zoom, pan,
  or display performance in aprint-studio.
---

# Display performance

display efficiency is very important.

The book window is a wgpu surface. Every implementation change that touches what the window paints must keep the metrics below honest, and must leave the HUD on screen.

## Backend

- Native dependencies in `crates/aprint-studio/Cargo.toml` enable eframe `wgpu` and `x11`. The wasm target enables `wgpu` without `x11`, which is the native window backend. Do not switch either target back to `glow`.
- `studio::run` sets `eframe::Renderer::Wgpu` and `SurfaceConfig::LOW_LATENCY` (one frame queued). The web entry passes the same wgpu options to `WebOptions`.
- Firefox exposes a WebGPU adapter and then presents a black canvas. The web entry asks wgpu for its WebGL2 backend on Firefox only. Other browsers stay on WebGPU. This is still the wgpu renderer.
- Do not add a second renderer. One backend, wgpu.

## What a frame is allowed to do

The paint path is `StudioApp::canvas` → `paint_book`, `draw_ruler`, `draw_playhead`.

- Borrow the open book. Do not clone `Scale` or call `Book::holes` (that copies every hole) to draw.
- Hole count for the HUD is `Book::hole_count`.
- Submit holes only from `visible_ids`: time range of the view, widened by the horizontal drag, and tracks from `track_overlaps_view`.
- A new rectangle, stroke, line, or text glyph on that path increments the `shapes` count returned to `finish_display`. The HUD itself is not part of that count.
- The sample ring in `display_metrics` stays a fixed array. Do not allocate a `Vec` for history.

## Metrics

Record every canvas pass through `DisplayMetrics::record`.

| Field | Meaning |
|---|---|
| `paint_us` | This frame, CPU time building book shapes |
| `frame_us` | Previous frame CPU from eframe, including GPU submit, excluding vsync wait |
| `holes_drawn` / `holes_in_book` | Submitted holes over the book |
| `shapes` | Shapes submitted for the book, ruler, and playhead |
| p50 / p95 | Nearest-rank over the last `SAMPLE_CAP` paints (120) |
| `PAINT` | Paint p95 above `PAINT_BUDGET_US` (4 ms) after `BUDGET_MIN_SAMPLES` |
| `FRAME` | Frame p95 above `FRAME_BUDGET_US` (16.667 ms) after the same warmup |

The HUD line is the monitoring surface. Leave it visible on the canvas. Amber text means `PAINT` or `FRAME` is set. Do not hide it behind a debug flag.

While the window is idle it does not repaint. To fill the ring, play the book or move the view.

Field names, the line format, and the files live in [reference.md](reference.md).

## While implementing

1. Read `display_metrics.rs` and the paint functions before editing them.
2. Keep a display change inside the rules above. If a new shape is required, count it.
3. Add or extend a unit test when the metric math, the budget, or track culling changes. Tests run without a window.
4. Run:

```bash
cargo fmt -p aprint-studio -p aprint-kernel
cargo test -p aprint-studio -p aprint-kernel
```

5. If the paint or frame p95 would cross its budget, stop and make the paint path cheaper before adding more per-hole work. State the HUD numbers when a window was actually run. If no display was available, say so and rely on the unit tests.
6. Do not claim a faster canvas without those numbers or a test that locks the cheaper path (fewer holes submitted for the same view, no clone on the paint path, wgpu still selected).

## Budgets

`PAINT_BUDGET_US`, `FRAME_BUDGET_US`, and `BUDGET_MIN_SAMPLES` in `display_metrics.rs` are the source of truth. Change a budget only when the product target changes, in the same edit as the constant, with a test and a sentence that says why.
