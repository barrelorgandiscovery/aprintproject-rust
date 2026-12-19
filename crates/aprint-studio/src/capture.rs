//! Video to a normalized book image.
//!
//! Handles and the current frame are drawn on the UI thread. Play walks the
//! kept frames so the film can be watched while the window stays put. Warping,
//! the averaged preview, and the file write run on one worker. A newer change
//! cancels a preview that has not finished.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use aprint_formats::BookTile;
use aprint_kernel::{
    Book, CaptureWindow, Scale, SourcePx, TrackIndex, DEFAULT_FRAME_STEP, DEFAULT_OVERLAP_PX,
};
use aprint_scan::{
    mapping_path, measure_advance, median_advance, pixel_scale_to, read_mapping, refine_advance,
    slice_size, stitch_span, suggest_window, warp_frame, write_mapping, CaptureMapping,
    SpanBuilder, StripBuilder, SuggestedWindow, TILE_SIDE_ASK,
};
use eframe::egui;

use crate::editor_ui;
use crate::i18n;
use crate::theme;
use crate::view::ViewTransform;

/// Same ink as the book canvas: selected edge, reference mark, desk, paper, ruler.
const WINDOW_INK: egui::Color32 = egui::Color32::from_rgb(20, 80, 160);
const HANDLE_INK: egui::Color32 = egui::Color32::from_rgb(112, 48, 28);
const DESK: egui::Color32 = egui::Color32::from_rgb(214, 210, 202);
const TRACK_INK: egui::Color32 = egui::Color32::from_rgb(40, 40, 40);
/// Same red as the book playhead.
const PLAYHEAD_INK: egui::Color32 = egui::Color32::from_rgb(190, 40, 40);
/// Height of the book strip when the column has no spare room.
const STRIP_H: f32 = 168.0;
/// Height of the join close-up, where the current frame meets the next one.
const JOIN_H: f32 = 88.0;
/// Drag handle between the pictures and the parameters, and between the two pictures.
const SPLIT: f32 = 8.0;
/// Longest preview texture, in pixels, so a long carton stays drawable.
const PREVIEW_MAX_W: f64 = 8192.0;
/// How long one kept frame stays on screen while the film is playing.
const PLAY_HOLD: Duration = Duration::from_millis(160);

/// What the studio opens after a book image is written.
pub struct CaptureResult {
    pub book_path: PathBuf,
    pub bookimage: PathBuf,
    pub tile_px: u32,
    pub tile_count: u32,
}

/// Tiles of a book image, decoded only while they meet the view.
pub struct StripBackground {
    pub book_path: PathBuf,
    bookimage: PathBuf,
    tile_px: u32,
    pub tile_count: u32,
    textures: std::collections::HashMap<u32, egui::TextureHandle>,
}

impl StripBackground {
    pub fn new(book_path: PathBuf, bookimage: PathBuf, tile_px: u32, tile_count: u32) -> Self {
        Self {
            book_path,
            bookimage,
            tile_px,
            tile_count,
            textures: std::collections::HashMap::new(),
        }
    }

    /// Decodes at most one missing tile that meets the view.
    pub fn prepare(
        &mut self,
        ctx: &egui::Context,
        view: ViewTransform,
        size: egui::Vec2,
        width_mm: f64,
    ) {
        if !(width_mm.is_finite() && width_mm > 0.0) {
            return;
        }
        let (start, end) = visible_tiles(view, size, width_mm, self.tile_count);
        self.textures.retain(|index, _| {
            *index + 1 >= start.saturating_sub(1) && *index <= end.saturating_add(1)
        });
        for index in start..end {
            if self.textures.contains_key(&index) {
                continue;
            }
            let Ok(tile) = aprint_formats::read_bookimage_tile(&self.bookimage, index) else {
                return;
            };
            if tile.width != self.tile_px || tile.height != self.tile_px {
                return;
            }
            if let Some(image) = color_image(&tile) {
                self.textures.insert(
                    index,
                    ctx.load_texture(
                        format!("bookimage-{index}"),
                        image,
                        egui::TextureOptions::NEAREST,
                    ),
                );
            }
            ctx.request_repaint();
            return;
        }
    }

    /// One textured rectangle per visible tile.
    pub fn paint(
        &self,
        painter: &egui::Painter,
        view: ViewTransform,
        origin: egui::Pos2,
        width_mm: f64,
        x0_mm: f64,
        x1_mm: f64,
    ) -> u32 {
        if !(width_mm.is_finite() && width_mm > 0.0) {
            return 0;
        }
        let left = x0_mm.min(x1_mm);
        let right = x0_mm.max(x1_mm);
        let mut shapes = 0u32;
        for index in 0..self.tile_count {
            let x = f64::from(index) * width_mm;
            let end = x + width_mm;
            if end < left || x > right {
                continue;
            }
            let Some(texture) = self.textures.get(&index) else {
                continue;
            };
            let rect = mm_rect(view, origin, x, 0.0, width_mm, width_mm);
            painter.image(
                texture.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
            shapes = shapes.saturating_add(1);
        }
        shapes
    }
}

/// The video tool. One window, film on the left and the three decisions on the right.
pub struct CaptureApp {
    instruments: Vec<(String, Scale)>,
    instrument: Option<usize>,
    video_path: Option<PathBuf>,
    sample_count: u32,
    frame_size: Option<(u32, u32)>,
    frame_index: u32,
    window: Option<CaptureWindow>,
    film: FilmView,
    fit_film: bool,
    drag: Drag,
    ask_reduce: bool,
    pixel_scale: f64,
    writing: bool,
    cancel: Option<Arc<AtomicBool>>,
    progress: Option<(u32, u32)>,
    status: String,
    error: String,
    source: Option<BookTile>,
    source_index: Option<u32>,
    source_tex: Option<egui::TextureHandle>,
    source_dirty: bool,
    preview: Option<BookTile>,
    preview_x0: f64,
    preview_tex: Option<egui::TextureHandle>,
    preview_dirty: bool,
    settle: Option<Instant>,
    /// One warped frame is waiting for the worker, which is already busy.
    want_live: bool,
    /// The short averaged span is waiting for that same worker.
    want_span: bool,
    /// The next kept frame, without rebuilding the strip.
    want_film: bool,
    preview_busy: bool,
    /// The busy worker is averaging a span, which a scrub should abandon.
    span_in_flight: bool,
    /// The worker is reading carton motion to place the handles.
    placing_handles: bool,
    /// Kept frames already laid on the strip of the reconstruction now running.
    strip_done: u32,
    /// Kept frames in that reconstruction.
    strip_total: u32,
    /// The kept frames advance on their own so the carton can be watched.
    playing: bool,
    /// When the frame now on screen may give way to the next one.
    play_after: Option<Instant>,
    /// Share of the window given to the pictures, from the left.
    split_x: f32,
    /// Share of the picture column given to the film, from the top.
    split_y: f32,
    /// Height of the strip pane, so the reconstruction can fill it.
    strip_pane_h: f32,
    /// Horizontal pan of the full strip, in preview pixels.
    strip_pan: f32,
    /// Warped current kept frame, for the join close-up.
    join_earlier: Option<BookTile>,
    /// Warped next kept frame, for the join close-up.
    join_later: Option<BookTile>,
    /// Scale used to warp those two frames.
    join_scale: f64,
    join_earlier_tex: Option<egui::TextureHandle>,
    join_later_tex: Option<egui::TextureHandle>,
    join_dirty: bool,
    /// The shared band fills the picture column so the overlap can be set by eye.
    join_focus: bool,
    /// Height of that large join, so the warp can match it.
    join_pane_h: f32,
    /// The film fills the picture column so the handles can be set against the tracks.
    grid_focus: bool,
    /// Waiting for two hole clicks that place the first and last tracks.
    fitting_holes: bool,
    /// First hole click, waiting for the hole on the last track.
    fit_hole: Option<SourcePx>,
    /// Carton advance per video sample, so a frame-step change keeps the speed.
    carton_speed: Option<f64>,
    /// Smallest and largest advance from the last multi-pair measure, and how many pairs.
    advance_spread: Option<(f64, f64, u32)>,
    /// Keep the current frame on the strip after a scrub or a new reconstruction.
    follow_mark: bool,
    worker: Worker,
    result: Option<CaptureResult>,
}

impl CaptureApp {
    pub fn open(instruments: Vec<(String, Scale)>) -> Self {
        Self {
            instruments,
            instrument: None,
            video_path: None,
            sample_count: 0,
            frame_size: None,
            frame_index: 0,
            window: None,
            film: FilmView::default(),
            fit_film: false,
            drag: Drag::None,
            ask_reduce: false,
            pixel_scale: 1.0,
            writing: false,
            cancel: None,
            progress: None,
            status: String::new(),
            error: String::new(),
            source: None,
            source_index: None,
            source_tex: None,
            source_dirty: false,
            preview: None,
            preview_x0: 0.0,
            preview_tex: None,
            preview_dirty: false,
            settle: None,
            want_live: false,
            want_span: false,
            want_film: false,
            preview_busy: false,
            span_in_flight: false,
            placing_handles: false,
            strip_done: 0,
            strip_total: 0,
            playing: false,
            play_after: None,
            split_x: 0.72,
            split_y: 0.52,
            strip_pane_h: STRIP_H,
            strip_pan: 0.0,
            join_earlier: None,
            join_later: None,
            join_scale: 1.0,
            join_earlier_tex: None,
            join_later_tex: None,
            join_dirty: false,
            join_focus: false,
            join_pane_h: JOIN_H,
            grid_focus: false,
            fitting_holes: false,
            fit_hole: None,
            carton_speed: None,
            advance_spread: None,
            follow_mark: true,
            worker: Worker::spawn(),
            result: None,
        }
    }

    pub fn title(&self) -> String {
        i18n::t().capture_title.into()
    }

    pub fn set_instruments(&mut self, instruments: Vec<(String, Scale)>) {
        let selected = self
            .instrument
            .and_then(|index| self.instruments.get(index))
            .map(|(name, _)| name.clone());
        self.instruments = instruments;
        self.instrument = selected.and_then(|name| {
            self.instruments
                .iter()
                .position(|(candidate, _)| candidate == &name)
        });
    }

    pub fn take_result(&mut self) -> Option<CaptureResult> {
        self.result.take()
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll(ui.ctx());
        self.upload(ui.ctx());
        self.advance_play();
        if !self.playing
            && self.settle.is_some_and(|at| Instant::now() >= at)
            && self.drag == Drag::None
        {
            self.settle = None;
            if self.span_in_flight {
                self.interrupt_preview();
            }
            self.send_span();
        }
        if self.playing
            || self.settle.is_some()
            || self.writing
            || self.preview_busy
            || self.want_live
            || self.want_span
            || self.want_film
        {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }
        let avail = ui.available_size();
        let split_x = self.split_x.clamp(0.48, 0.84);
        let pictures_w = (avail.x * split_x).clamp(280.0, (avail.x - 240.0 - SPLIT).max(280.0));
        let right_w = (avail.x - pictures_w - SPLIT).max(240.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(pictures_w, avail.y),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_size(egui::vec2(pictures_w, avail.y));
                    ui.set_max_width(pictures_w);
                    if self.join_focus {
                        self.focus_join(ui);
                    } else if self.grid_focus {
                        self.focus_grid(ui);
                    } else {
                        ui.label(i18n::t().capture_film_hint);
                        let rest = ui.available_height();
                        let film_h = (rest * self.split_y.clamp(0.32, 0.72))
                            .clamp(160.0, (rest - 120.0).max(160.0));
                        self.film_view(ui, film_h);
                        self.playhead(ui);
                        self.split_handle(ui, false, rest);
                        self.preview_view(ui);
                    }
                },
            );
            self.split_handle(ui, true, avail.x);
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, avail.y),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        self.window_section(ui);
                        ui.add_space(f32::from(theme::SPACE_LG));
                        self.scale_section(ui);
                        ui.add_space(f32::from(theme::SPACE_LG));
                        self.write_section(ui);
                    });
                },
            );
        });
        self.dispatch_preview();
    }

    fn split_handle(&mut self, ui: &mut egui::Ui, vertical: bool, span: f32) {
        let size = if vertical {
            egui::vec2(SPLIT, ui.available_height())
        } else {
            egui::vec2(ui.available_width(), SPLIT)
        };
        let (response, painter) = ui.allocate_painter(size, egui::Sense::drag());
        painter.rect_filled(response.rect, 0.0, theme::STROKE);
        if response.dragged() {
            let delta = response.drag_delta();
            let span = span.max(1.0);
            if vertical {
                self.split_x = (self.split_x + delta.x / span).clamp(0.48, 0.84);
            } else {
                self.split_y = (self.split_y + delta.y / span).clamp(0.32, 0.72);
            }
        }
    }

    fn film_view(&mut self, ui: &mut egui::Ui, height: f32) {
        let (response, painter) = ui.allocate_painter(
            egui::vec2(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        let hover = if self.fitting_holes {
            if self.fit_hole.is_some() {
                i18n::t().capture_fit_last
            } else {
                i18n::t().capture_fit_first
            }
        } else {
            i18n::t().capture_film_hover
        };
        response.clone().on_hover_text(hover);
        painter.rect_filled(response.rect, 0.0, DESK);
        if self.source_tex.is_none() {
            painter.text(
                response.rect.center(),
                egui::Align2::CENTER_CENTER,
                i18n::t().capture_open_prompt,
                egui::FontId::proportional(14.0),
                TRACK_INK,
            );
            return;
        }
        if self.fit_film {
            if let Some((width, height)) = self.frame_size {
                self.film.fit(response.rect, width, height);
            }
            self.fit_film = false;
        }
        self.pointer(&response);
        if let Some(texture) = &self.source_tex {
            if let Some((width, height)) = self.frame_size {
                let rect = self.film.image_rect(response.rect, width, height);
                painter.image(
                    texture.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
        }
        self.paint_window(&painter, response.rect);
    }

    fn pointer(&mut self, response: &egui::Response) {
        if response.hovered() {
            let scroll = response.ctx.input(|input| input.smooth_scroll_delta.y);
            if scroll.abs() > 0.0 {
                if let Some(pos) = response.hover_pos() {
                    let before = self.film.to_image(response.rect, pos);
                    let factor = (f64::from(scroll) * 0.001).exp();
                    self.film.zoom = (self.film.zoom * factor).clamp(0.05, 40.0);
                    let after = self.film.to_image(response.rect, pos);
                    self.film.origin_x += before.x - after.x;
                    self.film.origin_y += before.y - after.y;
                }
            }
        }
        if response.drag_started() {
            if self.playing {
                self.stop_play();
            }
            let pos = response
                .interact_pointer_pos()
                .unwrap_or(response.rect.center());
            self.drag = self
                .hit_handle(response.rect, pos)
                .map_or(Drag::Pan, Drag::Handle);
        }
        if response.dragged() {
            let delta = response.drag_delta();
            match self.drag {
                Drag::Pan => {
                    let zoom = self.film.zoom.max(1e-3);
                    self.film.origin_x -= f64::from(delta.x) / zoom;
                    self.film.origin_y -= f64::from(delta.y) / zoom;
                }
                Drag::Handle(kind) => {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let point = self.film.to_image(response.rect, pos);
                        self.move_handle(kind, point);
                    }
                }
                Drag::None => {}
            }
        }
        if response.drag_stopped() {
            let was_handle = matches!(self.drag, Drag::Handle(_));
            self.drag = Drag::None;
            if was_handle {
                self.settle = Some(Instant::now() + Duration::from_millis(150));
            }
        }
        if self.fitting_holes && response.clicked() && !self.writing {
            if let Some(pos) = response
                .interact_pointer_pos()
                .or_else(|| response.hover_pos())
            {
                if self.hit_handle(response.rect, pos).is_none() {
                    self.take_fit_click(self.film.to_image(response.rect, pos));
                }
            }
        }
    }

    fn move_handle(&mut self, kind: HandleKind, point: SourcePx) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let mut origin = window.origin();
        let mut travel = window.travel();
        let mut width = window.width();
        match kind {
            HandleKind::Origin => {
                let dx = point.x - origin.x;
                let dy = point.y - origin.y;
                origin = point;
                travel.x += dx;
                travel.y += dy;
                width.x += dx;
                width.y += dy;
            }
            HandleKind::Travel => travel = point,
            HandleKind::Width => width = point,
        }
        if self
            .window
            .as_mut()
            .is_some_and(|window| window.set_handles(origin, travel, width).is_ok())
        {
            self.want_live = true;
            if self.span_in_flight {
                self.interrupt_preview();
            }
        }
    }

    fn hit_handle(&self, rect: egui::Rect, pos: egui::Pos2) -> Option<HandleKind> {
        let window = self.window.as_ref()?;
        let handles = [
            (HandleKind::Origin, window.origin()),
            (HandleKind::Travel, window.travel()),
            (HandleKind::Width, window.width()),
        ];
        handles
            .into_iter()
            .find(|(_, point)| self.film.to_screen(rect, *point).distance(pos) <= 12.0)
            .map(|(kind, _)| kind)
    }

    fn paint_window(&self, painter: &egui::Painter, rect: egui::Rect) {
        let Some(window) = &self.window else {
            return;
        };
        let corners = window.rectangle();
        let screen: Vec<egui::Pos2> = corners
            .iter()
            .map(|point| self.film.to_screen(rect, *point))
            .collect();
        let stroke = egui::Stroke::new(1.5, WINDOW_INK);
        for pair in screen.windows(2) {
            painter.line_segment([pair[0], pair[1]], stroke);
        }
        if let (Some(first), Some(last)) = (screen.first(), screen.last()) {
            painter.line_segment([*last, *first], stroke);
        }
        if screen.len() == 4 {
            self.paint_tracks(painter, &screen);
            let origin_mid = screen[0] + (screen[3] - screen[0]) * 0.5;
            let travel_mid = screen[1] + (screen[2] - screen[1]) * 0.5;
            painter.line_segment([travel_mid, origin_mid], stroke);
            let back = (travel_mid - origin_mid).normalized() * 10.0;
            painter.line_segment([origin_mid, origin_mid + rotate(back, 0.5)], stroke);
            painter.line_segment([origin_mid, origin_mid + rotate(back, -0.5)], stroke);
        }
        if let Some(point) = self.fit_hole {
            let at = self.film.to_screen(rect, point);
            painter.circle_stroke(at, 7.0, egui::Stroke::new(1.5, HANDLE_INK));
        }
        let labels = [
            i18n::t().capture_origin,
            i18n::t().capture_travel,
            i18n::t().capture_width_handle,
        ];
        let points = [window.origin(), window.travel(), window.width()];
        for (label, point) in labels.into_iter().zip(points) {
            let at = self.film.to_screen(rect, point);
            painter.circle_filled(at, 5.0, HANDLE_INK);
            painter.text(
                at + egui::vec2(8.0, -14.0),
                egui::Align2::LEFT_TOP,
                label,
                egui::FontId::proportional(12.0),
                WINDOW_INK,
            );
        }
    }

    fn paint_tracks(&self, painter: &egui::Painter, screen: &[egui::Pos2]) {
        let Some((_, scale)) = self.selected_scale() else {
            return;
        };
        let width = scale.width().0;
        if !(width.is_finite() && width > 0.0) || screen.len() != 4 {
            return;
        }
        let stroke = egui::Stroke::new(1.0, TRACK_INK);
        for index in 0..scale.tracks().len() {
            let Ok(track) = u16::try_from(index) else {
                continue;
            };
            let frac = (scale.track_axis(TrackIndex(track)).0 / width) as f32;
            let from = screen[0] + (screen[3] - screen[0]) * frac;
            let to = screen[1] + (screen[2] - screen[1]) * frac;
            painter.line_segment([from, to], stroke);
        }
    }

    fn playhead(&mut self, ui: &mut egui::Ui) {
        let text = i18n::t();
        let usable = self.usable();
        if usable == 0 {
            return;
        }
        let index_now = self.frame_index.min(usable - 1);
        ui.horizontal(|ui| {
            let play = editor_ui::enabled_command(
                ui,
                !self.writing && !self.playing,
                crate::icons::PLAY,
                text.play,
            )
            .on_hover_text(if self.playing {
                text.capture_playing
            } else {
                text.capture_play_hint
            });
            if play.clicked() {
                self.start_play();
            }
            let stop = editor_ui::enabled_command(
                ui,
                self.playing && !self.writing,
                crate::icons::STOP,
                text.stop,
            )
            .on_hover_text(text.capture_stop_hint);
            if stop.clicked() {
                self.stop_play();
            }
            let rewind = editor_ui::enabled_command(
                ui,
                !self.writing && (self.playing || index_now > 0),
                crate::icons::REWIND,
                text.rewind,
            )
            .on_hover_text(text.capture_rewind_hint);
            if rewind.clicked() {
                self.rewind_film();
            }
            let can_detect = !self.writing && usable >= 2;
            let detect = editor_ui::enabled_command(
                ui,
                can_detect,
                crate::icons::AUTODETECT,
                text.capture_autodetect,
            );
            let detect = if can_detect {
                detect.on_hover_text(text.capture_autodetect_hint)
            } else {
                detect.on_disabled_hover_text(text.capture_autodetect_need)
            };
            if detect.clicked() {
                self.start_autodetect();
            }
            ui.label(i18n::fill(
                text.capture_frame,
                &[
                    ("n", &(index_now + 1).to_string()),
                    ("total", &usable.to_string()),
                ],
            ));
        });
        let mut index = index_now;
        let response = ui
            .scope(|ui| {
                ui.spacing_mut().slider_width = ui.available_width().max(120.0);
                ui.add(
                    egui::Slider::new(&mut index, 0..=(usable - 1))
                        .show_value(false)
                        .trailing_fill(true),
                )
            })
            .inner;
        if response.changed() {
            self.playing = false;
            self.play_after = None;
            self.frame_index = index;
            self.follow_mark = true;
            self.want_span = false;
            self.want_live = false;
            self.show_film();
            self.settle = Some(Instant::now() + Duration::from_millis(150));
        }
    }

    fn focus_join(&mut self, ui: &mut egui::Ui) {
        let text = i18n::t();
        ui.label(text.capture_join_focus_hint);
        if ui.button(text.capture_join_leave).clicked() {
            self.set_join_focus(false);
        }
        self.playhead(ui);
        let height = ui.available_height().max(JOIN_H);
        if (height - self.join_pane_h).abs() > 24.0 {
            self.join_pane_h = height;
            self.show_film();
        }
        self.join_overlay(ui, height);
    }

    fn set_join_focus(&mut self, on: bool) {
        if self.join_focus == on {
            return;
        }
        self.join_focus = on;
        if on {
            self.grid_focus = false;
            self.join_pane_h = JOIN_H;
        }
        self.playing = false;
        self.play_after = None;
        self.show_film();
    }

    fn focus_grid(&mut self, ui: &mut egui::Ui) {
        let text = i18n::t();
        ui.label(text.capture_grid_focus_hint);
        if ui.button(text.capture_join_leave).clicked() {
            self.set_grid_focus(false);
        }
        if self.fitting_holes {
            editor_ui::hint_line(
                ui,
                if self.fit_hole.is_some() {
                    text.capture_fit_last
                } else {
                    text.capture_fit_first
                },
            );
        }
        let height = ui.available_height().max(160.0);
        self.film_view(ui, (height - 72.0).max(120.0));
        self.playhead(ui);
    }

    fn set_grid_focus(&mut self, on: bool) {
        if self.grid_focus == on {
            return;
        }
        self.grid_focus = on;
        if on {
            self.join_focus = false;
        }
        self.playing = false;
        self.play_after = None;
    }

    fn grid_tools(&mut self, ui: &mut egui::Ui) {
        let text = i18n::t();
        let can_fit = !self.writing
            && self.window.is_some()
            && self.source.is_some()
            && self.selected_scale().is_some();
        ui.horizontal(|ui| {
            let fit = ui.add_enabled(can_fit, egui::Button::new(text.capture_fit_holes));
            let fit = if can_fit {
                fit.on_hover_text(text.capture_fit_holes_hint)
            } else {
                fit.on_disabled_hover_text(text.capture_fit_need)
            };
            if fit.clicked() {
                self.fit_to_holes();
            }
            let two = ui.add_enabled(can_fit, egui::Button::new(text.capture_fit_two));
            let two = if can_fit {
                two.on_hover_text(text.capture_fit_two_hint)
            } else {
                two.on_disabled_hover_text(text.capture_fit_need)
            };
            if two.clicked() {
                self.fitting_holes = !self.fitting_holes;
                self.fit_hole = None;
                if self.fitting_holes {
                    self.set_grid_focus(true);
                    self.status = text.capture_fit_first.into();
                }
            }
            let can_focus = !self.writing && self.window.is_some() && self.source.is_some();
            let focus = ui.add_enabled(can_focus, egui::Button::new(text.capture_grid_focus));
            let focus = if can_focus {
                focus.on_hover_text(text.capture_grid_focus_hint)
            } else {
                focus.on_disabled_hover_text(text.capture_waiting)
            };
            if focus.clicked() {
                self.set_grid_focus(true);
            }
        });
        if self.fitting_holes {
            editor_ui::hint_line(
                ui,
                if self.fit_hole.is_some() {
                    text.capture_fit_last
                } else {
                    text.capture_fit_first
                },
            );
        }
    }

    fn take_fit_click(&mut self, point: SourcePx) {
        if let Some(first) = self.fit_hole {
            self.fitting_holes = false;
            self.fit_hole = None;
            self.apply_fit_rows(first, point);
        } else {
            self.fit_hole = Some(point);
            self.status = i18n::t().capture_fit_last.into();
        }
    }

    fn fit_to_holes(&mut self) {
        let Some((first, last)) = self.hole_rows() else {
            self.error = i18n::t().capture_fit_failed.into();
            return;
        };
        self.apply_fit_rows(first, last);
    }

    fn apply_fit_rows(&mut self, first: SourcePx, last: SourcePx) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let Some((_, scale)) = self.selected_scale() else {
            self.error = i18n::t().capture_no_instrument.into();
            return;
        };
        let tracks = scale.tracks().len();
        let width_mm = scale.width().0;
        if tracks < 2 || !(width_mm.is_finite() && width_mm > 0.0) {
            self.error = i18n::t().capture_fit_failed.into();
            return;
        }
        let Ok(last_track) = u16::try_from(tracks - 1) else {
            return;
        };
        let first_frac = scale.track_axis(TrackIndex(0)).0 / width_mm;
        let last_frac = scale.track_axis(TrackIndex(last_track)).0 / width_mm;
        let Some((origin, travel, width)) = fit_handles_to_rows(
            window.origin(),
            window.travel(),
            window.width(),
            first,
            last,
            first_frac,
            last_frac,
        ) else {
            self.error = i18n::t().capture_fit_failed.into();
            return;
        };
        if self
            .window
            .as_mut()
            .is_some_and(|window| window.set_handles(origin, travel, width).is_ok())
        {
            self.error.clear();
            self.status = i18n::t().capture_fitted.into();
            self.preview_one();
            self.settle = Some(Instant::now() + Duration::from_millis(150));
        } else {
            self.error = i18n::t().capture_fit_failed.into();
        }
    }

    fn hole_rows(&self) -> Option<(SourcePx, SourcePx)> {
        let window = self.window.as_ref()?;
        let source = self.source.as_ref()?;
        let (frame_w, frame_h) = self.frame_size?;
        hole_rows_in(window, source, frame_w, frame_h)
    }

    fn join_view(&mut self, ui: &mut egui::Ui) {
        let text = i18n::t();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
            ui.strong(text.capture_join);
        });
        editor_ui::hint_line(ui, text.capture_join_hint);
        self.join_overlay(ui, JOIN_H);
        let can_focus = !self.writing && self.usable() >= 2;
        let focus = ui.add_enabled(can_focus, egui::Button::new(text.capture_join_focus));
        let focus = if can_focus {
            focus.on_hover_text(text.capture_join_focus_hint)
        } else {
            focus.on_disabled_hover_text(text.capture_detect_need)
        };
        if focus.clicked() {
            self.set_join_focus(true);
        }
    }

    fn join_overlay(&mut self, ui: &mut egui::Ui, height: f32) {
        let text = i18n::t();
        let (response, painter) = ui.allocate_painter(
            egui::vec2(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        response.clone().on_hover_text(text.capture_join_drag_hint);
        painter.rect_filled(response.rect, 0.0, DESK);
        let (Some(earlier_tex), Some(later_tex), Some(earlier), Some(later), Some(window)) = (
            self.join_earlier_tex.as_ref(),
            self.join_later_tex.as_ref(),
            self.join_earlier.as_ref(),
            self.join_later.as_ref(),
            self.window.as_ref(),
        ) else {
            painter.text(
                response.rect.center(),
                egui::Align2::CENTER_CENTER,
                text.capture_join_empty,
                egui::FontId::proportional(14.0),
                TRACK_INK,
            );
            return;
        };
        let tile_h = earlier.height.max(1) as f32;
        let overlap_px = window.overlap_px();
        let advance = (overlap_px * self.join_scale) as f32;
        let Some((earlier_uv, later_uv, shared)) = shared_band(
            earlier.width.max(1) as f32,
            later.width.max(1) as f32,
            advance,
        ) else {
            painter.text(
                response.rect.center(),
                egui::Align2::CENTER_CENTER,
                text.capture_join_empty,
                egui::FontId::proportional(14.0),
                TRACK_INK,
            );
            return;
        };
        let fit = (response.rect.height() / tile_h).min(response.rect.width() / shared.max(1.0));
        let draw_w = shared * fit;
        let draw_h = tile_h * fit;
        let draw = egui::Rect::from_center_size(response.rect.center(), egui::vec2(draw_w, draw_h));
        painter.image(earlier_tex.id(), draw, earlier_uv, egui::Color32::WHITE);
        painter.image(
            later_tex.id(),
            draw,
            later_uv,
            egui::Color32::from_white_alpha(150),
        );
        if response.dragged() && !self.writing {
            let delta = response.drag_delta().x;
            if delta.abs() > 0.0 && fit > 1e-3 && self.join_scale > 1e-6 {
                let next = overlap_px + f64::from(delta) / f64::from(fit) / self.join_scale;
                self.apply_overlap(next);
            }
        }
        if response.drag_stopped() {
            self.settle = Some(Instant::now() + Duration::from_millis(150));
        }
    }

    fn apply_overlap(&mut self, overlap: f64) {
        let travel = self
            .window
            .as_ref()
            .map(CaptureWindow::travel_len)
            .unwrap_or(0.0);
        let overlap = overlap.clamp(0.1, (travel - 0.1).max(0.1));
        if self
            .window
            .as_mut()
            .is_some_and(|window| window.set_overlap_px(overlap).is_ok())
        {
            self.remember_speed();
            self.advance_spread = None;
            self.follow_mark = true;
            self.preview_one();
        }
    }

    fn remember_speed(&mut self) {
        if let Some(window) = &self.window {
            let step = f64::from(window.frame_step().max(1));
            self.carton_speed = Some(window.overlap_px() / step);
        }
    }

    fn preview_view(&mut self, ui: &mut egui::Ui) {
        let text = i18n::t();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
            ui.strong(text.capture_strip);
            if self.strip_working() {
                ui.spinner();
                if self.strip_total > 0 {
                    ui.label(i18n::fill(
                        text.capture_strip_progress,
                        &[
                            ("done", &self.strip_done.to_string()),
                            ("total", &self.strip_total.to_string()),
                        ],
                    ));
                } else {
                    ui.label(text.capture_strip_working);
                }
            }
        });
        editor_ui::hint_line(ui, text.capture_strip_hint);
        let height = ui.available_height().max(STRIP_H);
        if (height - self.strip_pane_h).abs() > 8.0 && !self.playing {
            self.strip_pane_h = height;
            self.settle = Some(Instant::now() + Duration::from_millis(150));
        } else {
            self.strip_pane_h = height;
        }
        let (response, painter) = ui.allocate_painter(
            egui::vec2(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        painter.rect_filled(response.rect, 0.0, DESK);
        let Some(texture) = &self.preview_tex else {
            painter.text(
                response.rect.center(),
                egui::Align2::CENTER_CENTER,
                text.capture_preview_empty,
                egui::FontId::proportional(14.0),
                TRACK_INK,
            );
            return;
        };
        let Some(preview) = &self.preview else {
            return;
        };
        let image_w = preview.width.max(1) as f32;
        let image_h = preview.height.max(1) as f32;
        let fit = response.rect.height() / image_h;
        let draw_w = image_w * fit;
        let max_pan = (draw_w - response.rect.width()).max(0.0);
        if self.follow_mark {
            if let Some(place) = self.strip_mark(preview.width) {
                let mark = place * draw_w;
                self.strip_pan = (mark - response.rect.width() * 0.5).clamp(0.0, max_pan);
            }
            self.follow_mark = false;
        }
        if response.dragged() {
            self.follow_mark = false;
            self.strip_pan = (self.strip_pan - response.drag_delta().x).clamp(0.0, max_pan);
        } else {
            self.strip_pan = self.strip_pan.clamp(0.0, max_pan);
        }
        let left = if draw_w <= response.rect.width() {
            response.rect.center().x - draw_w * 0.5
        } else {
            response.rect.left() - self.strip_pan
        };
        let draw = egui::Rect::from_min_size(
            egui::pos2(left, response.rect.top()),
            egui::vec2(draw_w, response.rect.height()),
        );
        painter.image(
            texture.id(),
            draw,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        painter.rect_stroke(
            draw,
            0.0,
            egui::Stroke::new(1.0, TRACK_INK),
            egui::StrokeKind::Inside,
        );
        if let Some((_, scale)) = self.selected_scale() {
            let width = scale.width().0;
            if width > 0.0 {
                for index in 0..scale.tracks().len() {
                    let Ok(track) = u16::try_from(index) else {
                        continue;
                    };
                    let y = draw.top()
                        + (scale.track_axis(TrackIndex(track)).0 / width) as f32 * draw.height();
                    painter.line_segment(
                        [
                            egui::pos2(draw.left().max(response.rect.left()), y),
                            egui::pos2(draw.right().min(response.rect.right()), y),
                        ],
                        egui::Stroke::new(1.0, TRACK_INK),
                    );
                }
            }
        }
        if let Some(place) = self.strip_mark(preview.width) {
            let x = draw.left() + place * draw.width();
            if x >= response.rect.left() && x <= response.rect.right() {
                painter.line_segment(
                    [egui::pos2(x, draw.top()), egui::pos2(x, draw.bottom())],
                    egui::Stroke::new(2.0, PLAYHEAD_INK),
                );
            }
        }
    }

    fn window_section(&mut self, ui: &mut egui::Ui) {
        let text = i18n::t();
        editor_ui::section(ui, text.capture_window, text.capture_window_hint, |ui| {
            ui.horizontal(|ui| {
                if editor_ui::command_button(ui, crate::icons::FILM, text.capture_open).clicked() {
                    self.open_video();
                }
                if editor_ui::command_button(ui, crate::icons::FOLDER, text.capture_open_mapping)
                    .clicked()
                {
                    self.open_mapping();
                }
            });
            let can_flip = self.window.is_some() && !self.writing;
            if ui
                .add_enabled(can_flip, egui::Button::new(text.capture_flip))
                .clicked()
            {
                if let Some(window) = &mut self.window {
                    window.mirror_width();
                }
                self.preview_one();
                self.settle = Some(Instant::now() + Duration::from_millis(150));
            }
        });
    }

    fn scale_section(&mut self, ui: &mut egui::Ui) {
        let text = i18n::t();
        editor_ui::section(ui, text.capture_scale, text.capture_scale_hint, |ui| {
            self.advance_feedback(ui);
            if !self.join_focus {
                self.join_view(ui);
            }
            if self.instruments.is_empty() {
                ui.label(text.capture_no_instruments);
            } else {
                let offers: Vec<crate::instrument_pick::Offer<'_>> = self
                    .instruments
                    .iter()
                    .map(|(name, scale)| crate::instrument_pick::Offer {
                        name,
                        description: None,
                        scale,
                        picture: None,
                    })
                    .collect();
                if let Some(index) = crate::instrument_pick::choice(
                    ui,
                    "capture-instrument",
                    text.capture_instrument,
                    &offers,
                    self.instrument,
                ) {
                    self.instrument = Some(index);
                }
            }
            self.grid_tools(ui);
            let can_edit = self.window.is_some() && !self.writing;
            let old_step = self
                .window
                .as_ref()
                .map(CaptureWindow::frame_step)
                .unwrap_or(DEFAULT_FRAME_STEP);
            let old_overlap = self
                .window
                .as_ref()
                .map(CaptureWindow::overlap_px)
                .unwrap_or(DEFAULT_OVERLAP_PX);
            let mut step = old_step;
            let mut overlap = old_overlap;
            let mut advance_changed = false;
            ui.add_enabled_ui(can_edit, |ui| {
                ui.horizontal(|ui| {
                    ui.label(text.capture_frame_step);
                    if ui
                        .add(egui::DragValue::new(&mut step).range(1..=10_000))
                        .changed()
                    {
                        advance_changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
                    ui.label(text.capture_overlap);
                    if ui
                        .add(
                            egui::DragValue::new(&mut overlap)
                                .range(0.1..=100_000.0)
                                .speed(0.5),
                        )
                        .changed()
                    {
                        advance_changed = true;
                    }
                    if ui.button(text.capture_overlap_down).clicked() {
                        overlap = (overlap - 1.0).max(0.1);
                        advance_changed = true;
                    }
                    if ui.button(text.capture_overlap_up).clicked() {
                        overlap += 1.0;
                        advance_changed = true;
                    }
                });
            });
            if let Some(speed) = self.carton_speed {
                ui.label(i18n::fill(
                    text.capture_speed,
                    &[("speed", &format!("{speed:.2}"))],
                ));
            }
            if let Some((min, max, pairs)) = self.advance_spread {
                ui.label(i18n::fill(
                    text.capture_advance_spread,
                    &[
                        ("min", &format!("{min:.1}")),
                        ("max", &format!("{max:.1}")),
                        ("n", &pairs.to_string()),
                    ],
                ));
            }
            ui.add_space(f32::from(theme::SPACE_MD));
            let can_detect = can_edit && self.usable() >= 2;
            let detect = editor_ui::primary_button(ui, can_detect, text.capture_detect);
            let detect = if can_detect {
                detect.on_hover_text(text.capture_detect_hint)
            } else {
                detect.on_disabled_hover_text(text.capture_detect_need)
            };
            if detect.clicked() {
                self.start_detect();
            }
            if advance_changed {
                self.follow_mark = true;
                if step != old_step && (overlap - old_overlap).abs() < 1e-6 {
                    overlap = overlap_after_step(old_step, step, overlap, self.carton_speed);
                }
                if let Some(window) = &mut self.window {
                    let _ = window.set_frame_step(step);
                    let _ = window.set_overlap_px(overlap);
                }
                self.remember_speed();
                self.advance_spread = None;
                self.frame_index = self.frame_index.min(self.usable().saturating_sub(1));
                self.preview_one();
                self.settle = Some(Instant::now() + Duration::from_millis(150));
            }
            if let Some(line) = self.status_line() {
                ui.add_space(f32::from(theme::SPACE_SM));
                ui.label(line);
            }
        });
    }

    /// Travel, advance, and the shared remainder. Shown before the fields that change them.
    fn advance_feedback(&self, ui: &mut egui::Ui) {
        let text = i18n::t();
        let Some(window) = &self.window else {
            editor_ui::hint_line(ui, text.capture_advance_need_video);
            return;
        };
        let fit = AdvanceFit::from_window(window);
        ui.label(i18n::fill(
            text.capture_advance_fit,
            &[
                ("travel", &format!("{:.1}", fit.travel_px)),
                ("advance", &format!("{:.1}", fit.advance_px)),
                ("shared", &format!("{:.1}", fit.shared_px.max(0.0))),
            ],
        ));
        if let Some((_, scale)) = self.selected_scale() {
            if let Ok(mm_per_px) = window.mm_per_px(scale) {
                ui.label(i18n::fill(
                    text.capture_advance_fit_mm,
                    &[
                        ("travel", &format!("{:.2}", fit.travel_px * mm_per_px)),
                        ("advance", &format!("{:.2}", fit.advance_px * mm_per_px)),
                        (
                            "shared",
                            &format!("{:.2}", fit.shared_px.max(0.0) * mm_per_px),
                        ),
                    ],
                ));
            }
        }
        if fit.has_gap() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                i18n::fill(
                    text.capture_advance_gap,
                    &[
                        ("advance", &format!("{:.1}", fit.advance_px)),
                        ("travel", &format!("{:.1}", fit.travel_px)),
                    ],
                ),
            );
        }
    }

    fn write_section(&mut self, ui: &mut egui::Ui) {
        let text = i18n::t();
        if !self.error.is_empty() {
            editor_ui::error_banner(ui, &self.error);
            ui.add_space(f32::from(theme::SPACE_SM));
        }
        if self.ask_reduce {
            let px = self
                .window
                .as_ref()
                .and_then(|window| window.tile_side().ok())
                .unwrap_or(0);
            ui.label(i18n::fill(text.capture_reduce, &[("px", &px.to_string())]));
            ui.add_space(f32::from(theme::SPACE_MD));
            ui.horizontal(|ui| {
                if editor_ui::primary_button(ui, true, text.capture_reduce_yes).clicked() {
                    self.pixel_scale = self
                        .window
                        .as_ref()
                        .and_then(|window| pixel_scale_to(window, TILE_SIDE_ASK).ok())
                        .unwrap_or(1.0);
                    self.ask_reduce = false;
                    self.choose_output();
                }
                if ui.button(text.capture_reduce_no).clicked() {
                    self.pixel_scale = 1.0;
                    self.ask_reduce = false;
                    self.choose_output();
                }
            });
            ui.add_space(f32::from(theme::SPACE_LG));
            if ui.button(text.capture_cancel).clicked() {
                self.ask_reduce = false;
            }
            return;
        }
        if self.writing {
            let (done, total) = self.progress.unwrap_or((0, 1));
            ui.label(i18n::fill(
                text.capture_writing,
                &[("n", &done.to_string()), ("total", &total.to_string())],
            ));
            ui.add_space(f32::from(theme::SPACE_MD));
            if ui.button(text.capture_cancel).clicked() {
                if let Some(cancel) = &self.cancel {
                    cancel.store(true, Ordering::Relaxed);
                }
            }
            return;
        }
        let reason = self.block_reason();
        ui.horizontal(|ui| {
            let response = editor_ui::primary_button(ui, reason.is_none(), text.capture_write);
            if let Some(reason) = reason {
                response.on_disabled_hover_text(reason);
            } else if response.clicked() {
                self.start_write();
            }
            if editor_ui::command_button(ui, crate::icons::SAVE, text.capture_save_mapping)
                .clicked()
            {
                self.save_mapping();
            }
        });
        if !self.status.is_empty() {
            ui.add_space(f32::from(theme::SPACE_SM));
            ui.label(&self.status);
        }
    }

    fn block_reason(&self) -> Option<&'static str> {
        let text = i18n::t();
        if self.video_path.is_none() {
            return Some(text.capture_no_video);
        }
        if self.source.is_none() || self.window.is_none() {
            return Some(text.capture_waiting);
        }
        if self.instrument.is_none() {
            return Some(text.capture_no_instrument);
        }
        if self
            .window
            .as_ref()
            .is_some_and(|window| AdvanceFit::from_window(window).has_gap())
        {
            return Some(text.capture_gap_write);
        }
        None
    }

    fn start_write(&mut self) {
        let Some(window) = &self.window else {
            return;
        };
        if window.tile_side().unwrap_or(0) > TILE_SIDE_ASK {
            self.ask_reduce = true;
            self.pixel_scale = 1.0;
            return;
        }
        self.pixel_scale = 1.0;
        self.choose_output();
    }

    fn choose_output(&mut self) {
        let Some(mut path) = rfd::FileDialog::new()
            .add_filter("bookimage", &["bookimage"])
            .save_file()
        else {
            return;
        };
        if path.extension().and_then(|ext| ext.to_str()) != Some("bookimage") {
            path.set_extension("bookimage");
        }
        self.begin_write(path);
    }

    fn begin_write(&mut self, bookimage: PathBuf) {
        let (Some(window), Some(video)) = (self.window.clone(), self.video_path.clone()) else {
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = Some(Arc::clone(&cancel));
        self.playing = false;
        self.play_after = None;
        self.interrupt_preview();
        self.writing = true;
        self.progress = Some((0, 1));
        self.error.clear();
        let _ = self.worker.tx.send(Request::Write {
            window,
            video,
            bookimage,
            pixel_scale: self.pixel_scale,
            cancel,
        });
    }

    fn open_video(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("MP4", &["mp4", "MP4"])
            .pick_file()
        else {
            return;
        };
        self.launch_video(path);
    }

    fn launch_video(&mut self, path: PathBuf) {
        self.playing = false;
        self.play_after = None;
        self.settle = None;
        self.want_live = false;
        self.want_span = false;
        self.want_film = false;
        self.interrupt_preview();
        self.video_path = Some(path.clone());
        self.sample_count = 0;
        self.frame_size = None;
        self.frame_index = 0;
        self.source = None;
        self.source_index = None;
        self.source_dirty = false;
        self.preview = None;
        self.preview_dirty = false;
        self.join_earlier = None;
        self.join_later = None;
        self.join_earlier_tex = None;
        self.join_later_tex = None;
        self.join_dirty = false;
        self.join_focus = false;
        self.grid_focus = false;
        self.fitting_holes = false;
        self.fit_hole = None;
        self.advance_spread = None;
        self.error.clear();
        self.status.clear();
        let _ = self.worker.tx.send(Request::Open(path));
    }

    fn open_mapping(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("capture", &["capture"])
            .pick_file()
        else {
            return;
        };
        match read_mapping(&path) {
            Ok(mapping) => {
                self.window = Some(mapping.window);
                self.remember_speed();
                self.instrument = self
                    .instruments
                    .iter()
                    .position(|(name, _)| name == &mapping.instrument);
                self.launch_video(mapping.video);
            }
            Err(err) => {
                self.error = i18n::fill(
                    i18n::t().capture_mapping_failed,
                    &[("err", &err.to_string())],
                );
            }
        }
    }

    fn save_mapping(&mut self) {
        let (Some(window), Some(video)) = (self.window.clone(), self.video_path.clone()) else {
            self.error = i18n::t().capture_no_video.into();
            return;
        };
        let Some(mut path) = rfd::FileDialog::new()
            .add_filter("bookimage", &["bookimage"])
            .save_file()
        else {
            return;
        };
        if path.extension().and_then(|ext| ext.to_str()) != Some("bookimage") {
            path.set_extension("bookimage");
        }
        let instrument = self
            .instrument
            .and_then(|index| self.instruments.get(index))
            .map(|(name, _)| name.clone())
            .unwrap_or_default();
        let mapping = CaptureMapping {
            window,
            video,
            instrument,
        };
        let sidecar = mapping_path(&path);
        match write_mapping(&sidecar, &mapping) {
            Ok(()) => {
                self.status = i18n::fill(
                    i18n::t().capture_saved,
                    &[("name", &sidecar.display().to_string())],
                );
                self.error.clear();
            }
            Err(err) => self.error = err.to_string(),
        }
    }

    fn preview_one(&mut self) {
        self.playing = false;
        self.play_after = None;
        self.show_frame();
    }

    fn show_frame(&mut self) {
        if self.window.is_none() || self.video_path.is_none() {
            return;
        }
        self.want_live = true;
        self.abandon_span();
    }

    /// The picture only. The strip stays until the playhead settles.
    fn show_film(&mut self) {
        if self.window.is_none() || self.video_path.is_none() {
            return;
        }
        self.want_film = true;
        self.abandon_span();
    }

    fn abandon_span(&mut self) {
        // A single frame is left to finish, so a drag still shows pictures.
        // A span is abandoned: it would block the film until every frame in it decoded.
        if self.span_in_flight {
            self.interrupt_preview();
        }
    }

    /// Bumps the worker generation so a stitch still running is abandoned.
    fn interrupt_preview(&mut self) {
        if self.preview_busy {
            let _ = self.worker.bump();
        }
    }

    fn start_play(&mut self) {
        let usable = self.usable();
        if usable == 0 || self.writing {
            return;
        }
        if self.frame_index + 1 >= usable {
            self.frame_index = 0;
        }
        self.playing = true;
        self.want_span = false;
        self.settle = None;
        if self.source_index == Some(self.frame_index)
            && (!self.preview_busy || self.span_in_flight)
        {
            if self.span_in_flight {
                self.interrupt_preview();
                self.preview_busy = false;
                self.span_in_flight = false;
            }
            self.play_after = Some(Instant::now() + PLAY_HOLD);
        } else {
            self.play_after = None;
            self.show_film();
        }
    }

    fn stop_play(&mut self) {
        if !self.playing {
            return;
        }
        self.playing = false;
        self.play_after = None;
        self.settle = Some(Instant::now() + Duration::from_millis(150));
    }

    fn rewind_film(&mut self) {
        self.playing = false;
        self.play_after = None;
        self.frame_index = 0;
        self.follow_mark = true;
        self.want_span = false;
        self.want_live = false;
        self.show_film();
        self.settle = Some(Instant::now() + Duration::from_millis(150));
    }

    /// Moves to the next kept frame once the one on screen has been held.
    fn advance_play(&mut self) {
        if !self.playing || self.writing || self.drag != Drag::None {
            return;
        }
        let usable = self.usable();
        if usable == 0 {
            self.playing = false;
            return;
        }
        if (self.preview_busy && !self.span_in_flight)
            || self.source_index != Some(self.frame_index)
        {
            return;
        }
        if !self.play_after.is_some_and(|at| Instant::now() >= at) {
            return;
        }
        if self.frame_index + 1 >= usable {
            self.playing = false;
            self.play_after = None;
            self.settle = Some(Instant::now() + Duration::from_millis(150));
            return;
        }
        self.frame_index += 1;
        self.follow_mark = true;
        self.want_span = false;
        self.want_live = false;
        self.play_after = None;
        self.show_film();
    }

    /// Where the current frame sits in the strip, as a fraction of its width.
    fn strip_mark(&self, image_width: u32) -> Option<f32> {
        let window = self.window.as_ref()?;
        let scale = self.display_scale();
        let (slice_w, _) = slice_size(window, scale).ok()?;
        let overlap = window.overlap_px() * scale;
        let mid = f64::from(self.frame_index) * overlap + f64::from(slice_w) * 0.5;
        let local = mid - self.preview_x0;
        if image_width == 0 || local < 0.0 || local > f64::from(image_width) {
            return None;
        }
        Some((local / f64::from(image_width)) as f32)
    }

    fn send_span(&mut self) {
        if self.window.is_some() {
            self.want_span = true;
        }
    }

    /// True while the strip is waiting for, or still building, the reconstruction.
    fn strip_working(&self) -> bool {
        self.want_span
            || self.want_live
            || self.span_in_flight
            || (self.settle.is_some() && !self.playing)
            || (self.preview_busy && !self.playing && !self.want_film && !self.placing_handles)
    }

    /// The strip shown while placing the window. The height follows the pane.
    fn display_scale(&self) -> f64 {
        let side = self
            .window
            .as_ref()
            .and_then(|window| window.tile_side().ok())
            .unwrap_or(1)
            .max(1);
        let mut scale =
            (f64::from(self.strip_pane_h.max(STRIP_H)) / f64::from(side)).clamp(0.08, 1.0);
        if let Some(window) = &self.window {
            let length = window.strip_length_px(self.usable().max(1)) * scale;
            if length > PREVIEW_MAX_W {
                scale *= PREVIEW_MAX_W / length;
            }
        }
        scale.clamp(0.04, 1.0)
    }

    fn start_autodetect(&mut self) {
        if self.video_path.is_none() || self.usable() < 2 || self.writing {
            return;
        }
        self.playing = false;
        self.play_after = None;
        self.interrupt_preview();
        self.preview_busy = true;
        self.placing_handles = true;
        let generation = self.worker.bump();
        let frame_step = self
            .window
            .as_ref()
            .map(CaptureWindow::frame_step)
            .unwrap_or(DEFAULT_FRAME_STEP);
        let _ = self.worker.tx.send(Request::Suggest {
            generation,
            index: self.frame_index,
            frame_step,
        });
    }

    fn start_detect(&mut self) {
        if self.window.is_none() || self.video_path.is_none() || self.usable() < 2 || self.writing {
            return;
        }
        self.playing = false;
        self.play_after = None;
        self.interrupt_preview();
        self.preview_busy = true;
        let generation = self.worker.bump();
        let Some(window) = self.window.clone() else {
            return;
        };
        let _ = self.worker.tx.send(Request::Measure {
            generation,
            index: self.frame_index,
            window,
        });
    }

    fn dispatch_preview(&mut self) {
        if self.writing {
            return;
        }
        // A reconstruction must not hold the film. A new look replaces it at once.
        // A single-frame decode already in flight can finish, unless the film moved.
        if self.preview_busy && !self.span_in_flight && !self.placing_handles && !self.want_film {
            return;
        }
        let scale = self.display_scale();
        let join_scale = self.join_pixel_scale();
        let Some(window) = self.window.clone() else {
            return;
        };
        if self.video_path.is_none() {
            return;
        }
        let (span, take_span, film_only) = if self.want_span && !self.playing {
            let usable = window.usable_frames(self.sample_count);
            let length = window.strip_length_px(usable) * scale;
            let width = length.round().max(1.0) as u32;
            (Some((0.0, width)), true, false)
        } else if self.want_live && !self.playing {
            (None, false, false)
        } else if self.want_film {
            (None, false, true)
        } else {
            return;
        };
        if take_span {
            self.want_span = false;
            self.want_live = false;
            self.want_film = false;
        } else if film_only {
            self.want_film = false;
        } else {
            self.want_live = false;
        }
        self.preview_busy = true;
        self.span_in_flight = take_span;
        self.placing_handles = false;
        if take_span {
            self.strip_done = 0;
            self.strip_total = window.usable_frames(self.sample_count);
        } else {
            self.strip_done = 0;
            self.strip_total = 0;
        }
        let generation = self.worker.bump();
        let _ = self.worker.tx.send(Request::Look {
            generation,
            index: self.frame_index,
            window,
            span,
            film_only,
            pixel_scale: scale,
            join_scale,
        });
    }

    fn join_pixel_scale(&self) -> f64 {
        let side = self
            .window
            .as_ref()
            .and_then(|window| window.tile_side().ok())
            .unwrap_or(1)
            .max(1);
        let pane = if self.join_focus {
            self.join_pane_h.max(JOIN_H)
        } else {
            JOIN_H
        };
        (f64::from(pane) / f64::from(side)).clamp(0.08, 1.0)
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(reply) = self.worker.rx.try_recv() {
            match reply {
                Reply::Opened {
                    sample_count,
                    width,
                    height,
                    frame,
                } => {
                    self.sample_count = sample_count;
                    self.frame_size = Some((width, height));
                    self.source = Some(frame);
                    self.source_dirty = true;
                    self.source_index = Some(0);
                    self.fit_film = true;
                    if self.window.is_none() {
                        self.window = default_window(width, height);
                    }
                    self.remember_speed();
                    self.preview_one();
                    self.settle = Some(Instant::now() + Duration::from_millis(150));
                }
                Reply::Idle { generation } => {
                    if generation != 0 && generation != self.worker.latest() {
                        ctx.request_repaint();
                        continue;
                    }
                    self.preview_busy = false;
                    self.span_in_flight = false;
                    self.placing_handles = false;
                    self.strip_done = 0;
                    self.strip_total = 0;
                    if self.playing
                        && self.source_index != Some(self.frame_index)
                        && !self.want_live
                        && !self.want_film
                    {
                        self.playing = false;
                        self.play_after = None;
                    }
                    ctx.request_repaint();
                }
                Reply::Advance {
                    generation,
                    advance_px,
                    min_px,
                    max_px,
                    pairs,
                } => {
                    if generation != 0 && generation != self.worker.latest() {
                        ctx.request_repaint();
                        continue;
                    }
                    self.preview_busy = false;
                    self.strip_done = 0;
                    self.strip_total = 0;
                    if let Some(window) = &mut self.window {
                        if window.set_overlap_px(advance_px).is_ok() {
                            self.remember_speed();
                            self.advance_spread = Some((min_px, max_px, pairs));
                            self.status = i18n::fill(
                                i18n::t().capture_detected,
                                &[
                                    ("px", &format!("{advance_px:.1}")),
                                    ("n", &pairs.to_string()),
                                    ("min", &format!("{min_px:.1}")),
                                    ("max", &format!("{max_px:.1}")),
                                ],
                            );
                            self.error.clear();
                            self.preview_one();
                            self.settle = Some(Instant::now() + Duration::from_millis(150));
                        }
                    }
                    ctx.request_repaint();
                }
                Reply::Join {
                    generation,
                    earlier,
                    later,
                    scale,
                } => {
                    if generation != 0 && generation != self.worker.latest() {
                        ctx.request_repaint();
                        continue;
                    }
                    self.join_earlier = Some(earlier);
                    self.join_later = Some(later);
                    self.join_scale = scale;
                    self.join_dirty = true;
                    ctx.request_repaint();
                }
                Reply::Picture {
                    generation,
                    index,
                    source,
                    preview,
                } => {
                    if generation != 0 && generation != self.worker.latest() {
                        ctx.request_repaint();
                        continue;
                    }
                    let waiting_span = self.span_in_flight && preview.is_none();
                    if !waiting_span {
                        self.preview_busy = false;
                        self.span_in_flight = false;
                        self.strip_done = 0;
                        self.strip_total = 0;
                    }
                    if self.source_index != Some(index) {
                        self.source = Some(source);
                        self.source_dirty = true;
                        self.source_index = Some(index);
                    }
                    if let Some((image, x0)) = preview {
                        self.preview = Some(image);
                        self.preview_x0 = x0;
                        self.preview_dirty = true;
                    }
                    if index != self.frame_index {
                        // The scrubber moved while this frame was decoding.
                        self.want_film = true;
                    } else if self.playing {
                        self.play_after = Some(Instant::now() + PLAY_HOLD);
                    }
                    ctx.request_repaint();
                }
                Reply::Strip {
                    generation,
                    image,
                    x0,
                    done,
                    total,
                    finished,
                } => {
                    if generation != 0 && generation != self.worker.latest() {
                        ctx.request_repaint();
                        continue;
                    }
                    self.preview = Some(image);
                    self.preview_x0 = x0;
                    self.preview_dirty = true;
                    self.strip_done = done;
                    self.strip_total = total;
                    if finished {
                        self.preview_busy = false;
                        self.span_in_flight = false;
                        self.strip_done = 0;
                        self.strip_total = 0;
                    }
                    ctx.request_repaint();
                }
                Reply::Failed(message) => {
                    let template = if self.writing {
                        i18n::t().capture_write_failed
                    } else {
                        i18n::t().capture_video_failed
                    };
                    self.writing = false;
                    self.playing = false;
                    self.play_after = None;
                    self.preview_busy = false;
                    self.span_in_flight = false;
                    self.placing_handles = false;
                    self.strip_done = 0;
                    self.strip_total = 0;
                    self.cancel = None;
                    self.error = i18n::fill(template, &[("err", &message)]);
                }
                Reply::DetectFailed {
                    generation,
                    message,
                } => {
                    if generation != 0 && generation != self.worker.latest() {
                        ctx.request_repaint();
                        continue;
                    }
                    self.preview_busy = false;
                    self.strip_done = 0;
                    self.strip_total = 0;
                    self.error = i18n::fill(i18n::t().capture_detect_failed, &[("err", &message)]);
                    ctx.request_repaint();
                }
                Reply::Suggested {
                    generation,
                    found,
                    frame_step,
                } => {
                    self.preview_busy = false;
                    self.placing_handles = false;
                    self.strip_done = 0;
                    self.strip_total = 0;
                    if generation != 0 && generation != self.worker.latest() {
                        ctx.request_repaint();
                        continue;
                    }
                    match CaptureWindow::try_new(
                        found.origin,
                        found.travel,
                        found.width,
                        found.overlap_px,
                        frame_step,
                    ) {
                        Ok(window) => {
                            self.window = Some(window);
                            self.remember_speed();
                            self.status = i18n::t().capture_autodetected.into();
                            self.error.clear();
                            self.follow_mark = true;
                            self.start_detect();
                        }
                        Err(err) => {
                            self.error = i18n::fill(
                                i18n::t().capture_autodetect_failed,
                                &[("err", &err.to_string())],
                            );
                        }
                    }
                    ctx.request_repaint();
                }
                Reply::SuggestFailed {
                    generation,
                    message,
                } => {
                    if generation != 0 && generation != self.worker.latest() {
                        ctx.request_repaint();
                        continue;
                    }
                    self.preview_busy = false;
                    self.placing_handles = false;
                    self.strip_done = 0;
                    self.strip_total = 0;
                    self.error =
                        i18n::fill(i18n::t().capture_autodetect_failed, &[("err", &message)]);
                    ctx.request_repaint();
                }
                Reply::Codec(codec) => {
                    self.writing = false;
                    self.error = i18n::fill(i18n::t().capture_codec, &[("codec", &codec)]);
                }
                Reply::Progress { done, total } => {
                    self.progress = Some((done, total));
                    ctx.request_repaint();
                }
                Reply::Cancelled => {
                    self.writing = false;
                    self.cancel = None;
                    self.status = i18n::t().capture_cancelled.into();
                }
                Reply::Wrote {
                    bookimage,
                    tile_px,
                    tile_count,
                } => self.finish_write(bookimage, tile_px, tile_count),
            }
        }
    }

    fn finish_write(&mut self, bookimage: PathBuf, tile_px: u32, tile_count: u32) {
        self.writing = false;
        self.cancel = None;
        let Some((_, scale)) = self.selected_scale() else {
            self.error = i18n::t().capture_no_instrument.into();
            return;
        };
        let title = bookimage
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("book")
            .to_string();
        let instrument = self
            .instrument
            .and_then(|index| self.instruments.get(index))
            .map(|(name, _)| name.clone())
            .unwrap_or_default();
        let mut book = Book::new(scale.clone(), title);
        book.meta_mut().instrument_name = instrument;
        let book_path = bookimage.with_extension("book");
        match aprint_formats::write_book(&book).and_then(|xml| {
            std::fs::write(&book_path, xml).map_err(aprint_formats::FormatError::from)
        }) {
            Ok(()) => {
                if let (Some(window), Some(video)) = (self.window.clone(), self.video_path.clone())
                {
                    let mapping = CaptureMapping {
                        window,
                        video,
                        instrument: book.meta().instrument_name.clone(),
                    };
                    let _ = write_mapping(&mapping_path(&bookimage), &mapping);
                }
                self.status = i18n::fill(
                    i18n::t().capture_wrote,
                    &[("name", &bookimage.display().to_string())],
                );
                self.error.clear();
                self.result = Some(CaptureResult {
                    book_path,
                    bookimage,
                    tile_px,
                    tile_count,
                });
            }
            Err(err) => {
                self.error =
                    i18n::fill(i18n::t().capture_write_failed, &[("err", &err.to_string())]);
            }
        }
    }

    fn upload(&mut self, ctx: &egui::Context) {
        if self.source_dirty {
            self.source_dirty = false;
            if let Some(tile) = &self.source {
                if let Some(image) = color_image(tile) {
                    self.source_tex = Some(ctx.load_texture(
                        "capture-frame",
                        image,
                        egui::TextureOptions::NEAREST,
                    ));
                }
            }
        }
        if self.preview_dirty {
            self.preview_dirty = false;
            if let Some(tile) = &self.preview {
                if let Some(image) = color_image(tile) {
                    self.preview_tex = Some(ctx.load_texture(
                        "capture-strip",
                        image,
                        egui::TextureOptions::NEAREST,
                    ));
                }
            }
        }
        if self.join_dirty {
            self.join_dirty = false;
            if let Some(tile) = &self.join_earlier {
                if let Some(image) = color_image(tile) {
                    self.join_earlier_tex = Some(ctx.load_texture(
                        "capture-join-earlier",
                        image,
                        egui::TextureOptions::NEAREST,
                    ));
                }
            }
            if let Some(tile) = &self.join_later {
                if let Some(image) = color_image(tile) {
                    self.join_later_tex = Some(ctx.load_texture(
                        "capture-join-later",
                        image,
                        egui::TextureOptions::NEAREST,
                    ));
                }
            }
        }
    }

    fn usable(&self) -> u32 {
        self.window
            .as_ref()
            .map(|window| window.usable_frames(self.sample_count))
            .unwrap_or(0)
    }

    fn selected_scale(&self) -> Option<(String, &Scale)> {
        self.instrument
            .and_then(|index| self.instruments.get(index))
            .map(|(name, scale)| (name.clone(), scale))
    }

    fn status_line(&self) -> Option<String> {
        let window = self.window.as_ref()?;
        let side = window.tile_side().ok()?;
        let (_, scale) = self.selected_scale()?;
        let mm = window.mm_per_px(scale).ok()?;
        let frames = self.usable();
        let length = window.strip_length_px(frames) * mm;
        Some(i18n::fill(
            i18n::t().capture_status,
            &[
                ("px", &side.to_string()),
                ("mm", &format!("{mm:.3}")),
                ("length", &format!("{length:.1}")),
            ],
        ))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HandleKind {
    Origin,
    Travel,
    Width,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Drag {
    None,
    Handle(HandleKind),
    Pan,
}

struct FilmView {
    origin_x: f64,
    origin_y: f64,
    zoom: f64,
}

impl Default for FilmView {
    fn default() -> Self {
        Self {
            origin_x: 0.0,
            origin_y: 0.0,
            zoom: 1.0,
        }
    }
}

impl FilmView {
    fn fit(&mut self, rect: egui::Rect, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        let zoom = (f64::from(rect.width()) / f64::from(width))
            .min(f64::from(rect.height()) / f64::from(height))
            .max(0.05);
        self.zoom = zoom;
        self.origin_x = (f64::from(width) - f64::from(rect.width()) / zoom) / 2.0;
        self.origin_y = (f64::from(height) - f64::from(rect.height()) / zoom) / 2.0;
    }

    fn to_screen(&self, rect: egui::Rect, point: SourcePx) -> egui::Pos2 {
        rect.min
            + egui::vec2(
                ((point.x - self.origin_x) * self.zoom) as f32,
                ((point.y - self.origin_y) * self.zoom) as f32,
            )
    }

    fn to_image(&self, rect: egui::Rect, pos: egui::Pos2) -> SourcePx {
        let zoom = self.zoom.max(1e-6);
        SourcePx {
            x: self.origin_x + f64::from(pos.x - rect.min.x) / zoom,
            y: self.origin_y + f64::from(pos.y - rect.min.y) / zoom,
        }
    }

    fn image_rect(&self, rect: egui::Rect, width: u32, height: u32) -> egui::Rect {
        let min = self.to_screen(rect, SourcePx { x: 0.0, y: 0.0 });
        let max = self.to_screen(
            rect,
            SourcePx {
                x: f64::from(width),
                y: f64::from(height),
            },
        );
        egui::Rect::from_min_max(min, max)
    }
}

/// How far each kept frame advances, against the length of the capture window.
#[derive(Clone, Copy, Debug, PartialEq)]
struct AdvanceFit {
    travel_px: f64,
    advance_px: f64,
    shared_px: f64,
}

impl AdvanceFit {
    fn from_window(window: &CaptureWindow) -> Self {
        let travel_px = window.travel_len();
        let advance_px = window.overlap_px();
        Self {
            travel_px,
            advance_px,
            shared_px: travel_px - advance_px,
        }
    }

    /// True when consecutive frames do not cover a common strip of carton.
    fn has_gap(self) -> bool {
        self.advance_px + f64::EPSILON >= self.travel_px
    }
}

fn default_window(width: u32, height: u32) -> Option<CaptureWindow> {
    let width = f64::from(width);
    let height = f64::from(height);
    let origin = SourcePx {
        x: width * 0.15,
        y: height * 0.2,
    };
    let travel = SourcePx {
        x: width * 0.55,
        y: height * 0.2,
    };
    let across = SourcePx {
        x: origin.x,
        y: height * 0.8,
    };
    CaptureWindow::try_new(
        origin,
        travel,
        across,
        DEFAULT_OVERLAP_PX,
        DEFAULT_FRAME_STEP,
    )
    .ok()
}

fn rotate(vector: egui::Vec2, radians: f32) -> egui::Vec2 {
    let (sin, cos) = radians.sin_cos();
    egui::vec2(
        vector.x * cos - vector.y * sin,
        vector.x * sin + vector.y * cos,
    )
}

fn color_image(tile: &BookTile) -> Option<egui::ColorImage> {
    let pixels = tile.width as usize * tile.height as usize * 4;
    if tile.rgba.len() != pixels || tile.width == 0 || tile.height == 0 {
        return None;
    }
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [tile.width as usize, tile.height as usize],
        &tile.rgba,
    ))
}

fn visible_tiles(
    view: ViewTransform,
    size: egui::Vec2,
    width_mm: f64,
    tile_count: u32,
) -> (u32, u32) {
    let (x0, _) = view.screen_to_mm(0.0, 0.0);
    let (x1, _) = view.screen_to_mm(f64::from(size.x), 0.0);
    let left = x0.min(x1);
    let right = x0.max(x1);
    let start = (left / width_mm).floor().max(0.0) as u32;
    let end = (right / width_mm).ceil().max(0.0) as u32;
    (
        start.min(tile_count),
        end.min(tile_count).max(start.min(tile_count)),
    )
}

fn mm_rect(view: ViewTransform, origin: egui::Pos2, x: f64, y: f64, w: f64, h: f64) -> egui::Rect {
    let (x0, y0) = view.mm_to_screen(x, y);
    let (x1, y1) = view.mm_to_screen(x + w, y + h);
    egui::Rect::from_min_max(
        origin + egui::vec2(x0 as f32, y0 as f32),
        origin + egui::vec2(x1 as f32, y1 as f32),
    )
}

enum Request {
    Open(PathBuf),
    Look {
        generation: u64,
        index: u32,
        window: CaptureWindow,
        span: Option<(f64, u32)>,
        /// Decode the frame and leave the strip unchanged.
        film_only: bool,
        pixel_scale: f64,
        join_scale: f64,
    },
    Measure {
        generation: u64,
        index: u32,
        window: CaptureWindow,
    },
    Suggest {
        generation: u64,
        index: u32,
        frame_step: u32,
    },
    Write {
        window: CaptureWindow,
        video: PathBuf,
        bookimage: PathBuf,
        pixel_scale: f64,
        cancel: Arc<AtomicBool>,
    },
}

enum Reply {
    Opened {
        sample_count: u32,
        width: u32,
        height: u32,
        frame: BookTile,
    },
    Picture {
        generation: u64,
        index: u32,
        source: BookTile,
        preview: Option<(BookTile, f64)>,
    },
    /// A partial or finished reconstruction of the strip.
    Strip {
        generation: u64,
        image: BookTile,
        x0: f64,
        done: u32,
        total: u32,
        finished: bool,
    },
    Advance {
        generation: u64,
        advance_px: f64,
        min_px: f64,
        max_px: f64,
        pairs: u32,
    },
    Join {
        generation: u64,
        earlier: BookTile,
        later: BookTile,
        scale: f64,
    },
    DetectFailed {
        generation: u64,
        message: String,
    },
    Suggested {
        generation: u64,
        found: SuggestedWindow,
        frame_step: u32,
    },
    SuggestFailed {
        generation: u64,
        message: String,
    },
    Idle {
        generation: u64,
    },
    Failed(String),
    Codec(String),
    Progress {
        done: u32,
        total: u32,
    },
    Cancelled,
    Wrote {
        bookimage: PathBuf,
        tile_px: u32,
        tile_count: u32,
    },
}

struct Worker {
    tx: Sender<Request>,
    rx: Receiver<Reply>,
    latest: Arc<AtomicU64>,
}

impl Worker {
    fn spawn() -> Self {
        let (tx, request_rx) = mpsc::channel();
        let (reply_tx, rx) = mpsc::channel();
        let latest = Arc::new(AtomicU64::new(0));
        let shared = Arc::clone(&latest);
        std::thread::Builder::new()
            .name("bookimage".into())
            .spawn(move || worker_loop(request_rx, reply_tx, shared))
            .ok();
        Self { tx, rx, latest }
    }

    fn bump(&self) -> u64 {
        self.latest.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn latest(&self) -> u64 {
        self.latest.load(Ordering::Relaxed)
    }
}

fn worker_loop(rx: Receiver<Request>, tx: Sender<Reply>, latest: Arc<AtomicU64>) {
    let mut video: Option<aprint_frames::Video> = None;
    let mut video_path: Option<PathBuf> = None;
    while let Ok(request) = rx.recv() {
        match request {
            Request::Open(path) => match aprint_frames::Video::open(&path) {
                Ok(mut opened) => {
                    let sample_count = opened.sample_count();
                    let width = opened.width();
                    let height = opened.height();
                    match opened.decode(0) {
                        Ok(frame) => {
                            let frame = fit_film_texture(BookTile {
                                width: frame.width,
                                height: frame.height,
                                rgba: frame.rgba,
                            });
                            video = Some(opened);
                            video_path = Some(path);
                            let _ = tx.send(Reply::Opened {
                                sample_count,
                                width,
                                height,
                                frame,
                            });
                        }
                        Err(err) => {
                            video = None;
                            video_path = None;
                            let _ = tx.send(Reply::Failed(err.to_string()));
                        }
                    }
                }
                Err(err) => {
                    video = None;
                    video_path = None;
                    if let Some(codec) = err.unsupported_codec() {
                        let _ = tx.send(Reply::Codec(codec.to_string()));
                    } else {
                        let _ = tx.send(Reply::Failed(err.to_string()));
                    }
                }
            },
            Request::Look {
                generation,
                index,
                window,
                span,
                film_only,
                pixel_scale,
                join_scale,
            } => {
                if generation != latest.load(Ordering::Relaxed) {
                    let _ = tx.send(Reply::Idle { generation });
                    continue;
                }
                let Some(video) = video.as_mut() else {
                    let _ = tx.send(Reply::Idle { generation });
                    continue;
                };
                let step = window.frame_step();
                let sample = index.saturating_mul(step);
                if sample >= video.sample_count() {
                    let _ = tx.send(Reply::Idle { generation });
                    continue;
                }
                let stale = || generation != latest.load(Ordering::Relaxed);
                let frame = match video.decode_if(sample, stale) {
                    Ok(Some(frame)) => frame,
                    Ok(None) => {
                        let _ = tx.send(Reply::Idle { generation });
                        continue;
                    }
                    Err(_) => {
                        let _ = tx.send(Reply::Idle { generation });
                        continue;
                    }
                };
                let full = BookTile {
                    width: frame.width,
                    height: frame.height,
                    rgba: frame.rgba,
                };
                let stale = generation != latest.load(Ordering::Relaxed);
                let preview = if film_only || stale || span.is_some() {
                    None
                } else {
                    preview_of(PreviewQuery {
                        window: &window,
                        index,
                        current: &full,
                        scale: pixel_scale,
                        latest: &latest,
                        generation,
                    })
                };
                let join = if stale {
                    None
                } else {
                    join_pair(
                        video, &window, index, &full, join_scale, &latest, generation,
                    )
                };
                let _ = tx.send(Reply::Picture {
                    generation,
                    index,
                    source: fit_film_texture(full.clone()),
                    preview,
                });
                if let Some((earlier, later, scale)) = join {
                    let _ = tx.send(Reply::Join {
                        generation,
                        earlier,
                        later,
                        scale,
                    });
                }
                if let Some((x0, width)) = span {
                    let built = !film_only
                        && !stale
                        && progressive_span(
                            video,
                            &tx,
                            ProgressiveSpan {
                                window: &window,
                                index,
                                current: &full,
                                x0,
                                width,
                                scale: pixel_scale,
                                latest: &latest,
                                generation,
                            },
                        );
                    if !built {
                        let _ = tx.send(Reply::Idle { generation });
                    }
                }
            }
            Request::Measure {
                generation,
                index,
                window,
            } => {
                if generation != latest.load(Ordering::Relaxed) {
                    let _ = tx.send(Reply::Idle { generation });
                    continue;
                }
                let Some(video) = video.as_mut() else {
                    let _ = tx.send(Reply::Idle { generation });
                    continue;
                };
                match measure_film(video, &window, index, &latest, generation) {
                    Ok(found) => {
                        let _ = tx.send(Reply::Advance {
                            generation,
                            advance_px: found.median,
                            min_px: found.min,
                            max_px: found.max,
                            pairs: found.pairs,
                        });
                    }
                    Err(_) if generation != latest.load(Ordering::Relaxed) => {
                        let _ = tx.send(Reply::Idle { generation });
                    }
                    Err(message) => {
                        let _ = tx.send(Reply::DetectFailed {
                            generation,
                            message,
                        });
                    }
                }
            }
            Request::Suggest {
                generation,
                index,
                frame_step,
            } => {
                if generation != latest.load(Ordering::Relaxed) {
                    let _ = tx.send(Reply::Idle { generation });
                    continue;
                }
                let Some(video) = video.as_mut() else {
                    let _ = tx.send(Reply::Idle { generation });
                    continue;
                };
                match suggest_pair(video, index, frame_step) {
                    Ok(found) => {
                        let _ = tx.send(Reply::Suggested {
                            generation,
                            found,
                            frame_step,
                        });
                    }
                    Err(message) => {
                        let _ = tx.send(Reply::SuggestFailed {
                            generation,
                            message,
                        });
                    }
                }
            }
            Request::Write {
                window,
                video: path,
                bookimage,
                pixel_scale,
                cancel,
            } => {
                if video_path.as_deref() != Some(path.as_path()) {
                    match aprint_frames::Video::open(&path) {
                        Ok(opened) => {
                            video = Some(opened);
                            video_path = Some(path);
                        }
                        Err(err) => {
                            let _ = tx.send(Reply::Failed(err.to_string()));
                            continue;
                        }
                    }
                }
                let Some(video) = video.as_mut() else {
                    let _ = tx.send(Reply::Failed("the video is not open".into()));
                    continue;
                };
                match write_strip(video, &window, &bookimage, pixel_scale, &cancel, &tx) {
                    Ok((tile_px, tile_count)) => {
                        let _ = tx.send(Reply::Wrote {
                            bookimage,
                            tile_px,
                            tile_count,
                        });
                    }
                    Err(WriteEnd::Cancelled) => {
                        let _ = tx.send(Reply::Cancelled);
                    }
                    Err(WriteEnd::Failed(message)) => {
                        let _ = tx.send(Reply::Failed(message));
                    }
                }
            }
        }
    }
}

fn suggest_pair(
    video: &mut aprint_frames::Video,
    index: u32,
    frame_step: u32,
) -> Result<SuggestedWindow, String> {
    let usable = if video.sample_count() == 0 {
        0
    } else {
        video
            .sample_count()
            .saturating_sub(1)
            .checked_div(frame_step)
            .map(|steps| steps + 1)
            .unwrap_or(0)
    };
    if usable < 2 {
        return Err("the film has only one kept frame".into());
    }
    let (earlier_i, later_i) = if index + 1 < usable {
        (index, index + 1)
    } else {
        (index.saturating_sub(1), index)
    };
    let earlier = decode_tile(video, earlier_i.saturating_mul(frame_step))?;
    let later = decode_tile(video, later_i.saturating_mul(frame_step))?;
    suggest_window(&earlier, &later).map_err(|err| err.to_string())
}

struct AdvanceMeasure {
    median: f64,
    min: f64,
    max: f64,
    pairs: u32,
}

fn measure_film(
    video: &mut aprint_frames::Video,
    window: &CaptureWindow,
    index: u32,
    latest: &AtomicU64,
    generation: u64,
) -> Result<AdvanceMeasure, String> {
    let usable = window.usable_frames(video.sample_count());
    if usable < 2 {
        return Err("the film has only one kept frame".into());
    }
    let step = window.frame_step();
    let mut values = Vec::new();
    let mut last_err = "the two frames do not share a clear advance".to_string();
    for start in pair_starts(usable, index) {
        if generation != latest.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let earlier = decode_tile_if(video, start.saturating_mul(step), latest, generation)?;
        let later = decode_tile_if(
            video,
            start.saturating_add(1).saturating_mul(step),
            latest,
            generation,
        )?;
        match measure_advance(&earlier, &later, window) {
            Ok(guess) => {
                let refined = refine_advance(&earlier, &later, window, guess).unwrap_or(guess);
                values.push(refined);
            }
            Err(err) => last_err = err.to_string(),
        }
    }
    let pairs = values.len() as u32;
    let Some((median, min, max)) = median_advance(&mut values) else {
        return Err(last_err);
    };
    Ok(AdvanceMeasure {
        median,
        min,
        max,
        pairs,
    })
}

fn join_pair(
    video: &mut aprint_frames::Video,
    window: &CaptureWindow,
    index: u32,
    current: &BookTile,
    join_scale: f64,
    latest: &AtomicU64,
    generation: u64,
) -> Option<(BookTile, BookTile, f64)> {
    let usable = window.usable_frames(video.sample_count());
    if usable < 2 || !(join_scale.is_finite() && join_scale > 0.0) {
        return None;
    }
    let step = window.frame_step();
    let (earlier, later) = if index + 1 < usable {
        let later = decode_tile_if(
            video,
            index.saturating_add(1).saturating_mul(step),
            latest,
            generation,
        )
        .ok()?;
        (current.clone(), later)
    } else {
        let earlier = decode_tile_if(
            video,
            index.saturating_sub(1).saturating_mul(step),
            latest,
            generation,
        )
        .ok()?;
        (earlier, current.clone())
    };
    if generation != latest.load(Ordering::Relaxed) {
        return None;
    }
    let earlier = warp_frame(&earlier, window, join_scale).ok()?;
    let later = warp_frame(&later, window, join_scale).ok()?;
    Some((earlier, later, join_scale))
}

fn decode_tile_if(
    video: &mut aprint_frames::Video,
    sample: u32,
    latest: &AtomicU64,
    generation: u64,
) -> Result<BookTile, String> {
    let stale = || generation != latest.load(Ordering::Relaxed);
    match video.decode_if(sample, stale) {
        Ok(Some(frame)) => Ok(BookTile {
            width: frame.width,
            height: frame.height,
            rgba: frame.rgba,
        }),
        Ok(None) => Err("cancelled".into()),
        Err(err) => Err(err.to_string()),
    }
}

fn pair_starts(usable: u32, index: u32) -> Vec<u32> {
    if usable < 2 {
        return Vec::new();
    }
    let last = usable - 2;
    let current = index.min(last);
    let mut starts = Vec::new();
    for candidate in [current, 0, last, usable / 2, usable / 4, (usable * 3) / 4] {
        let candidate = candidate.min(last);
        if !starts.contains(&candidate) {
            starts.push(candidate);
        }
        if starts.len() == 5 {
            break;
        }
    }
    starts
}

fn luma_source(source: &BookTile, frame_w: u32, frame_h: u32, x: f64, y: f64) -> Option<f64> {
    if frame_w == 0 || frame_h == 0 {
        return None;
    }
    let sx = (x * f64::from(source.width) / f64::from(frame_w)).floor() as i32;
    let sy = (y * f64::from(source.height) / f64::from(frame_h)).floor() as i32;
    if sx < 0 || sy < 0 || sx >= source.width as i32 || sy >= source.height as i32 {
        return None;
    }
    let i = (sy as usize * source.width as usize + sx as usize) * 4;
    if source.rgba.len() < i + 3 {
        return None;
    }
    Some(
        0.299 * f64::from(source.rgba[i])
            + 0.587 * f64::from(source.rgba[i + 1])
            + 0.114 * f64::from(source.rgba[i + 2]),
    )
}

/// First and last rows inside the capture window that look like holes, not wood.
fn hole_rows_in(
    window: &CaptureWindow,
    source: &BookTile,
    frame_w: u32,
    frame_h: u32,
) -> Option<(SourcePx, SourcePx)> {
    if frame_w == 0 || frame_h == 0 || source.width == 0 || source.height == 0 {
        return None;
    }
    let corners = window.rectangle();
    let along = (corners[1].x - corners[0].x, corners[1].y - corners[0].y);
    let across = (corners[3].x - corners[0].x, corners[3].y - corners[0].y);
    let across_len = (across.0 * across.0 + across.1 * across.1).sqrt();
    let along_len = (along.0 * along.0 + along.1 * along.1).sqrt();
    if across_len < 8.0 || along_len < 8.0 {
        return None;
    }
    let steps = across_len.round().max(8.0) as usize;
    let samples = ((along_len / 4.0).round() as usize).clamp(24, 80);
    let mut rows = Vec::new();
    for step in 0..steps {
        let v = (step as f64 + 0.5) / steps as f64;
        let mut lumas = Vec::with_capacity(samples);
        for sample in 0..samples {
            let u = (sample as f64 + 0.5) / samples as f64;
            let x = corners[0].x + along.0 * u + across.0 * v;
            let y = corners[0].y + along.1 * u + across.1 * v;
            if let Some(luma) = luma_source(source, frame_w, frame_h, x, y) {
                lumas.push(luma);
            }
        }
        if lumas.len() < 8 {
            continue;
        }
        let mut ordered = lumas.clone();
        ordered.sort_by(|left, right| left.total_cmp(right));
        let median = ordered[ordered.len() / 2];
        let dark = lumas.iter().filter(|luma| **luma < median - 35.0).count();
        let share = dark as f64 / lumas.len() as f64;
        if dark >= 2 && share < 0.55 {
            rows.push(v);
        }
    }
    let first = *rows.first()?;
    let last = *rows.last()?;
    if last - first < 0.08 {
        return None;
    }
    Some((
        SourcePx {
            x: corners[0].x + across.0 * first,
            y: corners[0].y + across.1 * first,
        },
        SourcePx {
            x: corners[0].x + across.0 * last,
            y: corners[0].y + across.1 * last,
        },
    ))
}

/// Moves origin and width so two hole rows land on the first and last tracks.
fn fit_handles_to_rows(
    origin: SourcePx,
    travel: SourcePx,
    width: SourcePx,
    first: SourcePx,
    last: SourcePx,
    first_frac: f64,
    last_frac: f64,
) -> Option<(SourcePx, SourcePx, SourcePx)> {
    if !(first_frac.is_finite() && last_frac.is_finite() && last_frac - first_frac > 0.05) {
        return None;
    }
    let across = (width.x - origin.x, width.y - origin.y);
    let len = (across.0 * across.0 + across.1 * across.1).sqrt();
    if len < 4.0 {
        return None;
    }
    let unit = (across.0 / len, across.1 / len);
    let mut s0 = (first.x - origin.x) * unit.0 + (first.y - origin.y) * unit.1;
    let mut s1 = (last.x - origin.x) * unit.0 + (last.y - origin.y) * unit.1;
    if s0 > s1 {
        std::mem::swap(&mut s0, &mut s1);
    }
    if s1 - s0 < 4.0 {
        return None;
    }
    let new_len = (s1 - s0) / (last_frac - first_frac);
    if !(new_len.is_finite() && new_len >= 4.0) {
        return None;
    }
    let shift = s0 - first_frac * new_len;
    let delta = SourcePx {
        x: unit.0 * shift,
        y: unit.1 * shift,
    };
    let origin = SourcePx {
        x: origin.x + delta.x,
        y: origin.y + delta.y,
    };
    let travel = SourcePx {
        x: travel.x + delta.x,
        y: travel.y + delta.y,
    };
    let width = SourcePx {
        x: origin.x + unit.0 * new_len,
        y: origin.y + unit.1 * new_len,
    };
    Some((origin, travel, width))
}

/// Texture coordinates of the shared band: earlier's trailing edge over later's leading edge.
fn shared_band(
    earlier_w: f32,
    later_w: f32,
    advance: f32,
) -> Option<(egui::Rect, egui::Rect, f32)> {
    if !(earlier_w.is_finite() && later_w.is_finite() && advance.is_finite()) {
        return None;
    }
    let shared = (earlier_w - advance).min(later_w).max(0.0);
    if shared < 2.0 {
        return None;
    }
    let earlier_uv = egui::Rect::from_min_max(
        egui::pos2(advance / earlier_w, 0.0),
        egui::pos2((advance + shared) / earlier_w, 1.0),
    );
    let later_uv =
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(shared / later_w, 1.0));
    Some((earlier_uv, later_uv, shared))
}

fn overlap_after_step(old_step: u32, new_step: u32, overlap: f64, speed: Option<f64>) -> f64 {
    if new_step == old_step {
        return overlap;
    }
    match speed {
        Some(speed) if speed.is_finite() && speed > 0.0 => {
            (speed * f64::from(new_step.max(1))).max(0.1)
        }
        _ => overlap,
    }
}

fn decode_tile(video: &mut aprint_frames::Video, sample: u32) -> Result<BookTile, String> {
    let frame = video.decode(sample).map_err(|err| err.to_string())?;
    Ok(BookTile {
        width: frame.width,
        height: frame.height,
        rgba: frame.rgba,
    })
}

struct PreviewQuery<'a> {
    window: &'a CaptureWindow,
    index: u32,
    current: &'a BookTile,
    scale: f64,
    latest: &'a AtomicU64,
    generation: u64,
}

fn preview_of(query: PreviewQuery<'_>) -> Option<(BookTile, f64)> {
    let PreviewQuery {
        window,
        index,
        current,
        scale,
        latest,
        generation,
    } = query;
    if generation != latest.load(Ordering::Relaxed) {
        return None;
    }
    let x0 = f64::from(index) * window.overlap_px() * scale;
    let width = slice_size(window, scale).ok()?.0;
    stitch_span(&[(index, current)], window, scale, x0, width)
        .ok()
        .map(|image| (image, x0))
}

struct ProgressiveSpan<'a> {
    window: &'a CaptureWindow,
    index: u32,
    current: &'a BookTile,
    x0: f64,
    width: u32,
    scale: f64,
    latest: &'a AtomicU64,
    generation: u64,
}

/// Lays kept frames on the strip one by one, and sends the picture as it grows.
/// Returns false when the reconstruction was abandoned or could not start.
fn progressive_span(
    video: &mut aprint_frames::Video,
    tx: &Sender<Reply>,
    query: ProgressiveSpan<'_>,
) -> bool {
    let ProgressiveSpan {
        window,
        index,
        current,
        x0,
        width,
        scale,
        latest,
        generation,
    } = query;
    let stale = || generation != latest.load(Ordering::Relaxed);
    if stale() {
        return false;
    }
    let usable = window.usable_frames(video.sample_count());
    if usable == 0 {
        return false;
    }
    let Ok(slice_w) = slice_size(window, scale).map(|size| size.0) else {
        return false;
    };
    let Ok(mut builder) = SpanBuilder::new(window, scale, x0, width) else {
        return false;
    };
    let step = window.frame_step();
    let overlap = window.overlap_px() * scale;
    let mut last_sent = Instant::now();
    let mut laid = 0u32;
    let mut sent_done = 0u32;
    for frame_index in 0..usable {
        if stale() {
            return false;
        }
        let start = f64::from(frame_index) * overlap;
        let end = start + f64::from(slice_w);
        if end <= x0 || start >= x0 + f64::from(width) {
            continue;
        }
        let tile = if frame_index == index {
            current.clone()
        } else {
            let sample = frame_index.saturating_mul(step);
            let Ok(Some(frame)) = video.decode_if(sample, stale) else {
                return false;
            };
            BookTile {
                width: frame.width,
                height: frame.height,
                rgba: frame.rgba,
            }
        };
        if builder.push(frame_index, &tile).is_err() {
            return false;
        }
        laid += 1;
        let finished = frame_index + 1 == usable;
        if finished || laid == 1 || last_sent.elapsed() >= Duration::from_millis(80) {
            let _ = tx.send(Reply::Strip {
                generation,
                image: builder.picture(),
                x0,
                done: frame_index + 1,
                total: usable,
                finished,
            });
            last_sent = Instant::now();
            sent_done = frame_index + 1;
        }
    }
    if laid == 0 {
        return false;
    }
    if sent_done < usable {
        let _ = tx.send(Reply::Strip {
            generation,
            image: builder.picture(),
            x0,
            done: usable,
            total: usable,
            finished: true,
        });
    }
    true
}

/// The film on screen. Handles stay in source pixels; the texture is only for looking.
fn fit_film_texture(tile: BookTile) -> BookTile {
    const MAX_EDGE: u32 = 1920;
    let long = tile.width.max(tile.height);
    if long <= MAX_EDGE || tile.width == 0 || tile.height == 0 {
        return tile;
    }
    let scale = f64::from(MAX_EDGE) / f64::from(long);
    let width = (f64::from(tile.width) * scale).round().max(1.0) as u32;
    let height = (f64::from(tile.height) * scale).round().max(1.0) as u32;
    let mut rgba = vec![0u8; width as usize * height as usize * 4];
    for y in 0..height {
        let sy = (f64::from(y) + 0.5) / scale;
        let iy = (sy.floor() as u32).min(tile.height - 1) as usize;
        for x in 0..width {
            let sx = (f64::from(x) + 0.5) / scale;
            let ix = (sx.floor() as u32).min(tile.width - 1) as usize;
            let src = (iy * tile.width as usize + ix) * 4;
            let dest = (y as usize * width as usize + x as usize) * 4;
            rgba[dest..dest + 4].copy_from_slice(&tile.rgba[src..src + 4]);
        }
    }
    BookTile {
        width,
        height,
        rgba,
    }
}

enum WriteEnd {
    Cancelled,
    Failed(String),
}

fn write_strip(
    video: &mut aprint_frames::Video,
    window: &CaptureWindow,
    bookimage: &Path,
    pixel_scale: f64,
    cancel: &AtomicBool,
    tx: &Sender<Reply>,
) -> Result<(u32, u32), WriteEnd> {
    let usable = window.usable_frames(video.sample_count());
    let mut builder = StripBuilder::new(window, pixel_scale, usable)
        .map_err(|err| WriteEnd::Failed(err.to_string()))?;
    let tile_px = builder.tile_side();
    let tile_count = builder.tile_count();
    let mut writer = aprint_formats::BookImageWriter::create(bookimage)
        .map_err(|err| WriteEnd::Failed(err.to_string()))?;
    let step = window.frame_step();
    for index in 0..usable {
        if cancel.load(Ordering::Relaxed) {
            return Err(WriteEnd::Cancelled);
        }
        let sample = index.saturating_mul(step);
        let frame = video
            .decode(sample)
            .map_err(|err| WriteEnd::Failed(err.to_string()))?;
        let tile = BookTile {
            width: frame.width,
            height: frame.height,
            rgba: frame.rgba,
        };
        let done = builder
            .push(index, &tile)
            .map_err(|err| WriteEnd::Failed(err.to_string()))?;
        for tile in done {
            writer
                .push_tile(&tile)
                .map_err(|err| WriteEnd::Failed(err.to_string()))?;
        }
        let _ = tx.send(Reply::Progress {
            done: index + 1,
            total: usable,
        });
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(WriteEnd::Cancelled);
    }
    for tile in builder
        .finish()
        .map_err(|err| WriteEnd::Failed(err.to_string()))?
    {
        writer
            .push_tile(&tile)
            .map_err(|err| WriteEnd::Failed(err.to_string()))?;
    }
    writer
        .finish()
        .map_err(|err| WriteEnd::Failed(err.to_string()))?;
    Ok((tile_px, tile_count))
}

impl Drop for CaptureApp {
    fn drop(&mut self) {
        if let Some(cancel) = &self.cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        default_window, fit_handles_to_rows, hole_rows_in, overlap_after_step, pair_starts,
        shared_band, AdvanceFit,
    };
    use aprint_formats::BookTile;
    use aprint_kernel::{CaptureWindow, SourcePx, DEFAULT_FRAME_STEP, DEFAULT_OVERLAP_PX};

    #[test]
    fn a_full_strip_is_every_kept_frame() {
        let window = default_window(640, 480).expect("window");
        let length = window.strip_length_px(147);
        assert!(length > window.travel_len());
        assert!((length - (146.0 * window.overlap_px() + window.travel_len())).abs() < 1e-6);
    }

    #[test]
    fn a_short_advance_shares_the_rest_of_the_window() {
        let window = default_window(640, 480).expect("window");
        let fit = AdvanceFit::from_window(&window);
        assert!(fit.advance_px < fit.travel_px);
        assert!((fit.shared_px - (fit.travel_px - fit.advance_px)).abs() < 1e-9);
        assert!(!fit.has_gap());
    }

    #[test]
    fn an_advance_as_long_as_the_window_leaves_a_gap() {
        let mut window = default_window(640, 480).expect("window");
        window
            .set_overlap_px(window.travel_len())
            .expect("overlap at the window length");
        let fit = AdvanceFit::from_window(&window);
        assert!(fit.has_gap());
        assert!(fit.shared_px.abs() < 1e-9);
    }

    #[test]
    fn a_frame_step_change_keeps_the_carton_speed() {
        let overlap = overlap_after_step(5, 10, 52.0, Some(10.4));
        assert!((overlap - 104.0).abs() < 1e-9);
    }

    #[test]
    fn the_join_shows_only_the_shared_band() {
        let (earlier, later, shared) = shared_band(100.0, 100.0, 40.0).expect("band");
        assert!((shared - 60.0).abs() < 1e-3);
        assert!((earlier.left() - 0.4).abs() < 1e-3);
        assert!((later.right() - 0.6).abs() < 1e-3);
    }

    #[test]
    fn a_gap_has_no_shared_band() {
        assert!(shared_band(80.0, 80.0, 80.0).is_none());
    }

    #[test]
    fn two_hole_rows_place_the_first_and_last_tracks() {
        let origin = SourcePx { x: 0.0, y: 0.0 };
        let travel = SourcePx { x: 80.0, y: 0.0 };
        let width = SourcePx { x: 0.0, y: 100.0 };
        let (origin, travel, width) = fit_handles_to_rows(
            origin,
            travel,
            width,
            SourcePx { x: 10.0, y: 20.0 },
            SourcePx { x: 12.0, y: 80.0 },
            0.1,
            0.9,
        )
        .expect("fit");
        assert!((origin.y - 12.5).abs() < 1e-6, "{}", origin.y);
        assert!((width.y - 87.5).abs() < 1e-6, "{}", width.y);
        assert!((travel.y - 12.5).abs() < 1e-6);
        assert!((travel.x - 80.0).abs() < 1e-6);
    }

    #[test]
    fn hole_rows_find_the_first_and_last_dark_bands() {
        let width = 80u32;
        let height = 100u32;
        let mut rgba = vec![230u8; (width * height * 4) as usize];
        for y in 0..height {
            for x in 0..width {
                let i = ((y * width + x) * 4) as usize;
                rgba[i + 3] = 255;
                let hole_row = (18..24).contains(&y) || (70..76).contains(&y);
                if hole_row && x % 12 < 6 {
                    rgba[i] = 30;
                    rgba[i + 1] = 30;
                    rgba[i + 2] = 30;
                }
            }
        }
        let tile = BookTile {
            width,
            height,
            rgba,
        };
        let window = CaptureWindow::try_new(
            SourcePx { x: 0.0, y: 0.0 },
            SourcePx { x: 80.0, y: 0.0 },
            SourcePx { x: 0.0, y: 100.0 },
            DEFAULT_OVERLAP_PX,
            DEFAULT_FRAME_STEP,
        )
        .expect("window");
        let (first, last) = hole_rows_in(&window, &tile, width, height).expect("rows");
        assert!((first.y - 21.0).abs() < 4.0, "{}", first.y);
        assert!((last.y - 73.0).abs() < 4.0, "{}", last.y);
    }

    #[test]
    fn detect_measures_the_current_pair_and_a_few_others() {
        let starts = pair_starts(20, 3);
        assert_eq!(starts[0], 3);
        assert!(starts.len() <= 5);
        assert!(starts.contains(&0));
        assert!(starts.contains(&18));
    }
}
