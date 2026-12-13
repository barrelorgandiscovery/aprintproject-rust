//! Times the book-canvas work on one file. Not part of the studio.
//!
//! ```text
//! cargo run -p aprint-studio --example measure_paint -- /path/to/file.book
//! cargo run -p aprint-studio --release --example measure_paint -- /path/to/file.book
//! ```

use std::time::Instant;

use aprint_kernel::{Mm, TimeUs, TrackIndex};
use eframe::egui;

fn main() {
    let path = std::env::args().nth(1).expect("book path");
    let started = Instant::now();
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{path}: {err}"));
    let read_us = started.elapsed().as_micros();
    let started = Instant::now();
    let book = aprint_formats::read_book(&text).unwrap_or_else(|err| panic!("{err}"));
    let parse_us = started.elapsed().as_micros();

    let scale = book.scale();
    let holes = book.hole_count();
    let tracks = scale.tracks().len();
    let length_us = book.length_us();
    let length_mm = scale.time_to_mm(length_us).0.max(1.0);
    let width_mm = scale.width().0.max(1.0);
    let canvas_w = 960.0;
    let canvas_h = 640.0;
    let px = fit_px_per_mm(canvas_w, canvas_h, length_mm, width_mm);
    let mut under_1px = 0usize;
    let mut under_2px = 0usize;
    for (_id, hole) in book.holes() {
        let w_px = scale.time_to_mm(hole.length).0 * px;
        if w_px < 1.0 {
            under_1px += 1;
        }
        if w_px < 2.0 {
            under_2px += 1;
        }
    }

    println!("file {path}");
    println!("read {read_us} us  parse {parse_us} us");
    println!(
        "holes {holes}  tracks {tracks}  length {length_mm:.1} mm  paper {width_mm:.1} mm  fit {px:.4} px/mm"
    );
    println!(
        "hole width at fit: {under_1px} under 1 px ({:.0}%), {under_2px} under 2 px ({:.0}%)",
        100.0 * under_1px as f64 / holes.max(1) as f64,
        100.0 * under_2px as f64 / holes.max(1) as f64
    );

    let x0 = -16.0 / px;
    let x1 = x0 + canvas_w / px;
    let y0 = -16.0 / px;
    let t0 = scale.mm_to_time(Mm(x0.min(x1)));
    let t1 = scale.mm_to_time(Mm(x0.max(x1)));
    let span = TimeUs(t1.0.saturating_sub(t0.0).max(0));

    let query_us = time_us(8, || {
        let mut n = 0usize;
        for index in 0..tracks {
            let Ok(index) = u16::try_from(index) else {
                continue;
            };
            n += book.holes_intersecting(TrackIndex(index), t0, span).len();
        }
        std::hint::black_box(n);
    });
    println!("visible query (all tracks, fit view): {query_us} us/frame");

    let ctx = egui::Context::default();
    let pixels_per_point = 1.0;
    let mut paint_us = 0u128;
    let mut tess_us = 0u128;
    let mut shapes = 0usize;
    let mut vertices = 0usize;
    let rounds = 5;
    for _ in 0..rounds {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(canvas_w as f32, canvas_h as f32),
            )),
            ..Default::default()
        };
        let started = Instant::now();
        let full = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let (_response, painter) =
                    ui.allocate_painter(ui.available_size(), egui::Sense::hover());
                paint_like_studio(&painter, &book, px, x0, y0);
            });
        });
        paint_us += started.elapsed().as_micros();
        shapes = full.shapes.len();
        let started = Instant::now();
        let prims = ctx.tessellate(full.shapes, pixels_per_point);
        tess_us += started.elapsed().as_micros();
        vertices = vertex_count(&prims);
    }
    println!(
        "egui paint (stroke each hole): {} us/frame  shapes {shapes}",
        paint_us / rounds as u128
    );
    println!(
        "tessellate: {} us/frame  vertices {vertices}",
        tess_us / rounds as u128
    );

    let mut mesh_paint_us = 0u128;
    let mut mesh_tess_us = 0u128;
    let mut mesh_shapes = 0usize;
    let mut mesh_vertices = 0usize;
    for _ in 0..rounds {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(canvas_w as f32, canvas_h as f32),
            )),
            ..Default::default()
        };
        let started = Instant::now();
        let full = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let (_response, painter) =
                    ui.allocate_painter(ui.available_size(), egui::Sense::hover());
                paint_one_mesh(&painter, &book, px, x0, y0);
            });
        });
        mesh_paint_us += started.elapsed().as_micros();
        mesh_shapes = full.shapes.len();
        let started = Instant::now();
        let prims = ctx.tessellate(full.shapes, pixels_per_point);
        mesh_tess_us += started.elapsed().as_micros();
        mesh_vertices = vertex_count(&prims);
    }
    println!(
        "egui paint (one fill mesh, no stroke): {} us/frame  shapes {mesh_shapes}",
        mesh_paint_us / rounds as u128
    );
    println!(
        "tessellate mesh: {} us/frame  vertices {mesh_vertices}",
        mesh_tess_us / rounds as u128
    );
}

fn vertex_count(prims: &[egui::ClippedPrimitive]) -> usize {
    prims
        .iter()
        .map(|prim| match &prim.primitive {
            egui::epaint::Primitive::Mesh(mesh) => mesh.vertices.len(),
            egui::epaint::Primitive::Callback(_) => 0,
        })
        .sum()
}

fn time_us(rounds: u32, mut body: impl FnMut()) -> u128 {
    let started = Instant::now();
    for _ in 0..rounds {
        body();
    }
    started.elapsed().as_micros() / u128::from(rounds)
}

fn fit_px_per_mm(canvas_w: f64, canvas_h: f64, length_mm: f64, width_mm: f64) -> f64 {
    let avail_w = (canvas_w - 32.0).max(1.0);
    let avail_h = (canvas_h - 32.0).max(1.0);
    (avail_w / length_mm)
        .min(avail_h / width_mm)
        .clamp(0.05, 500.0)
}

fn paint_like_studio(
    painter: &egui::Painter,
    book: &aprint_kernel::Book,
    px: f64,
    x0: f64,
    y0: f64,
) {
    let scale = book.scale();
    let origin = egui::Pos2::ZERO;
    for index in 0..scale.tracks().len() {
        let Ok(index) = u16::try_from(index) else {
            continue;
        };
        let track = TrackIndex(index);
        for id in book.holes_intersecting(track, TimeUs(0), book.length_us()) {
            let Some(hole) = book.hole(id) else {
                continue;
            };
            let x = (scale.time_to_mm(hole.start).0 - x0) * px;
            let w = scale.time_to_mm(hole.length).0 * px;
            let axis = scale.track_axis(hole.track).0;
            let h = scale.track_width().0 * px;
            let y = (axis - scale.track_width().0 / 2.0 - y0) * px;
            let rect = egui::Rect::from_min_size(
                origin + egui::vec2(x as f32, y as f32),
                egui::vec2(w as f32, h as f32),
            );
            painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(28, 28, 28));
            painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(40, 40, 40)),
                egui::StrokeKind::Inside,
            );
        }
    }
}

fn paint_one_mesh(painter: &egui::Painter, book: &aprint_kernel::Book, px: f64, x0: f64, y0: f64) {
    let scale = book.scale();
    let mut mesh = egui::Mesh::default();
    let color = egui::Color32::from_rgb(28, 28, 28);
    for (_id, hole) in book.holes() {
        let x = (scale.time_to_mm(hole.start).0 - x0) * px;
        let w = scale.time_to_mm(hole.length).0 * px;
        let axis = scale.track_axis(hole.track).0;
        let h = scale.track_width().0 * px;
        let y = (axis - scale.track_width().0 / 2.0 - y0) * px;
        let rect = egui::Rect::from_min_size(
            egui::pos2(x as f32, y as f32),
            egui::vec2(w.max(1.0) as f32, h.max(1.0) as f32),
        );
        mesh.add_colored_rect(rect, color);
    }
    painter.add(egui::Shape::mesh(mesh));
}
