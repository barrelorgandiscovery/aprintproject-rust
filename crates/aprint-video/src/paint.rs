//! Raster of one movie frame. The playhead stays in view the way playback does:
//! centered once the book has passed the first half of the picture, then held
//! while the last three seconds run past the end of the carton.

use std::collections::HashSet;

use aprint_kernel::{Book, Event, Hole, HoleId, Mm, Scale, TimeUs, TrackDef};

use crate::{MovieLayers, MovieOptions, VideoError, TAIL_US};

const DESK: [u8; 3] = [214, 210, 202];
const PAPER: [u8; 3] = [250, 244, 230];
const PAPER_EDGE: [u8; 3] = [120, 110, 90];
const HOLE: [u8; 3] = [28, 28, 28];
const LANE: [u8; 3] = [240, 234, 220];
const RULE: [u8; 3] = [180, 170, 155];
const PLAYHEAD: [u8; 3] = [190, 40, 40];
const RULER_FILL: [u8; 3] = [245, 243, 238];
const RULER_INK: [u8; 3] = [40, 40, 40];
const RULER_EDGE: [u8; 3] = [180, 172, 158];
const ERROR_INK: [u8; 3] = [180, 30, 30];
const MARKER: [u8; 3] = [20, 70, 150];
const BARLINE: [u8; 3] = [40, 70, 140];
const ORANGE: [u8; 3] = [210, 120, 30];
const PINK: [u8; 3] = [200, 70, 130];
const MARGIN_MM: f64 = 2.0;
const RULER_PX: u32 = 24;

pub(crate) struct Rgb {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

pub(crate) fn render_frame(
    book: &Book,
    time_us: i64,
    options: &MovieOptions,
    errors: &HashSet<HoleId>,
) -> Result<Rgb, VideoError> {
    let width = options.width;
    let height = options.height;
    let pixels = usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
        .and_then(|count| count.checked_mul(3))
        .ok_or_else(|| VideoError::Message("the picture is too large".into()))?;
    let mut rgb = vec![0u8; pixels];
    for pixel in rgb.as_chunks_mut::<3>().0 {
        pixel.copy_from_slice(&DESK);
    }
    {
        let mut surface = Surface {
            rgb: &mut rgb,
            width,
            height,
        };
        paint_surface(book, time_us, options, errors, &mut surface);
    }
    Ok(Rgb { width, height, rgb })
}

fn paint_surface(
    book: &Book,
    time_us: i64,
    options: &MovieOptions,
    errors: &HashSet<HoleId>,
    surface: &mut Surface<'_>,
) {
    let width = surface.width;
    let height = surface.height;
    let scale = book.scale();
    let paper_mm = paper_length_mm(scale, book.length_us().0);
    let scroll_mm = paper_mm + scale.time_to_mm(TimeUs(TAIL_US)).0;
    let camera = Camera::new(
        scale,
        time_us,
        scroll_mm,
        width,
        height,
        options.layers.ruler,
    );
    let full = (0, 0, width as i32, height as i32);
    let book_clip = (0, camera.top, width as i32, camera.top + camera.book_h);
    let (paper_x0, paper_y0) = (camera.x_of(0.0), camera.y_of(0.0));
    let (paper_x1, paper_y1) = (camera.x_of(paper_mm), camera.y_of(scale.width().0));
    fill_rect(
        surface, paper_x0, paper_y0, paper_x1, paper_y1, PAPER, book_clip,
    );
    stroke_rect(
        surface, paper_x0, paper_y0, paper_x1, paper_y1, PAPER_EDGE, book_clip,
    );
    draw_lanes(
        surface,
        scale,
        &camera,
        paper_x0,
        paper_x1,
        book_clip,
        options.layers,
    );
    for (id, hole) in book.holes() {
        if hole.length.0 <= 0 {
            continue;
        }
        draw_hole(
            surface,
            scale,
            &camera,
            &hole,
            errors.contains(&id),
            book_clip,
            options.layers,
        );
    }
    draw_events(surface, scale, &camera, book, book_clip, options.layers);
    let play_x = camera
        .x_of(scale.time_to_mm(TimeUs(time_us.max(0))).0)
        .clamp(0, (width as i32 - 2).max(0));
    fill_rect(
        surface,
        play_x,
        camera.top,
        play_x + 2,
        camera.top + camera.book_h,
        PLAYHEAD,
        book_clip,
    );
    if options.layers.ruler {
        draw_ruler(surface, scale, &camera, full);
    }
}

pub(crate) fn encode_jpeg(frame: &Rgb) -> Result<Vec<u8>, VideoError> {
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 85);
    encoder.encode(
        &frame.rgb,
        frame.width,
        frame.height,
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(bytes)
}

struct Surface<'a> {
    rgb: &'a mut [u8],
    width: u32,
    height: u32,
}

struct Camera {
    origin_x: f64,
    origin_y: f64,
    px: f64,
    top: i32,
    book_h: i32,
}

impl Camera {
    fn new(
        scale: &Scale,
        time_us: i64,
        scroll_mm: f64,
        width: u32,
        height: u32,
        ruler: bool,
    ) -> Self {
        let ruler_px = if ruler { RULER_PX } else { 0 };
        let book_h = i32::try_from(height.saturating_sub(ruler_px).max(1)).unwrap_or(1);
        let book_w = f64::from(width.max(1));
        let width_mm = scale.width().0.max(1.0);
        let px = (f64::from(book_h) / (width_mm + 2.0 * MARGIN_MM)).clamp(0.05, 500.0);
        let x_mm = scale.time_to_mm(TimeUs(time_us.max(0))).0;
        Self {
            origin_x: follow_origin(x_mm, scroll_mm, book_w, px),
            origin_y: -MARGIN_MM,
            px,
            top: i32::try_from(ruler_px).unwrap_or(0),
            book_h,
        }
    }

    fn x_of(&self, mm: f64) -> i32 {
        ((mm - self.origin_x) * self.px).round() as i32
    }

    fn y_of(&self, mm: f64) -> i32 {
        self.top + ((mm - self.origin_y) * self.px).round() as i32
    }
}

fn paper_length_mm(scale: &Scale, length_us: i64) -> f64 {
    let mm = scale.time_to_mm(TimeUs(length_us.max(0))).0;
    if mm < 1.0 {
        100.0
    } else {
        mm
    }
}

/// Same horizontal rule as the book window: the playing millimetre sits in the
/// center after the opening, and the view stops at the start and at the end.
fn follow_origin(x_mm: f64, length_mm: f64, book_w_px: f64, px: f64) -> f64 {
    let px = if px.is_finite() && px > 1e-6 { px } else { 1.0 };
    let view_mm = (book_w_px.max(0.0) / px).max(0.0);
    let length_mm = if length_mm.is_finite() && length_mm > 0.0 {
        length_mm
    } else {
        0.0
    };
    let x_mm = if x_mm.is_finite() { x_mm } else { 0.0 };
    if length_mm + MARGIN_MM <= view_mm {
        return -MARGIN_MM;
    }
    let origin = x_mm - view_mm * 0.5;
    let max_origin = (length_mm - view_mm).max(-MARGIN_MM);
    origin.clamp(-MARGIN_MM, max_origin)
}

fn draw_lanes(
    surface: &mut Surface<'_>,
    scale: &Scale,
    camera: &Camera,
    paper_x0: i32,
    paper_x1: i32,
    clip: (i32, i32, i32, i32),
    layers: MovieLayers,
) {
    let tracks = scale.tracks();
    for (index, track) in tracks.iter().enumerate() {
        let Ok(index_u16) = u16::try_from(index) else {
            continue;
        };
        let axis = scale.track_axis(aprint_kernel::TrackIndex(index_u16)).0;
        let half = scale.track_width().0 / 2.0;
        let y0 = camera.y_of(axis - half);
        let y1 = camera.y_of(axis + half).max(y0 + 1);
        fill_rect(
            surface,
            paper_x0,
            y0,
            paper_x1,
            y1,
            lane_color(track, layers),
            clip,
        );
        if layers.track_lines {
            let y = camera.y_of(axis);
            fill_rect(surface, paper_x0, y, paper_x1, y + 1, RULE, clip);
            if index > 0 && pipe_stop(track) != pipe_stop(&tracks[index - 1]) {
                let previous = scale.track_axis(aprint_kernel::TrackIndex(index_u16 - 1)).0;
                let mid = camera.y_of((previous + axis) * 0.5);
                fill_rect(surface, paper_x0, mid, paper_x1, mid + 1, RULE, clip);
            }
        }
    }
}

fn draw_hole(
    surface: &mut Surface<'_>,
    scale: &Scale,
    camera: &Camera,
    hole: &Hole,
    error: bool,
    clip: (i32, i32, i32, i32),
    layers: MovieLayers,
) {
    let x_mm = scale.time_to_mm(hole.start).0;
    let w_mm = scale.time_to_mm(hole.length).0.max(0.0);
    let axis = scale.track_axis(hole.track).0;
    let half = scale.track_width().0 / 2.0;
    let x0 = camera.x_of(x_mm);
    let x1 = camera.x_of(x_mm + w_mm).max(x0 + 1);
    let y0 = camera.y_of(axis - half);
    let y1 = camera.y_of(axis + half).max(y0 + 1);
    let color = hole_color(scale, hole, layers);
    fill_rect(surface, x0, y0, x1, y1, color, clip);
    if error {
        stroke_rect(surface, x0, y0, x1, y1, ERROR_INK, clip);
    }
}

fn draw_events(
    surface: &mut Surface<'_>,
    scale: &Scale,
    camera: &Camera,
    book: &Book,
    clip: (i32, i32, i32, i32),
    layers: MovieLayers,
) {
    if !layers.markers && !layers.barlines && !layers.tempo {
        return;
    }
    for (_id, time, event) in book.events() {
        let x = camera.x_of(scale.time_to_mm(time).0);
        match event {
            Event::Marker { name } if layers.markers => {
                fill_rect(surface, x, camera.top, x + 1, camera.top + 8, MARKER, clip);
                blit(surface, x + 3, camera.top + 1, &name, MARKER, clip);
            }
            Event::Signature { .. } if layers.barlines => {
                fill_rect(
                    surface,
                    x,
                    camera.top,
                    x + 1,
                    camera.top + camera.book_h,
                    BARLINE,
                    clip,
                );
            }
            Event::Tempo { crotchet } if layers.tempo && crotchet.0 > 0 => {
                let bpm = 60_000_000 / crotchet.0;
                blit(
                    surface,
                    x + 2,
                    camera.top + 2,
                    &bpm.to_string(),
                    RULER_INK,
                    clip,
                );
            }
            _ => {}
        }
    }
}

fn draw_ruler(
    surface: &mut Surface<'_>,
    scale: &Scale,
    camera: &Camera,
    clip: (i32, i32, i32, i32),
) {
    let ruler_h = camera.top.max(1);
    fill_rect(
        surface,
        0,
        0,
        surface.width as i32,
        ruler_h,
        RULER_FILL,
        clip,
    );
    fill_rect(
        surface,
        0,
        ruler_h - 1,
        surface.width as i32,
        ruler_h,
        RULER_EDGE,
        clip,
    );
    let step = ruler_step_us(camera.px, scale.speed_mm_s());
    let mut time = 0i64;
    let limit = scale
        .mm_to_time(Mm(camera.origin_x + f64::from(surface.width) / camera.px))
        .0
        + step;
    while time <= limit {
        let x = camera.x_of(scale.time_to_mm(TimeUs(time)).0);
        if x >= -40 && x < surface.width as i32 {
            fill_rect(surface, x, ruler_h - 8, x + 1, ruler_h, RULER_INK, clip);
            blit(surface, x + 2, 3, &clock(time), RULER_INK, clip);
        }
        let next = time.saturating_add(step);
        if next <= time {
            break;
        }
        time = next;
    }
}

fn ruler_step_us(px: f64, speed_mm_s: f64) -> i64 {
    let px_per_s = (speed_mm_s.abs() * px).max(1e-6);
    const STEPS: [i64; 9] = [1, 2, 5, 10, 15, 30, 60, 120, 300];
    let step = STEPS
        .into_iter()
        .find(|seconds| *seconds as f64 * px_per_s >= 48.0)
        .unwrap_or(300);
    step.saturating_mul(1_000_000)
}

fn clock(us: i64) -> String {
    let total = u64::try_from(us.max(0)).unwrap_or(0) / 1_000_000;
    format!("{}:{:02}", total / 60, total % 60)
}

fn hole_color(scale: &Scale, hole: &Hole, layers: MovieLayers) -> [u8; 3] {
    let Some(track) = scale.tracks().get(hole.track.0 as usize) else {
        return HOLE;
    };
    match track {
        TrackDef::RegisterStart { .. } if layers.registration || layers.pipe_stops => ORANGE,
        TrackDef::RegisterReset { .. } if layers.registration || layers.pipe_stops => PINK,
        TrackDef::Note {
            pipe_stop_group: Some(name),
            ..
        } if layers.pipe_stops && !name.is_empty() => group_ink(name),
        _ => HOLE,
    }
}

fn lane_color(track: &TrackDef, layers: MovieLayers) -> [u8; 3] {
    if !layers.pipe_stops {
        return LANE;
    }
    match track {
        TrackDef::Note {
            pipe_stop_group: Some(name),
            ..
        } if !name.is_empty() => tint(group_ink(name)),
        TrackDef::RegisterStart { .. } => tint(ORANGE),
        TrackDef::RegisterReset { .. } => tint(PINK),
        _ => LANE,
    }
}

fn pipe_stop(track: &TrackDef) -> Option<&str> {
    match track {
        TrackDef::Note {
            pipe_stop_group: Some(name),
            ..
        } if !name.is_empty() => Some(name.as_str()),
        _ => None,
    }
}

fn group_ink(name: &str) -> [u8; 3] {
    if name.eq_ignore_ascii_case("ACCOMPAGNEMENT") {
        [40, 140, 60]
    } else if name.eq_ignore_ascii_case("CHANT") {
        [180, 40, 40]
    } else if name.eq_ignore_ascii_case("CHANT3") {
        [40, 160, 170]
    } else if name.eq_ignore_ascii_case("CONTRECHAMP") {
        [40, 80, 180]
    } else if name.eq_ignore_ascii_case("BASSE") {
        [70, 70, 70]
    } else {
        [150, 150, 150]
    }
}

fn tint(ink: [u8; 3]) -> [u8; 3] {
    let mut out = [0; 3];
    for channel in 0..3 {
        let paper = u32::from(PAPER[channel]);
        let color = u32::from(ink[channel]);
        out[channel] = ((paper * 7 + color * 3) / 10) as u8;
    }
    out
}

fn fill_rect(
    surface: &mut Surface<'_>,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 3],
    clip: (i32, i32, i32, i32),
) {
    let (cx0, cy0, cx1, cy1) = clip;
    let x0 = x0.max(cx0).max(0);
    let y0 = y0.max(cy0).max(0);
    let limit_x = i32::try_from(surface.width).unwrap_or(i32::MAX);
    let limit_y = i32::try_from(surface.height).unwrap_or(i32::MAX);
    let x1 = x1.min(cx1).min(limit_x);
    let y1 = y1.min(cy1).min(limit_y);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    for y in y0..y1 {
        let row = y as usize * surface.width as usize;
        for x in x0..x1 {
            let index = (row + x as usize) * 3;
            surface.rgb[index..index + 3].copy_from_slice(&color);
        }
    }
}

fn stroke_rect(
    surface: &mut Surface<'_>,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 3],
    clip: (i32, i32, i32, i32),
) {
    fill_rect(surface, x0, y0, x1, y0 + 1, color, clip);
    fill_rect(surface, x0, y1 - 1, x1, y1, color, clip);
    fill_rect(surface, x0, y0, x0 + 1, y1, color, clip);
    fill_rect(surface, x1 - 1, y0, x1, y1, color, clip);
}

fn blit(
    surface: &mut Surface<'_>,
    mut x: i32,
    y: i32,
    text: &str,
    color: [u8; 3],
    clip: (i32, i32, i32, i32),
) {
    for ch in text.chars().take(24) {
        if let Some(columns) = glyph(ch) {
            for (col, bits) in columns.iter().enumerate() {
                for row in 0..7 {
                    if bits & (1 << row) != 0 {
                        let px = x + i32::try_from(col).unwrap_or(0);
                        fill_rect(surface, px, y + row, px + 1, y + row + 1, color, clip);
                    }
                }
            }
        }
        x += 6;
    }
}

fn glyph(ch: char) -> Option<[u8; 5]> {
    if ch == ' ' {
        return Some([0; 5]);
    }
    let pattern: [&str; 7] = match ch.to_ascii_uppercase() {
        '0' => [
            " ### ", "#   #", "#   #", "#   #", "#   #", "#   #", " ### ",
        ],
        '1' => [
            "  #  ", " ##  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### ",
        ],
        '2' => [
            " ### ", "#   #", "    #", "  ## ", " #   ", "#    ", "#####",
        ],
        '3' => [
            " ### ", "#   #", "    #", " ### ", "    #", "#   #", " ### ",
        ],
        '4' => [
            "   # ", "  ## ", " # # ", "#  # ", "#####", "   # ", "   # ",
        ],
        '5' => [
            "#####", "#    ", "#    ", "#### ", "    #", "#   #", " ### ",
        ],
        '6' => [
            " ### ", "#    ", "#    ", "#### ", "#   #", "#   #", " ### ",
        ],
        '7' => [
            "#####", "    #", "   # ", "  #  ", "  #  ", "  #  ", "  #  ",
        ],
        '8' => [
            " ### ", "#   #", "#   #", " ### ", "#   #", "#   #", " ### ",
        ],
        '9' => [
            " ### ", "#   #", "#   #", " ####", "    #", "    #", " ### ",
        ],
        ':' => [
            "     ", "  #  ", "  #  ", "     ", "  #  ", "  #  ", "     ",
        ],
        '-' => [
            "     ", "     ", "     ", " ### ", "     ", "     ", "     ",
        ],
        'A' => [
            " ### ", "#   #", "#   #", "#####", "#   #", "#   #", "#   #",
        ],
        'B' => [
            "#### ", "#   #", "#   #", "#### ", "#   #", "#   #", "#### ",
        ],
        'C' => [
            " ### ", "#   #", "#    ", "#    ", "#    ", "#   #", " ### ",
        ],
        'D' => [
            "#### ", "#   #", "#   #", "#   #", "#   #", "#   #", "#### ",
        ],
        'E' => [
            "#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#####",
        ],
        'F' => [
            "#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#    ",
        ],
        'G' => [
            " ### ", "#    ", "#    ", "#  ##", "#   #", "#   #", " ### ",
        ],
        'H' => [
            "#   #", "#   #", "#   #", "#####", "#   #", "#   #", "#   #",
        ],
        'I' => [
            " ### ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### ",
        ],
        'J' => [
            "  ###", "   # ", "   # ", "   # ", "#  # ", "#  # ", " ##  ",
        ],
        'K' => [
            "#   #", "#  # ", "# #  ", "##   ", "# #  ", "#  # ", "#   #",
        ],
        'L' => [
            "#    ", "#    ", "#    ", "#    ", "#    ", "#    ", "#####",
        ],
        'M' => [
            "#   #", "## ##", "# # #", "#   #", "#   #", "#   #", "#   #",
        ],
        'N' => [
            "#   #", "##  #", "# # #", "#  ##", "#   #", "#   #", "#   #",
        ],
        'O' => [
            " ### ", "#   #", "#   #", "#   #", "#   #", "#   #", " ### ",
        ],
        'P' => [
            "#### ", "#   #", "#   #", "#### ", "#    ", "#    ", "#    ",
        ],
        'Q' => [
            " ### ", "#   #", "#   #", "#   #", "# # #", "#  # ", " ## #",
        ],
        'R' => [
            "#### ", "#   #", "#   #", "#### ", "# #  ", "#  # ", "#   #",
        ],
        'S' => [
            " ### ", "#    ", "#    ", " ### ", "    #", "    #", " ### ",
        ],
        'T' => [
            "#####", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ",
        ],
        'U' => [
            "#   #", "#   #", "#   #", "#   #", "#   #", "#   #", " ### ",
        ],
        'V' => [
            "#   #", "#   #", "#   #", "#   #", "#   #", " # # ", "  #  ",
        ],
        'W' => [
            "#   #", "#   #", "#   #", "# # #", "# # #", "## ##", "#   #",
        ],
        'X' => [
            "#   #", "#   #", " # # ", "  #  ", " # # ", "#   #", "#   #",
        ],
        'Y' => [
            "#   #", "#   #", " # # ", "  #  ", "  #  ", "  #  ", "  #  ",
        ],
        'Z' => [
            "#####", "    #", "   # ", "  #  ", " #   ", "#    ", "#####",
        ],
        _ => return None,
    };
    Some(columns(pattern))
}

fn columns(pattern: [&str; 7]) -> [u8; 5] {
    let mut cols = [0u8; 5];
    for (row, line) in pattern.iter().enumerate() {
        for (col, ch) in line.chars().take(5).enumerate() {
            if ch == '#' {
                cols[col] |= 1 << row;
            }
        }
    }
    cols
}
