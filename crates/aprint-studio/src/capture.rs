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
    mapping_path, pixel_scale_to, read_mapping, slice_size, stitch_span, write_mapping,
    CaptureMapping, StripBuilder, TILE_SIDE_ASK,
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
    /// The kept frames advance on their own so the carton can be watched.
    playing: bool,
    /// When the frame now on screen may give way to the next one.
    play_after: Option<Instant>,
    /// Width / height of the strip pane, so the averaged span fills it.
    strip_aspect: f32,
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
            playing: false,
            play_after: None,
            strip_aspect: 4.0,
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
        ui.horizontal(|ui| {
            let controls = 300.0;
            let film_width =
                (ui.available_width() - controls - f32::from(theme::SPACE_LG)).max(240.0);
            ui.vertical(|ui| {
                ui.set_width(film_width);
                ui.label(i18n::t().capture_film_hint);
                self.film_view(ui);
                self.playhead(ui);
                ui.add_space(f32::from(theme::SPACE_LG));
                self.preview_view(ui);
            });
            ui.add_space(f32::from(theme::SPACE_LG));
            ui.vertical(|ui| {
                ui.set_width(controls);
                self.window_section(ui);
                ui.add_space(f32::from(theme::SPACE_LG));
                self.scale_section(ui);
                ui.add_space(f32::from(theme::SPACE_LG));
                self.write_section(ui);
            });
        });
        self.dispatch_preview();
    }

    fn film_view(&mut self, ui: &mut egui::Ui) {
        // Play, the scrubber, and the strip stay on screen. The film takes the rest.
        let height = (ui.available_height() - Self::below_the_film()).max(200.0);
        let (response, painter) = ui.allocate_painter(
            egui::vec2(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        response.clone().on_hover_text(i18n::t().capture_film_hover);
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
            let from = screen[0] + (screen[3] - screen[0]) * 0.5;
            let to = screen[1] + (screen[2] - screen[1]) * 0.5;
            painter.line_segment([from, to], stroke);
            let back = (from - to).normalized() * 10.0;
            painter.line_segment([to, to + rotate(back, 0.5)], stroke);
            painter.line_segment([to, to + rotate(back, -0.5)], stroke);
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
            self.want_span = false;
            self.want_live = false;
            self.show_film();
            self.settle = Some(Instant::now() + Duration::from_millis(150));
        }
    }

    fn preview_view(&mut self, ui: &mut egui::Ui) {
        let text = i18n::t();
        ui.strong(text.capture_strip);
        editor_ui::hint_line(ui, text.capture_strip_hint);
        let height = ui.available_height().max(STRIP_H);
        let (response, painter) = ui.allocate_painter(
            egui::vec2(ui.available_width(), height),
            egui::Sense::hover(),
        );
        let aspect = (response.rect.width() / response.rect.height().max(1.0)).clamp(1.5, 6.0);
        if (aspect - self.strip_aspect).abs() > 0.35 && !self.playing {
            self.strip_aspect = aspect;
            self.settle = Some(Instant::now() + Duration::from_millis(150));
        }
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
        let fit = (response.rect.width() / image_w).min(response.rect.height() / image_h);
        let draw = egui::Rect::from_center_size(
            response.rect.center(),
            egui::vec2(image_w * fit, image_h * fit),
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
                        [egui::pos2(draw.left(), y), egui::pos2(draw.right(), y)],
                        egui::Stroke::new(1.0, TRACK_INK),
                    );
                }
            }
        }
        if let Some(place) = self.strip_mark(preview.width) {
            let x = draw.left() + place * draw.width();
            painter.line_segment(
                [egui::pos2(x, draw.top()), egui::pos2(x, draw.bottom())],
                egui::Stroke::new(2.0, PLAYHEAD_INK),
            );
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
            if self.instruments.is_empty() {
                ui.label(text.capture_no_instruments);
            } else {
                let selected = self
                    .instrument
                    .and_then(|index| self.instruments.get(index))
                    .map(|(name, _)| name.as_str())
                    .unwrap_or("—");
                egui::ComboBox::from_label(text.capture_instrument)
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for (index, (name, _)) in self.instruments.iter().enumerate() {
                            ui.selectable_value(&mut self.instrument, Some(index), name);
                        }
                    });
            }
            let mut advance_changed = false;
            if let Some(window) = &mut self.window {
                ui.horizontal(|ui| {
                    ui.label(text.capture_frame_step);
                    let mut step = window.frame_step();
                    if ui
                        .add(egui::DragValue::new(&mut step).range(1..=10_000))
                        .changed()
                        && window.set_frame_step(step).is_ok()
                    {
                        advance_changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(text.capture_overlap);
                    let mut overlap = window.overlap_px();
                    if ui
                        .add(
                            egui::DragValue::new(&mut overlap)
                                .range(0.1..=100_000.0)
                                .speed(0.5),
                        )
                        .changed()
                        && window.set_overlap_px(overlap).is_ok()
                    {
                        advance_changed = true;
                    }
                });
            }
            if let (Some(window), Some((_, scale))) = (&self.window, self.selected_scale()) {
                if let Ok(mm) = window.overlap_mm(scale) {
                    ui.label(i18n::fill(
                        text.capture_overlap_mm,
                        &[("mm", &format!("{:.2}", mm.0))],
                    ));
                }
            }
            if advance_changed {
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
        if self.source_index == Some(self.frame_index) && !self.preview_busy {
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
        if self.preview_busy || self.source_index != Some(self.frame_index) {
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
        self.want_span = false;
        self.want_live = false;
        self.play_after = None;
        self.show_film();
    }

    /// Play, the scrubber, the strip title, and the strip picture.
    fn below_the_film() -> f32 {
        let sm = f32::from(theme::SPACE_SM);
        let lg = f32::from(theme::SPACE_LG);
        let transport = 28.0 + sm + 24.0;
        let strip = 22.0 + sm + 36.0 + sm + STRIP_H;
        transport + lg + strip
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

    /// The strip shown while placing the window. Tall enough to judge the tracks,
    /// short enough that a handle drag does not resample the full tile.
    fn display_scale(&self) -> f64 {
        let side = self
            .window
            .as_ref()
            .and_then(|window| window.tile_side().ok())
            .unwrap_or(1)
            .max(1);
        (220.0 / f64::from(side)).clamp(0.08, 1.0)
    }

    fn dispatch_preview(&mut self) {
        if self.preview_busy || self.writing {
            return;
        }
        let scale = self.display_scale();
        let Some(window) = self.window.clone() else {
            return;
        };
        if self.video_path.is_none() {
            return;
        }
        let (span, take_span, film_only) = if self.want_span && !self.playing {
            let Ok((slice_w, slice_h)) = slice_size(&window, scale) else {
                return;
            };
            let overlap = window.overlap_px() * scale;
            let usable = window.usable_frames(self.sample_count);
            let (first, last) = preview_range(
                self.frame_index,
                usable,
                slice_w,
                slice_h,
                overlap,
                self.strip_aspect,
            );
            let x0 = f64::from(first) * overlap;
            let end = f64::from(last) * overlap + f64::from(slice_w);
            let width = (end - x0).round().max(1.0) as u32;
            (Some((x0, width)), true, false)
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
        let generation = self.worker.bump();
        let _ = self.worker.tx.send(Request::Look {
            generation,
            index: self.frame_index,
            window,
            span,
            film_only,
            pixel_scale: scale,
        });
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
                    self.preview_one();
                    self.settle = Some(Instant::now() + Duration::from_millis(150));
                }
                Reply::Idle => {
                    self.preview_busy = false;
                    self.span_in_flight = false;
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
                Reply::Picture {
                    generation,
                    index,
                    source,
                    preview,
                } => {
                    self.preview_busy = false;
                    self.span_in_flight = false;
                    if generation != 0 && generation != self.worker.latest() {
                        ctx.request_repaint();
                        continue;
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
                    self.cancel = None;
                    self.error = i18n::fill(template, &[("err", &message)]);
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
    Idle,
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
            } => {
                if generation != latest.load(Ordering::Relaxed) {
                    let _ = tx.send(Reply::Idle);
                    continue;
                }
                let Some(video) = video.as_mut() else {
                    let _ = tx.send(Reply::Idle);
                    continue;
                };
                let step = window.frame_step();
                let sample = index.saturating_mul(step);
                if sample >= video.sample_count() {
                    let _ = tx.send(Reply::Idle);
                    continue;
                }
                let stale = || generation != latest.load(Ordering::Relaxed);
                let frame = match video.decode_if(sample, stale) {
                    Ok(Some(frame)) => frame,
                    Ok(None) => {
                        let _ = tx.send(Reply::Idle);
                        continue;
                    }
                    Err(_) => {
                        let _ = tx.send(Reply::Idle);
                        continue;
                    }
                };
                let full = BookTile {
                    width: frame.width,
                    height: frame.height,
                    rgba: frame.rgba,
                };
                let preview = if film_only || generation != latest.load(Ordering::Relaxed) {
                    None
                } else {
                    preview_of(
                        video,
                        PreviewQuery {
                            window: &window,
                            index,
                            current: &full,
                            span,
                            scale: pixel_scale,
                            latest: &latest,
                            generation,
                        },
                    )
                };
                let _ = tx.send(Reply::Picture {
                    generation,
                    index,
                    source: fit_film_texture(full),
                    preview,
                });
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

/// Stepped frames that fill the strip around `index`.
///
/// `slice_w`, `slice_h`, and `overlap` are output pixels. `aspect` is the
/// pane width divided by its height. The range stays inside the film and
/// stops at 24 frames on each side of `index`.
fn preview_range(
    index: u32,
    usable: u32,
    slice_w: u32,
    slice_h: u32,
    overlap: f64,
    aspect: f32,
) -> (u32, u32) {
    if usable == 0 {
        return (0, 0);
    }
    let index = index.min(usable - 1);
    let advance = if overlap.is_finite() && overlap > 1.0 {
        overlap
    } else {
        1.0
    };
    let aspect = aspect.clamp(1.5, 6.0);
    let target_w = f64::from(slice_h.max(1)) * f64::from(aspect);
    let extra = (target_w - f64::from(slice_w)).max(0.0);
    let across = (extra / advance).ceil() as u32;
    let half = (across / 2).clamp(2, 24);
    (
        index.saturating_sub(half),
        index.saturating_add(half).min(usable - 1),
    )
}

struct PreviewQuery<'a> {
    window: &'a CaptureWindow,
    index: u32,
    current: &'a BookTile,
    span: Option<(f64, u32)>,
    scale: f64,
    latest: &'a AtomicU64,
    generation: u64,
}

fn preview_of(
    video: &mut aprint_frames::Video,
    query: PreviewQuery<'_>,
) -> Option<(BookTile, f64)> {
    let PreviewQuery {
        window,
        index,
        current,
        span,
        scale,
        latest,
        generation,
    } = query;
    if let Some((x0, width)) = span {
        let usable = window.usable_frames(video.sample_count());
        let step = window.frame_step();
        let Ok((slice_w, _)) = slice_size(window, scale) else {
            return None;
        };
        let overlap = window.overlap_px() * scale;
        let mut owned = Vec::new();
        for frame_index in 0..usable {
            if generation != latest.load(Ordering::Relaxed) {
                return None;
            }
            let start = f64::from(frame_index) * overlap;
            let end = start + f64::from(slice_w);
            if end <= x0 || start >= x0 + f64::from(width) {
                continue;
            }
            let sample = frame_index.saturating_mul(step);
            if frame_index == index {
                owned.push((frame_index, current.clone()));
                continue;
            }
            let frame = video
                .decode_if(sample, || generation != latest.load(Ordering::Relaxed))
                .ok()??;
            owned.push((
                frame_index,
                BookTile {
                    width: frame.width,
                    height: frame.height,
                    rgba: frame.rgba,
                },
            ));
        }
        let refs: Vec<(u32, &BookTile)> = owned.iter().map(|(i, tile)| (*i, tile)).collect();
        stitch_span(&refs, window, scale, x0, width)
            .ok()
            .map(|image| (image, x0))
    } else {
        let x0 = f64::from(index) * window.overlap_px() * scale;
        let width = slice_size(window, scale).ok()?.0;
        stitch_span(&[(index, current)], window, scale, x0, width)
            .ok()
            .map(|image| (image, x0))
    }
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
    use super::preview_range;

    #[test]
    fn preview_range_stays_on_the_frame_and_inside_the_film() {
        let (first, last) = preview_range(141, 366, 44, 220, 9.0, 5.0);
        assert!(first < 141 && last > 141);
        assert!(last < 366);
        assert!(last - first <= 48);
    }

    #[test]
    fn preview_range_keeps_a_short_film_whole() {
        assert_eq!(preview_range(1, 3, 40, 200, 10.0, 4.0), (0, 2));
        assert_eq!(preview_range(0, 0, 40, 200, 10.0, 4.0), (0, 0));
    }

    #[test]
    fn preview_range_widens_when_each_frame_adds_little_carton() {
        let narrow = preview_range(80, 400, 40, 200, 8.0, 5.0);
        let wide_step = preview_range(80, 400, 40, 200, 180.0, 5.0);
        let narrow_span = narrow.1 - narrow.0;
        let wide_span = wide_step.1 - wide_step.0;
        assert!(narrow_span > wide_span);
        assert!(narrow.0 >= 80 - 24 && narrow.1 <= 80 + 24);
    }
}
