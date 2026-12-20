//! Window for labelling a carton, fitting a pixel network, and scoring the holes.
//!
//! The studio hosts this window, and `aprint-recognize-gui` opens the same one.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use aprint_kernel::{
    band_rows, replace_all_holes, track_band_percent, BandKind, Book, Edit, Hole, HoleId, Scale,
    TimeUs, TrackIndex,
};
use aprint_recognize::{
    carton_index, contributions_root, fill_unmarked_tracks, hole_at_pixel, hole_bounds,
    holes_on_strip, label_counts, load_book_file, load_scale, load_strip, paint_disk, paint_line,
    preset_paths, read_mask, read_scale_path, reflect_time, resolve_under, reverse_along_time,
    reverse_pixels, save_book, scales_in_folder, score_holes, set_view_inverted, stamp_truth_holes,
    test_cartons, track_at_row, uniform_scale, us_per_px, HoleModel, HoleTrainer, ModelChoice,
    Recognition, Score, StoredScale, StripImage, TrainConfig, LABEL_HOLE, LABEL_NONE, LABEL_PAPER,
};
use eframe::egui;

use crate::editor_ui;
use crate::i18n;
use crate::theme;
use crate::view::{fit_height_px_per_mm, zoom_about, zoom_box, ViewTransform};

const HOLE_INK: egui::Color32 = egui::Color32::from_rgb(36, 150, 72);
const PAPER_INK: egui::Color32 = egui::Color32::from_rgb(176, 48, 40);
const PRED_INK: egui::Color32 = egui::Color32::from_rgb(30, 70, 210);
/// A track slot whose average is above the decision.
const TRACK_INK: egui::Color32 = egui::Color32::from_rgb(20, 150, 170);
/// Light and dark hairline of a track edge, so it shows on the carton and on a dark read.
const TRACK_BOUND_LIGHT: egui::Color32 = egui::Color32::from_rgb(255, 255, 255);
const TRACK_BOUND_DARK: egui::Color32 = egui::Color32::from_rgb(20, 20, 20);
/// Outline of a hole the reader kept.
const READ_INK: egui::Color32 = egui::Color32::from_rgb(210, 150, 20);

fn model_name(choice: ModelChoice) -> &'static str {
    let text = i18n::t();
    match choice {
        ModelChoice::Contrast5 => text.recog_model_contrast5,
        ModelChoice::Contrast3 => text.recog_model_contrast3,
        ModelChoice::Patch5 => text.recog_model_patch5,
        ModelChoice::Patch3 => text.recog_model_patch3,
    }
}

fn model_hover(choice: ModelChoice) -> &'static str {
    let text = i18n::t();
    match choice {
        ModelChoice::Contrast5 => text.recog_model_contrast5_hover,
        ModelChoice::Contrast3 => text.recog_model_contrast3_hover,
        ModelChoice::Patch5 => text.recog_model_patch5_hover,
        ModelChoice::Patch3 => text.recog_model_patch3_hover,
    }
}

/// What the picture shows after a read. The three stages stay separate.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadLayer {
    Pixels,
    Tracks,
    Holes,
}

/// What to open. The studio menu and the `aprint-recognize-gui` binary both build one.
#[derive(Clone, Debug)]
pub struct Launch {
    pub picture: Option<PathBuf>,
    pub image: Option<PathBuf>,
    pub contributions: Option<PathBuf>,
    pub gamme: Option<PathBuf>,
    pub tracks: Option<u16>,
    pub width_mm: f64,
    pub speed: f64,
    pub invert: bool,
    /// `None` loads every tile. A number keeps that many from the start.
    pub tiles: Option<usize>,
    pub truth: Option<PathBuf>,
    pub preset: Option<String>,
    pub repository: Option<PathBuf>,
    /// The 2021-04 carton list and **Score all cartons**. Off unless a test asks for it.
    pub test_cartons: bool,
}

impl Default for Launch {
    fn default() -> Self {
        Self {
            picture: None,
            image: None,
            contributions: None,
            gamme: None,
            tracks: None,
            width_mm: 100.0,
            speed: 100.0,
            invert: false,
            tiles: None,
            truth: None,
            preset: None,
            repository: None,
            test_cartons: false,
        }
    }
}

impl Launch {
    /// Les pantins, every tile, from the contributions folder.
    pub fn numerisations() -> Self {
        Self {
            preset: Some("numerisations".to_string()),
            test_cartons: true,
            ..Self::default()
        }
    }
}

/// Opens the trainer as its own window.
pub fn run(launch: Launch) -> eframe::Result<()> {
    let app = TrainerApp::open(launch).map_err(|err| {
        eframe::Error::AppCreation(Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("{err:#}"),
        )))
    })?;
    let title = app.title();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1520.0, 980.0])
            .with_title(&title),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            surface: eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY,
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native(
        "aprint-recognize-gui",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}

struct Session {
    strip: StripImage,
    scale: Scale,
    truth: Vec<Hole>,
    image_name: String,
    contributions: PathBuf,
    /// `None` loads every tile. A number keeps that many from the start.
    tiles: Option<usize>,
    carton: Option<usize>,
    invert: bool,
    /// The person chose a gamme. Switching carton keeps this scale.
    scale_pinned: bool,
    repository: Vec<StoredScale>,
    has_picture: bool,
    test_cartons: bool,
}

fn open_session(args: &Launch) -> Result<Session> {
    let mut contributions = args.contributions.clone();
    let mut image = match (&args.picture, &args.image) {
        (Some(path), None) | (None, Some(path)) => Some(path.clone()),
        (None, None) => None,
        (Some(_), Some(_)) => bail!("pass the picture path once"),
    };
    let mut truth = args.truth.clone();
    if let Some(name) = &args.preset {
        let preset = preset_paths(name)?;
        if contributions.is_none() {
            contributions = Some(preset.root);
        }
        if image.is_none() {
            image = Some(preset.image);
        }
        if truth.is_none() {
            truth = Some(preset.truth);
        }
    }
    let repository = repository_scales(args.repository.as_deref());
    let contributions = contributions.unwrap_or_else(contributions_root);
    let Some(image) = image else {
        let scale = if args.gamme.is_some() || args.tracks.is_some() {
            open_scale(args, Some(&contributions), None)?
        } else {
            repository
                .first()
                .map(|item| item.scale.clone())
                .unwrap_or_default()
        };
        return Ok(Session {
            carton: None,
            strip: empty_strip(),
            scale,
            truth: Vec::new(),
            image_name: String::new(),
            contributions,
            tiles: args.tiles,
            invert: args.invert,
            scale_pinned: args.gamme.is_some() || args.tracks.is_some(),
            repository,
            has_picture: false,
            test_cartons: args.test_cartons,
        });
    };
    let image_path = resolve_under(Some(&contributions), &image);
    let strip = load_strip(&image_path, args.tiles)
        .with_context(|| format!("loading {}", image_path.display()))?;
    let truth_book = match &truth {
        Some(path) => {
            let path = resolve_under(Some(&contributions), path);
            Some(load_book_file(&path).with_context(|| format!("loading {}", path.display()))?)
        }
        None => sibling_book(&image_path),
    };
    let scale = if args.gamme.is_some() || args.tracks.is_some() || truth_book.is_some() {
        open_scale(args, Some(&contributions), truth_book.as_ref())?
    } else {
        repository
            .first()
            .map(|item| item.scale.clone())
            .unwrap_or_default()
    };
    let truth = truth_book
        .map(|book| book.holes().into_iter().map(|(_, hole)| hole).collect())
        .unwrap_or_default();
    let image_name = image_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("carton")
        .to_string();
    Ok(Session {
        carton: carton_index(&image_path),
        strip,
        scale,
        truth,
        image_name,
        contributions,
        tiles: args.tiles,
        invert: args.invert,
        scale_pinned: args.gamme.is_some(),
        repository,
        has_picture: true,
        test_cartons: args.test_cartons,
    })
}

fn empty_strip() -> StripImage {
    StripImage {
        width: 1,
        height: 1,
        gray: vec![255],
        tiles: 0,
        tile_widths: Vec::new(),
    }
}

fn sibling_book(image: &Path) -> Option<Book> {
    let book = image.with_extension("book");
    book.is_file().then(|| load_book_file(&book).ok()).flatten()
}

fn repository_scales(path: Option<&Path>) -> Vec<StoredScale> {
    let path = path
        .map(Path::to_path_buf)
        .or_else(|| {
            let here = PathBuf::from("data/repository");
            here.is_dir().then_some(here)
        })
        .or_else(|| {
            let beside = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/repository");
            beside.is_dir().then_some(beside)
        });
    path.map(|path| scales_in_folder(&path)).unwrap_or_default()
}

fn open_scale(args: &Launch, contributions: Option<&Path>, truth: Option<&Book>) -> Result<Scale> {
    if let Some(path) = &args.gamme {
        return load_scale(&resolve_under(contributions, path), args.invert);
    }
    if let Some(tracks) = args.tracks {
        return uniform_scale(tracks, args.width_mm, args.speed, args.invert);
    }
    if let Some(book) = truth {
        return apply_invert(book.scale().clone(), args.invert);
    }
    bail!("pass --gamme, --tracks, or --truth so the slots line up with the paper")
}

fn apply_invert(scale: Scale, invert: bool) -> Result<Scale> {
    if !invert {
        return Ok(scale);
    }
    scale
        .to_builder()
        .preferred_viewed_inverted(true)
        .build()
        .map_err(|err| anyhow!("{err}"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Brush {
    Hole,
    Paper,
    Erase,
}

enum HoleGesture {
    Move {
        id: HoleId,
        origin: Hole,
        grab_x: i32,
    },
    Create {
        x0: i32,
        y0: i32,
        x1: i32,
    },
}

enum Phase {
    Idle,
    Training {
        done: u32,
        target: u32,
    },
    Reading {
        armed: bool,
    },
    /// Score the next catalog carton. One carton per frame.
    Scoring {
        next: usize,
    },
}

struct SetRow {
    name: &'static str,
    f1: Option<f64>,
    detail: String,
}

struct Fit {
    hole_samples: usize,
    paper_samples: usize,
    loss_start: f64,
    loss_end: f64,
    losses: Vec<f64>,
}

/// Pointer on the carton. Pan and Zoom come from the studio toolbar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewTool {
    Paint,
    Pan,
    Zoom,
}

struct ZoomDrag {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

pub struct TrainerApp {
    strip: StripImage,
    scale: Scale,
    truth: Vec<Hole>,
    truth_here: usize,
    image_name: String,
    labels: Vec<u8>,
    hole_px: usize,
    paper_px: usize,
    brush: Brush,
    brush_px: u32,
    /// One source pixel is one unit of the view.
    view: ViewTransform,
    view_tool: ViewTool,
    fit_view: bool,
    shown_w: f32,
    shown_h: f32,
    zoom_drag: Option<ZoomDrag>,
    crop_x: i32,
    crop_y: i32,
    crop_w: u32,
    crop_h: u32,
    epochs: u32,
    model_choice: ModelChoice,
    learning_rate: f64,
    decision: f64,
    min_mm: f64,
    phase: Phase,
    trainer: Option<Box<dyn HoleTrainer>>,
    model: Option<Box<dyn HoleModel>>,
    contributions: PathBuf,
    /// `None` loads every tile. A number keeps that many from the start.
    tiles: Option<usize>,
    carton: Option<usize>,
    /// The file runs from the end of the carton back to the start. The view shows the start on the left.
    end_to_start: bool,
    /// The studio hosts this window. The standalone trainer does not offer the handoff.
    embedded: bool,
    /// Book waiting for the studio to open in the main window.
    handoff: Option<Book>,
    invert: bool,
    scale_pinned: bool,
    scale_choice: Option<usize>,
    repository: Vec<StoredScale>,
    book: Book,
    undo: Vec<Edit>,
    selected: Option<HoleId>,
    edit_holes: bool,
    gesture: Option<HoleGesture>,
    pending_carton: Option<usize>,
    set_scores: Vec<SetRow>,
    prediction: Option<Vec<u8>>,
    read_layer: ReadLayer,
    /// Pixels whose probability is strictly above the decision.
    pixels_above: usize,
    /// Track columns whose slot average is strictly above the decision.
    track_columns: usize,
    /// `width * tracks` flags, column-major: index `x * tracks + track`.
    slot_on: Vec<bool>,
    /// Track index for each source row, or `u16::MAX` when the row is outside every slot.
    slot_row: Vec<u16>,
    recognition: Option<Recognition>,
    score: Option<Score>,
    fit: Option<Fit>,
    stale: bool,
    error: Option<String>,
    status: String,
    texture: Option<egui::TextureHandle>,
    dirty: bool,
    last_paint: Option<(i32, i32)>,
    /// Grey levels mapped to black and white for the view. The fit uses the raw scan.
    display_lo: f32,
    display_hi: f32,
    has_picture: bool,
    step: Step,
    /// Carton combo and score-all. Off in the normal window.
    test_cartons: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Picture,
    Scale,
    Labels,
    Train,
    Book,
}

impl TrainerApp {
    pub fn open(launch: Launch) -> Result<Self> {
        if launch.tiles == Some(0) {
            bail!("--tiles must be at least 1");
        }
        Ok(Self::new(open_session(&launch)?))
    }

    pub fn title(&self) -> String {
        if self.image_name.is_empty() {
            i18n::t().tools_recognition.into()
        } else {
            i18n::fill(i18n::t().recog_title, &[("name", &self.image_name)])
        }
    }

    /// The studio window offers a handoff into the main book view. The standalone trainer does not.
    pub fn host_in_studio(&mut self) {
        self.embedded = true;
    }

    /// The book the person asked to open in the main window, if they pressed that button.
    pub fn take_handoff(&mut self) -> Option<Book> {
        self.handoff.take()
    }

    fn new(session: Session) -> Self {
        let labels = vec![LABEL_NONE; session.strip.gray.len()];
        let (display_lo, display_hi) = display_range(&session.strip.gray);
        let truth_here = holes_on_strip(
            &session.truth,
            us_per_px(&session.strip, &session.scale),
            session.strip.width,
        )
        .len();
        let tiles = session.strip.tiles;
        let image_name = session.image_name.clone();
        let book = Book::new(session.scale.clone(), &image_name);
        Self {
            strip: session.strip,
            scale: session.scale,
            truth: session.truth,
            truth_here,
            image_name,
            labels,
            hole_px: 0,
            paper_px: 0,
            brush: Brush::Hole,
            brush_px: 8,
            view: ViewTransform {
                origin_x_mm: 0.0,
                origin_y_mm: 0.0,
                px_per_mm: 1.0,
            },
            view_tool: ViewTool::Paint,
            fit_view: true,
            shown_w: 1.0,
            shown_h: 1.0,
            zoom_drag: None,
            crop_x: 0,
            crop_y: 0,
            crop_w: 1,
            crop_h: 1,
            epochs: 30,
            model_choice: ModelChoice::default(),
            learning_rate: 0.4,
            decision: 50.0,
            min_mm: 3.0,
            phase: Phase::Idle,
            trainer: None,
            model: None,
            contributions: session.contributions,
            tiles: session.tiles,
            carton: session.carton,
            end_to_start: false,
            embedded: false,
            handoff: None,
            invert: session.invert,
            scale_pinned: session.scale_pinned,
            scale_choice: None,
            repository: session.repository,
            book,
            undo: Vec::new(),
            selected: None,
            edit_holes: false,
            gesture: None,
            pending_carton: None,
            set_scores: Vec::new(),
            prediction: None,
            read_layer: ReadLayer::Holes,
            pixels_above: 0,
            track_columns: 0,
            slot_on: Vec::new(),
            slot_row: Vec::new(),
            recognition: None,
            score: None,
            fit: None,
            stale: false,
            error: None,
            status: if session.has_picture {
                i18n::fill(i18n::t().recog_loaded, &[("tiles", &tiles.to_string())])
            } else {
                i18n::t().recog_open_first.into()
            },
            texture: None,
            dirty: true,
            last_paint: None,
            display_lo,
            display_hi,
            has_picture: session.has_picture,
            step: Step::Picture,
            test_cartons: session.test_cartons,
        }
    }

    fn idle(&self) -> bool {
        matches!(self.phase, Phase::Idle)
    }

    fn browse_keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (left, right) = ctx.input(|input| {
            (
                input.key_pressed(egui::Key::ArrowLeft),
                input.key_pressed(egui::Key::ArrowRight),
            )
        });
        let step = f64::from(self.shown_w) / self.view.px_per_mm.max(1e-6) * 0.8;
        if right {
            self.view.origin_x_mm += step;
        } else if left {
            self.view.origin_x_mm -= step;
        } else {
            return;
        }
        self.clamp_view();
        self.last_paint = None;
        self.dirty = true;
    }

    fn clamp_view(&mut self) {
        self.view.px_per_mm = self.view.px_per_mm.clamp(0.05, 500.0);
        let scale = self.view.px_per_mm.max(1e-6);
        let vis_w = f64::from(self.shown_w) / scale;
        let vis_h = f64::from(self.shown_h) / scale;
        let max_x = (f64::from(self.strip.width) - vis_w).max(0.0);
        let max_y = (f64::from(self.strip.height) - vis_h).max(0.0);
        self.view.origin_x_mm = self.view.origin_x_mm.clamp(0.0, max_x);
        self.view.origin_y_mm = self.view.origin_y_mm.clamp(0.0, max_y);
    }

    fn book_keys(&mut self, ctx: &egui::Context) {
        if !self.idle() || ctx.egui_wants_keyboard_input() {
            return;
        }
        let (undo, delete) = ctx.input(|input| {
            (
                input.modifiers.command && input.key_pressed(egui::Key::Z),
                input.key_pressed(egui::Key::Delete) || input.key_pressed(egui::Key::Backspace),
            )
        });
        if undo {
            self.undo_book();
        }
        if delete && self.edit_holes {
            self.delete_selected();
        }
    }

    fn recount(&mut self) {
        let (paper, holes) = label_counts(&self.labels);
        self.paper_px = paper;
        self.hole_px = holes;
    }

    fn tick(&mut self, ctx: &egui::Context) {
        match self.phase {
            Phase::Training { done, target } => {
                let Some(trainer) = self.trainer.as_mut() else {
                    self.phase = Phase::Idle;
                    return;
                };
                let loss = trainer.step(self.learning_rate);
                if let Some(fit) = self.fit.as_mut() {
                    fit.loss_end = loss;
                    fit.losses.push(loss);
                }
                if !loss.is_finite() {
                    self.trainer = None;
                    self.phase = Phase::Idle;
                    self.error = Some(i18n::t().recog_diverged.into());
                    self.status = i18n::t().recog_diverged.into();
                    return;
                }
                let done = done + 1;
                self.status = i18n::fill(
                    i18n::t().recog_epoch,
                    &[
                        ("done", &done.to_string()),
                        ("target", &target.to_string()),
                        ("loss", &format!("{loss:.3}")),
                    ],
                );
                if done >= target {
                    self.phase = Phase::Reading { armed: false };
                } else {
                    self.phase = Phase::Training { done, target };
                }
                ctx.request_repaint();
            }
            Phase::Reading { armed: false } => {
                self.status = i18n::t().recog_reading.into();
                self.phase = Phase::Reading { armed: true };
                ctx.request_repaint();
            }
            Phase::Reading { armed: true } => self.finish_read(),
            Phase::Scoring { next } => self.score_next(ctx, next),
            Phase::Idle => {}
        }
    }

    fn score_next(&mut self, ctx: &egui::Context, next: usize) {
        let cartons = test_cartons();
        if next >= cartons.len() {
            let scored = self
                .set_scores
                .iter()
                .filter(|row| row.f1.is_some())
                .count();
            self.status = i18n::fill(i18n::t().recog_scored, &[("n", &scored.to_string())]);
            self.phase = Phase::Idle;
            return;
        }
        let name = cartons[next].name;
        self.status = i18n::fill(
            i18n::t().recog_scoring,
            &[
                ("name", name),
                ("n", &(next + 1).to_string()),
                ("total", &cartons.len().to_string()),
            ],
        );
        self.set_scores.push(self.score_catalog(next));
        self.phase = Phase::Scoring { next: next + 1 };
        ctx.request_repaint();
    }

    fn select_model(&mut self, choice: ModelChoice) {
        self.model_choice = choice;
        if self.model.is_none() && self.prediction.is_none() {
            return;
        }
        self.model = None;
        self.trainer = None;
        self.prediction = None;
        self.recognition = None;
        self.score = None;
        self.fit = None;
        self.set_scores.clear();
        self.clear_steps();
        self.stale = false;
        self.dirty = true;
        self.status = i18n::t().recog_model_changed.into();
    }

    fn start_train(&mut self) {
        match self.model_choice.prepare(
            &self.strip.gray,
            self.strip.width,
            self.strip.height,
            &self.labels,
            &TrainConfig::default(),
        ) {
            Ok(trainer) => {
                let loss = trainer.initial_loss();
                self.fit = Some(Fit {
                    hole_samples: trainer.hole_samples(),
                    paper_samples: trainer.paper_samples(),
                    loss_start: loss,
                    loss_end: loss,
                    losses: vec![loss],
                });
                self.trainer = Some(trainer);
                self.phase = Phase::Training {
                    done: 0,
                    target: self.epochs.max(1),
                };
                self.set_scores.clear();
                self.error = None;
                self.status = i18n::t().recog_training.into();
            }
            Err(err) => {
                self.error = Some(err.to_string());
                self.status = i18n::t().recog_not_started.into();
            }
        }
    }

    fn stop(&mut self) {
        match self.phase {
            Phase::Training { done, .. } => {
                if done == 0 {
                    self.trainer = None;
                    self.phase = Phase::Idle;
                    self.status = i18n::t().recog_stopped_early.into();
                    return;
                }
                self.status = i18n::t().recog_stopped_read.into();
                self.phase = Phase::Reading { armed: false };
            }
            Phase::Scoring { .. } => {
                self.phase = Phase::Idle;
                self.status = i18n::t().recog_scoring_stopped.into();
            }
            Phase::Idle | Phase::Reading { .. } => {}
        }
    }

    fn finish_read(&mut self) {
        let Some(trainer) = self.trainer.take() else {
            self.phase = Phase::Idle;
            return;
        };
        let model = trainer.finish();
        self.model = Some(model);
        if let Err(err) = self.infer_current() {
            self.error = Some(format!("{err} Train again."));
            self.status = i18n::t().recog_not_read.into();
        }
        self.phase = Phase::Idle;
    }

    fn infer_current(&mut self) -> Result<()> {
        let Some(model) = &self.model else {
            bail!(i18n::t().recog_train_prompt);
        };
        let mask =
            model.probability_image(&self.strip.gray, self.strip.width, self.strip.height)?;
        self.prediction = Some(mask);
        self.dirty = true;
        self.apply_reader(true);
        Ok(())
    }

    fn open_bookimage(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title(i18n::t().recog_open_image)
            .add_filter("Book image", &["bookimage"])
            .add_filter("Picture", &["png", "jpg", "jpeg"])
            .pick_file()
        else {
            return;
        };
        self.load_picture(&path);
    }

    fn load_picture(&mut self, path: &Path) {
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("carton")
            .to_string();
        match load_strip(path, self.tiles) {
            Ok(mut strip) => {
                if self.end_to_start {
                    reverse_along_time(&mut strip);
                }
                let truth_book = sibling_book(path);
                let scale = if self.scale_pinned {
                    self.scale.clone()
                } else if let Some(book) = &truth_book {
                    apply_invert(book.scale().clone(), self.invert)
                        .unwrap_or_else(|_| self.scale.clone())
                } else {
                    self.scale.clone()
                };
                let truth = truth_book
                    .map(|book| book.holes().into_iter().map(|(_, hole)| hole).collect())
                    .unwrap_or_default();
                self.adopt_strip(strip, scale, truth, name, carton_index(path));
            }
            Err(err) => {
                self.error = Some(format!("{err}"));
                self.status = i18n::fill(i18n::t().recog_could_not_open, &[("name", &name)]);
            }
        }
    }

    fn adopt_strip(
        &mut self,
        strip: StripImage,
        scale: Scale,
        truth: Vec<Hole>,
        name: String,
        carton: Option<usize>,
    ) {
        let (display_lo, display_hi) = display_range(&strip.gray);
        let truth_here = holes_on_strip(&truth, us_per_px(&strip, &scale), strip.width).len();
        self.labels = vec![LABEL_NONE; strip.gray.len()];
        self.recount();
        self.strip = strip;
        self.scale = scale;
        self.fresh_book();
        self.truth = truth;
        self.truth_here = truth_here;
        self.image_name = name.clone();
        self.carton = carton;
        self.has_picture = true;
        self.view.origin_x_mm = 0.0;
        self.view.origin_y_mm = 0.0;
        self.fit_view = true;
        self.display_lo = display_lo;
        self.display_hi = display_hi;
        self.prediction = None;
        self.clear_steps();
        self.recognition = None;
        self.score = None;
        self.stale = false;
        self.error = None;
        self.dirty = true;
        self.texture = None;
        self.last_paint = None;
        if self.model.is_some() {
            if let Err(err) = self.infer_current() {
                self.error = Some(format!("{err} Choose the carton again."));
                self.status = i18n::fill(i18n::t().recog_opened_fail, &[("name", &name)]);
            }
        } else {
            self.status = i18n::fill(i18n::t().recog_opened, &[("name", &name)]);
        }
    }

    fn open_carton(&mut self, index: usize) {
        let Some(carton) = test_cartons().get(index) else {
            return;
        };
        let name = carton.name;
        match self.load_catalog(index) {
            Ok((strip, scale, truth)) => {
                let scale = if self.scale_pinned {
                    self.scale.clone()
                } else {
                    scale
                };
                let mut strip = strip;
                if self.end_to_start {
                    reverse_along_time(&mut strip);
                }
                self.adopt_strip(strip, scale, truth, name.to_string(), Some(index));
            }
            Err(err) => {
                self.error = Some(format!("{err}"));
                self.status = i18n::fill(i18n::t().recog_could_not_open, &[("name", name)]);
            }
        }
    }

    fn score_catalog(&self, index: usize) -> SetRow {
        let Some(carton) = test_cartons().get(index) else {
            return SetRow {
                name: "",
                f1: None,
                detail: "That carton is not in the set.".into(),
            };
        };
        match self
            .load_catalog(index)
            .and_then(|(mut strip, scale, truth)| {
                let Some(model) = &self.model else {
                    bail!("Train and read first.");
                };
                if self.end_to_start {
                    reverse_along_time(&mut strip);
                }
                let mask = model.probability_image(&strip.gray, strip.width, strip.height)?;
                let recognition = read_mask(&strip, &scale, &mask, self.decision, self.min_mm)?;
                let on_strip = holes_on_strip(&truth, us_per_px(&strip, &scale), strip.width);
                let score = score_holes(&scale, &recognition.kept, &on_strip);
                Ok(SetRow {
                    name: carton.name,
                    f1: Some(score.f1),
                    detail: i18n::fill(
                        i18n::t().recog_score_line,
                        &[
                            ("f1", &format!("{:.2}", score.f1)),
                            ("matched", &score.matched.to_string()),
                            ("truth", &score.truth.to_string()),
                        ],
                    ),
                })
            }) {
            Ok(row) => row,
            Err(err) => SetRow {
                name: carton.name,
                f1: None,
                detail: err.to_string(),
            },
        }
    }

    fn load_catalog(&self, index: usize) -> Result<(StripImage, Scale, Vec<Hole>)> {
        let carton = test_cartons()
            .get(index)
            .ok_or_else(|| anyhow!("That carton is not in the set."))?;
        let image = resolve_under(Some(&self.contributions), Path::new(carton.image));
        let truth_path = resolve_under(Some(&self.contributions), Path::new(carton.truth));
        let strip = load_strip(&image, self.tiles)
            .with_context(|| format!("loading {}", image.display()))?;
        let book = load_book_file(&truth_path)
            .with_context(|| format!("loading {}", truth_path.display()))?;
        let scale = apply_invert(book.scale().clone(), self.invert)?;
        let truth = book.holes().into_iter().map(|(_, hole)| hole).collect();
        Ok((strip, scale, truth))
    }

    /// Reverses the loaded strip along its length. Paint and book holes stay on the same paper.
    fn turn_strip(&mut self) {
        let us = us_per_px(&self.strip, &self.scale);
        let span = (f64::from(self.strip.width) * us).round() as i64;
        let reflected: Vec<Hole> = self
            .book
            .holes()
            .into_iter()
            .map(|(_, hole)| reflect_time(hole, span))
            .collect();
        let edit = replace_all_holes(&self.book, &reflected).ok();
        if !reflected.is_empty() && edit.is_none() {
            self.error = Some(i18n::t().recog_turn_failed.into());
            return;
        }
        reverse_along_time(&mut self.strip);
        reverse_pixels(&mut self.labels, self.strip.width);
        if let Some(mask) = &mut self.prediction {
            reverse_pixels(mask, self.strip.width);
        }
        if let Some(edit) = edit {
            if let Err(err) = edit.apply(&mut self.book) {
                reverse_along_time(&mut self.strip);
                reverse_pixels(&mut self.labels, self.strip.width);
                if let Some(mask) = &mut self.prediction {
                    reverse_pixels(mask, self.strip.width);
                }
                self.error = Some(format!("{err}"));
                return;
            }
        }
        if let Some(recognition) = &mut self.recognition {
            for hole in &mut recognition.found {
                *hole = reflect_time(*hole, span);
            }
            for hole in &mut recognition.kept {
                *hole = reflect_time(*hole, span);
            }
        }
        self.rescore();
        if self.prediction.is_some() {
            self.measure_steps();
        }
        let scale = self.view.px_per_mm.max(1e-6);
        let visible = f64::from(self.shown_w) / scale;
        self.view.origin_x_mm =
            (f64::from(self.strip.width) - visible - self.view.origin_x_mm).max(0.0);
        self.clamp_view();
        self.end_to_start = !self.end_to_start;
        self.undo.clear();
        self.selected = None;
        self.gesture = None;
        self.last_paint = None;
        self.dirty = true;
        self.status = if self.end_to_start {
            i18n::t().recog_turned_end.into()
        } else {
            i18n::t().recog_turned_file.into()
        };
    }

    fn rescore(&mut self) {
        let kept = match &self.recognition {
            Some(recognition) => recognition.kept.clone(),
            None => return,
        };
        if self.truth.is_empty() {
            self.score = None;
            return;
        }
        let truth = holes_on_strip(
            &self.truth,
            us_per_px(&self.strip, &self.scale),
            self.strip.width,
        );
        self.score = Some(score_holes(&self.scale, &kept, &truth));
    }

    fn request_studio(&mut self) {
        let mut book = self.book.clone();
        if book.meta().instrument_name.is_empty() {
            book.meta_mut().instrument_name = self.scale.name().to_string();
        }
        let name = book.title().to_string();
        self.handoff = Some(book);
        self.status = i18n::fill(i18n::t().recog_opened_here, &[("name", &name)]);
    }

    fn fresh_book(&mut self) {
        self.book = Book::new(self.scale.clone(), &self.image_name);
        self.undo.clear();
        self.selected = None;
        self.gesture = None;
    }

    fn place_kept(&mut self, kept: &[Hole]) {
        self.selected = None;
        self.gesture = None;
        let Ok(edit) = replace_all_holes(&self.book, kept) else {
            return;
        };
        if edit.apply(&mut self.book).is_ok() {
            self.push_undo(edit);
        }
    }

    fn push_undo(&mut self, edit: Edit) {
        self.undo.push(edit);
        if self.undo.len() > 40 {
            self.undo.remove(0);
        }
    }

    fn undo_book(&mut self) {
        let Some(edit) = self.undo.pop() else {
            return;
        };
        if let Err(err) = edit.revert(&mut self.book) {
            self.error = Some(format!("{err}"));
            return;
        }
        self.selected = None;
        self.gesture = None;
        self.status = i18n::fill(
            i18n::t().recog_holes_in_book,
            &[("n", &self.book.hole_count().to_string())],
        );
    }

    fn adopt_scale(&mut self, scale: Scale) {
        self.scale = scale;
        self.fresh_book();
        self.truth_here = holes_on_strip(
            &self.truth,
            us_per_px(&self.strip, &self.scale),
            self.strip.width,
        )
        .len();
        if self.prediction.is_some() && self.idle() {
            self.apply_reader(false);
        }
        let text = i18n::t();
        let view = if self.scale.preferred_viewed_inverted() {
            text.recog_view_inverted
        } else {
            text.recog_view_upright
        };
        self.status = i18n::fill(
            text.recog_scale_line,
            &[
                ("name", self.scale.name()),
                ("n", &self.scale.tracks().len().to_string()),
                ("view", view),
            ],
        );
    }

    fn open_scale_file(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title(i18n::t().recog_open_scale)
            .add_filter("Scale", &["gamme", "instrumentbundle"])
            .pick_file()
        else {
            return;
        };
        match read_scale_path(&path) {
            Ok(scale) => {
                self.scale_pinned = true;
                self.scale_choice = None;
                self.adopt_scale(scale);
            }
            Err(err) => {
                self.error = Some(format!("{err}"));
                self.status = i18n::t().recog_scale_failed.into();
            }
        }
    }

    fn save_book_file(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title(i18n::t().recog_save_title)
            .set_file_name(format!("{}.book", self.image_name))
            .add_filter("Book", &["book"])
            .save_file()
        else {
            return;
        };
        let holes: Vec<Hole> = self
            .book
            .holes()
            .into_iter()
            .map(|(_, hole)| hole)
            .collect();
        match save_book(&path, self.book.scale(), &self.image_name, &holes) {
            Ok(()) => {
                self.error = None;
                self.status = i18n::fill(
                    i18n::t().recog_saved,
                    &[
                        ("n", &holes.len().to_string()),
                        ("path", &path.display().to_string()),
                    ],
                );
            }
            Err(err) => {
                self.error = Some(format!("{err}"));
                self.status = i18n::t().recog_save_failed.into();
            }
        }
    }

    fn delete_selected(&mut self) {
        let Some(id) = self.selected else {
            return;
        };
        let Some(hole) = self.book.hole(id).copied() else {
            self.selected = None;
            return;
        };
        let edit = Edit::RemoveHoles {
            holes: vec![(id, hole)],
        };
        if let Err(err) = edit.apply(&mut self.book) {
            self.error = Some(format!("{err}"));
            return;
        }
        self.push_undo(edit);
        self.selected = None;
        self.status = i18n::fill(
            i18n::t().recog_removed,
            &[("n", &self.book.hole_count().to_string())],
        );
    }

    fn clear_steps(&mut self) {
        self.pixels_above = 0;
        self.track_columns = 0;
        self.slot_on.clear();
        self.slot_row.clear();
    }

    /// Counts the two stages: pixels above the decision, then track columns whose slot average is.
    fn measure_steps(&mut self) {
        let Some(mask) = self.prediction.as_ref() else {
            self.clear_steps();
            return;
        };
        let decision = self.decision;
        self.pixels_above = mask
            .iter()
            .filter(|value| f64::from(**value) > decision)
            .count();
        let tracks = self.scale.tracks().len();
        let width = self.strip.width;
        let height = self.strip.height;
        let mut slot_row = vec![u16::MAX; height as usize];
        let mut bands = Vec::with_capacity(tracks);
        for index in 0..tracks {
            let track = TrackIndex(u16::try_from(index).unwrap_or(u16::MAX));
            let band = track_band_percent(&self.scale, track, BandKind::Slot)
                .and_then(|(start, end)| band_rows(start, end, height))
                .map(|rows| (rows.start, rows.end));
            if let Some((y0, y1)) = band {
                for y in y0..=y1 {
                    slot_row[y as usize] = index as u16;
                }
            }
            bands.push(band);
        }
        let mut slot_on = vec![false; width as usize * tracks];
        let mut columns = 0usize;
        let row_stride = width as usize;
        for x in 0..width as usize {
            for (track, band) in bands.iter().enumerate() {
                let Some((y0, y1)) = band else {
                    continue;
                };
                let mut sum = 0.0;
                let mut count = 0.0;
                for y in *y0..=*y1 {
                    sum += f64::from(mask[y as usize * row_stride + x]);
                    count += 1.0;
                }
                if count > 0.0 && sum / count > decision {
                    slot_on[x * tracks + track] = true;
                    columns += 1;
                }
            }
        }
        self.slot_row = slot_row;
        self.slot_on = slot_on;
        self.track_columns = columns;
        self.dirty = true;
    }

    fn reread(&mut self) {
        if self.prediction.is_some() && self.idle() {
            self.apply_reader(false);
        }
    }

    fn apply_reader(&mut self, fresh: bool) {
        let read = {
            let Some(mask) = self.prediction.as_ref() else {
                return;
            };
            read_mask(&self.strip, &self.scale, mask, self.decision, self.min_mm)
        };
        match read {
            Ok(recognition) => {
                let kept = recognition.kept.len();
                if self.truth.is_empty() {
                    self.score = None;
                    self.status = i18n::fill(i18n::t().recog_read, &[("n", &kept.to_string())]);
                } else {
                    let truth = holes_on_strip(
                        &self.truth,
                        us_per_px(&self.strip, &self.scale),
                        self.strip.width,
                    );
                    let score = score_holes(&self.scale, &recognition.kept, &truth);
                    self.status = i18n::fill(
                        i18n::t().recog_read_f1,
                        &[
                            ("n", &kept.to_string()),
                            ("f1", &format!("{:.2}", score.f1)),
                        ],
                    );
                    self.score = Some(score);
                }
                self.place_kept(&recognition.kept);
                self.recognition = Some(recognition);
                self.measure_steps();
                if fresh {
                    self.stale = false;
                }
                self.error = None;
            }
            Err(err) => {
                self.error = Some(format!("{err} Train again."));
                self.status = i18n::t().recog_not_read.into();
                self.clear_steps();
            }
        }
    }

    fn stamp_holes(&mut self) {
        let n = stamp_truth_holes(
            self.strip.width,
            self.strip.height,
            &self.scale,
            us_per_px(&self.strip, &self.scale),
            &self.truth,
            &mut self.labels,
        );
        self.recount();
        self.dirty = true;
        self.note_labels_changed();
        if let Some(x) = self.first_labelled_x() {
            self.view.origin_x_mm = (f64::from(x) - 40.0).max(0.0);
            self.clamp_view();
            self.dirty = true;
        }
        self.status = i18n::fill(i18n::t().recog_stamped, &[("n", &n.to_string())]);
    }

    fn first_labelled_x(&self) -> Option<u32> {
        let width = self.strip.width as usize;
        if width == 0 {
            return None;
        }
        let mut best = None;
        for (index, label) in self.labels.iter().enumerate() {
            if *label == LABEL_NONE {
                continue;
            }
            let x = (index % width) as u32;
            best = Some(best.map_or(x, |found: u32| found.min(x)));
            if best == Some(0) {
                break;
            }
        }
        best
    }

    fn fill_paper(&mut self) {
        let n = fill_unmarked_tracks(
            self.strip.width,
            self.strip.height,
            &self.scale,
            &mut self.labels,
        );
        self.recount();
        self.dirty = true;
        self.note_labels_changed();
        self.status = i18n::fill(i18n::t().recog_marked, &[("n", &n.to_string())]);
    }

    fn clear_labels(&mut self) {
        self.labels.fill(LABEL_NONE);
        self.recount();
        self.prediction = None;
        self.clear_steps();
        self.recognition = None;
        self.score = None;
        self.fit = None;
        self.stale = false;
        self.error = None;
        self.dirty = true;
        self.last_paint = None;
        self.status = i18n::t().recog_cleared.into();
    }

    fn note_labels_changed(&mut self) {
        if self.recognition.is_some() {
            self.stale = true;
        }
    }

    fn side(&mut self, ui: &mut egui::Ui) {
        let text = i18n::t();
        editor_ui::tab_bar(ui, |tabs| {
            for (step, icon, label) in [
                (Step::Picture, crate::icons::FILM, text.recog_picture),
                (Step::Scale, crate::icons::MUSICAL_SCALE, text.recog_scale),
                (Step::Labels, crate::icons::CREATE, text.recog_labels),
                (Step::Train, crate::icons::MODEL, text.recog_train),
                (Step::Book, crate::icons::BOOK, text.recog_book),
            ] {
                if tabs.tab(self.step == step, icon, label).clicked() {
                    self.step = step;
                }
            }
        });
        ui.add_space(f32::from(theme::SPACE_LG));
        match self.step {
            Step::Picture => self.picture_section(ui),
            Step::Scale => self.scale_section(ui),
            Step::Labels => self.label_section(ui),
            Step::Train => {
                self.train_section(ui);
                ui.add_space(f32::from(theme::SPACE_LG));
                self.result_section(ui);
            }
            Step::Book => self.book_section(ui),
        }
    }

    fn picture_section(&mut self, ui: &mut egui::Ui) {
        let tiles = self.strip.tiles;
        let name = self.image_name.clone();
        let scale_name = self.scale.name().to_string();
        let tracks = self.scale.tracks().len();
        let width = self.strip.width;
        let height = self.strip.height;
        let truth_here = self.truth_here;
        let has_truth = !self.truth.is_empty();
        let idle = self.idle();
        let mut choice = self.carton.unwrap_or(usize::MAX);
        section(
            ui,
            i18n::t().recog_picture,
            i18n::t().recog_picture_hint,
            |ui| {
                let open = ui
                    .add_enabled(idle, egui::Button::new(i18n::t().recog_open_image))
                    .on_hover_text(i18n::t().recog_open_image_hover)
                    .on_disabled_hover_text(i18n::t().recog_wait);
                if open.clicked() {
                    self.open_bookimage();
                }
                if !self.has_picture {
                    ui.label(i18n::t().recog_open_first);
                    return;
                }
                if self.test_cartons {
                    ui.label(i18n::t().recog_carton);
                    if idle {
                        egui::ComboBox::from_id_salt("carton")
                            .selected_text(
                                self.carton
                                    .and_then(|index| {
                                        test_cartons().get(index).map(|carton| carton.name)
                                    })
                                    .unwrap_or(name.as_str()),
                            )
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for (index, carton) in test_cartons().iter().enumerate() {
                                    if ui
                                        .selectable_value(&mut choice, index, carton.name)
                                        .clicked()
                                        && Some(index) != self.carton
                                    {
                                        self.pending_carton = Some(index);
                                    }
                                }
                            });
                    } else {
                        ui.add_enabled(false, egui::Button::new(name.as_str()))
                            .on_disabled_hover_text(i18n::t().recog_wait);
                    }
                }
                ui.label(i18n::fill(
                    i18n::t().recog_carton_line,
                    &[
                        ("name", name.as_str()),
                        ("scale", scale_name.as_str()),
                        ("n", &tracks.to_string()),
                    ],
                ));
                ui.label(i18n::fill(
                    i18n::t().recog_joined,
                    &[
                        ("tiles", &tiles.to_string()),
                        ("width", &width.to_string()),
                        ("height", &height.to_string()),
                    ],
                ));
                if has_truth {
                    ui.label(i18n::fill(
                        i18n::t().recog_truth_holes,
                        &[("n", &truth_here.to_string())],
                    ));
                } else {
                    ui.label(i18n::t().recog_no_truth);
                }
                let mut end_to_start = self.end_to_start;
                let turned = ui
                    .add_enabled(
                        idle,
                        egui::Checkbox::new(&mut end_to_start, i18n::t().recog_end_to_start),
                    )
                    .on_hover_text(i18n::t().recog_end_to_start_hover)
                    .on_disabled_hover_text(i18n::t().recog_wait);
                if turned.changed() && end_to_start != self.end_to_start {
                    self.turn_strip();
                }
            },
        );
        if let Some(index) = self.pending_carton.take() {
            self.open_carton(index);
        }
    }

    fn label_section(&mut self, ui: &mut egui::Ui) {
        if !self.has_picture {
            section(
                ui,
                i18n::t().recog_labels,
                i18n::t().recog_labels_hint,
                |ui| {
                    ui.label(i18n::t().recog_open_first);
                },
            );
            return;
        }
        let idle = self.idle();
        let brush = self.brush;
        let hole_px = self.hole_px;
        let paper_px = self.paper_px;
        let truth_here = self.truth_here;
        let has_truth = !self.truth.is_empty();
        section(
            ui,
            i18n::t().recog_labels,
            i18n::t().recog_labels_hint,
            |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (mode, label) in [
                        (Brush::Hole, i18n::t().recog_hole),
                        (Brush::Paper, i18n::t().recog_paper),
                        (Brush::Erase, i18n::t().recog_erase),
                    ] {
                        let response =
                            ui.add_enabled(idle, egui::Button::new(label).selected(brush == mode));
                        if response.clicked() {
                            self.brush = mode;
                            self.view_tool = ViewTool::Paint;
                        }
                        if !idle {
                            response.on_disabled_hover_text(i18n::t().recog_wait);
                        }
                    }
                });
                ui.label(i18n::t().recog_brush);
                let mut radius = self.brush_px as i32;
                ui.add(egui::Slider::new(&mut radius, 1..=40));
                self.brush_px = radius as u32;
                ui.label(i18n::fill(
                    i18n::t().recog_hole_px,
                    &[("n", &hole_px.to_string())],
                ));
                ui.label(i18n::fill(
                    i18n::t().recog_paper_px,
                    &[("n", &paper_px.to_string())],
                ));
                let stamp = ui
                    .add_enabled(
                        idle && truth_here > 0,
                        egui::Button::new(i18n::t().recog_stamp),
                    )
                    .on_disabled_hover_text(if !idle {
                        i18n::t().recog_wait
                    } else if !has_truth {
                        i18n::t().recog_no_truth
                    } else {
                        i18n::t().recog_no_truth_here
                    });
                if stamp.clicked() {
                    self.stamp_holes();
                }
                let fill = ui
                    .add_enabled(idle, egui::Button::new(i18n::t().recog_fill))
                    .on_disabled_hover_text(i18n::t().recog_wait);
                if fill.clicked() {
                    self.fill_paper();
                }
                ui.add_space(f32::from(theme::SPACE_LG));
                let clear = danger_button(
                    ui,
                    idle && (hole_px > 0 || paper_px > 0),
                    i18n::t().recog_clear,
                )
                .on_disabled_hover_text(if !idle {
                    i18n::t().recog_wait
                } else {
                    i18n::t().recog_no_labels
                });
                if clear.clicked() {
                    self.clear_labels();
                }
            },
        );
    }

    fn scale_section(&mut self, ui: &mut egui::Ui) {
        let idle = self.idle();
        let inverted = self.scale.preferred_viewed_inverted();
        let has_list = !self.repository.is_empty();
        section(
            ui,
            i18n::t().recog_scale,
            i18n::t().recog_scale_hint,
            |ui| {
                if has_list {
                    ui.label(i18n::t().recog_instrument);
                    let selected = self
                        .scale_choice
                        .and_then(|index| self.repository.get(index).map(|item| item.label.clone()))
                        .unwrap_or_else(|| i18n::t().recog_from_book.to_string());
                    if idle {
                        let mut unpin = false;
                        let mut pick = None;
                        egui::ComboBox::from_id_salt("scale")
                            .selected_text(selected)
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(!self.scale_pinned, i18n::t().recog_from_book)
                                    .clicked()
                                    && self.scale_pinned
                                {
                                    unpin = true;
                                }
                                for (index, item) in self.repository.iter().enumerate() {
                                    if ui
                                        .selectable_label(
                                            self.scale_choice == Some(index),
                                            &item.label,
                                        )
                                        .clicked()
                                        && self.scale_choice != Some(index)
                                    {
                                        pick = Some(index);
                                    }
                                }
                            });
                        if unpin {
                            self.scale_pinned = false;
                            self.scale_choice = None;
                            if let Some(index) = self.carton {
                                self.pending_carton = Some(index);
                            }
                        }
                        if let Some(index) = pick {
                            if let Some(scale) =
                                self.repository.get(index).map(|item| item.scale.clone())
                            {
                                self.scale_choice = Some(index);
                                self.scale_pinned = true;
                                self.adopt_scale(scale);
                            }
                        }
                    } else {
                        ui.add_enabled(false, egui::Button::new(selected))
                            .on_disabled_hover_text(i18n::t().recog_wait);
                    }
                }
                let open = ui
                    .add_enabled(idle, egui::Button::new(i18n::t().recog_open_gamme))
                    .on_disabled_hover_text(i18n::t().recog_wait);
                if open.clicked() {
                    self.open_scale_file();
                }
                crate::instrument_pick::facts(ui, &self.scale, true);
                let mut flipped = inverted;
                let check = ui
                    .add_enabled(
                        idle,
                        egui::Checkbox::new(&mut flipped, i18n::t().recog_inverted),
                    )
                    .on_disabled_hover_text(i18n::t().recog_wait);
                if check.changed() && flipped != inverted {
                    match set_view_inverted(self.scale.clone(), flipped) {
                        Ok(scale) => self.adopt_scale(scale),
                        Err(err) => self.error = Some(format!("{err}")),
                    }
                }
            },
        );
    }

    fn book_section(&mut self, ui: &mut egui::Ui) {
        let idle = self.idle();
        let editing = self.edit_holes;
        let holes = self.book.hole_count();
        let can_undo = idle && !self.undo.is_empty();
        section(ui, i18n::t().recog_book, i18n::t().recog_book_hint, |ui| {
            let edit = ui
                .add_enabled(
                    idle,
                    egui::Button::new(i18n::t().recog_edit).selected(editing),
                )
                .on_disabled_hover_text(i18n::t().recog_wait);
            if edit.clicked() {
                self.edit_holes = !self.edit_holes;
                if self.edit_holes {
                    self.view_tool = ViewTool::Paint;
                }
                self.gesture = None;
                self.last_paint = None;
            }
            ui.label(i18n::fill(
                i18n::t().recog_holes_in_book,
                &[("n", &holes.to_string())],
            ));
            ui.add_space(f32::from(theme::SPACE_MD));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_SM);
                let save = primary_button(ui, idle, i18n::t().recog_save)
                    .on_disabled_hover_text(i18n::t().recog_wait);
                if save.clicked() {
                    self.save_book_file();
                }
                if self.embedded {
                    let can_open = idle && holes > 0;
                    let open = editor_ui::enabled_command(
                        ui,
                        can_open,
                        crate::icons::BOOK,
                        i18n::t().recog_open_studio,
                    );
                    let open = if !idle {
                        open.on_disabled_hover_text(i18n::t().recog_wait)
                    } else if holes == 0 {
                        open.on_disabled_hover_text(i18n::t().recog_open_studio_empty)
                            .on_hover_text(i18n::t().recog_open_studio_empty)
                    } else {
                        open.on_hover_text(i18n::t().recog_open_studio_hover)
                    };
                    if open.clicked() {
                        self.request_studio();
                    }
                }
                let undo = ui
                    .add_enabled(can_undo, egui::Button::new(i18n::t().edit_undo))
                    .on_disabled_hover_text(if !idle {
                        i18n::t().recog_wait
                    } else {
                        i18n::t().recog_nothing_undo
                    });
                if undo.clicked() {
                    self.undo_book();
                }
            });
        });
    }

    fn train_section(&mut self, ui: &mut egui::Ui) {
        let idle = self.idle();
        let can_train = idle && self.has_picture && self.hole_px > 0 && self.paper_px > 0;
        let why = if !idle {
            i18n::t().recog_wait
        } else if !self.has_picture {
            i18n::t().recog_open_first
        } else {
            i18n::t().recog_need_labels
        };
        section(
            ui,
            i18n::t().recog_train,
            i18n::t().recog_train_hint,
            |ui| {
                if let Some(error) = &self.error {
                    error_plate(ui, error);
                    ui.add_space(f32::from(theme::SPACE_SM));
                }
                ui.label(i18n::t().recog_model);
                let mut choice = self.model_choice;
                let idle_choice = ui
                    .add_enabled_ui(idle, |ui| {
                        egui::ComboBox::from_id_salt("recog-model")
                            .selected_text(model_name(choice))
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for kind in ModelChoice::ALL {
                                    ui.selectable_value(&mut choice, kind, model_name(kind))
                                        .on_hover_text(model_hover(kind));
                                }
                            })
                            .response
                    })
                    .response
                    .on_disabled_hover_text(i18n::t().recog_wait);
                if idle_choice.enabled() && choice != self.model_choice {
                    self.select_model(choice);
                }
                ui.label(i18n::t().recog_epochs);
                let mut epochs = self.epochs as i32;
                ui.add(egui::Slider::new(&mut epochs, 1..=80));
                self.epochs = epochs as u32;
                ui.label(i18n::t().recog_rate);
                ui.add(
                    egui::Slider::new(&mut self.learning_rate, 0.05..=1.0)
                        .max_decimals(2)
                        .min_decimals(2),
                );
                ui.add_space(f32::from(theme::SPACE_MD));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_SM);
                    let train = primary_button(ui, can_train, i18n::t().recog_train_read)
                        .on_disabled_hover_text(why);
                    if train.clicked() {
                        self.start_train();
                    }
                    let stop = ui
                        .add_enabled(!self.idle(), egui::Button::new(i18n::t().recog_stop))
                        .on_disabled_hover_text(i18n::t().recog_nothing_running);
                    if stop.clicked() {
                        self.stop();
                    }
                });
            },
        );
    }

    fn result_section(&mut self, ui: &mut egui::Ui) {
        section(
            ui,
            i18n::t().recog_result,
            i18n::t().recog_result_hint,
            |ui| {
                let has_read = self.prediction.is_some();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = f32::from(theme::SPACE_XS);
                    let text = i18n::t();
                    for (layer, label, hover) in [
                        (
                            ReadLayer::Pixels,
                            text.recog_layer_pixels,
                            text.recog_pixels_hover,
                        ),
                        (
                            ReadLayer::Tracks,
                            text.recog_layer_tracks,
                            text.recog_tracks_hover,
                        ),
                        (
                            ReadLayer::Holes,
                            text.recog_layer_holes,
                            text.recog_holes_hover,
                        ),
                    ] {
                        let response = ui
                            .add_enabled(
                                has_read,
                                egui::Button::new(label).selected(self.read_layer == layer),
                            )
                            .on_hover_text(hover)
                            .on_disabled_hover_text(text.recog_train_prompt);
                        if response.clicked() && self.read_layer != layer {
                            self.read_layer = layer;
                            self.dirty = true;
                        }
                    }
                });
                if has_read {
                    ui.label(i18n::fill(
                        i18n::t().recog_pixels_above,
                        &[("n", &self.pixels_above.to_string())],
                    ));
                    ui.label(i18n::fill(
                        i18n::t().recog_tracks_above,
                        &[("n", &self.track_columns.to_string())],
                    ));
                }
                ui.label(i18n::t().recog_decision);
                let decision = self.decision;
                ui.add(egui::Slider::new(&mut self.decision, 0.0..=255.0).max_decimals(0));
                ui.label(i18n::t().recog_minimum);
                let min_mm = self.min_mm;
                ui.add(
                    egui::Slider::new(&mut self.min_mm, 0.0..=10.0)
                        .step_by(0.1)
                        .max_decimals(1),
                );
                if self.decision != decision || self.min_mm != min_mm {
                    self.reread();
                }
                if self
                    .recognition
                    .as_ref()
                    .is_some_and(|recognition| recognition.found.is_empty())
                    && self.prediction.is_some()
                {
                    ui.label(i18n::t().recog_no_column);
                }
                if self.fit.is_none() && self.recognition.is_none() {
                    ui.label(i18n::t().recog_train_prompt);
                } else {
                    if self.stale {
                        ui.label(i18n::t().recog_stale);
                        ui.add_space(f32::from(theme::SPACE_SM));
                    }
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            if let Some(score) = &self.score {
                                ui.label(
                                    egui::RichText::new(i18n::fill(
                                        i18n::t().recog_f1,
                                        &[("value", &format!("{:.2}", score.f1))],
                                    ))
                                    .strong(),
                                );
                                let precision = format!("{:.2}", score.precision);
                                let recall = format!("{:.2}", score.recall);
                                let matched = i18n::fill(
                                    i18n::t().recog_of,
                                    &[
                                        ("matched", &score.matched.to_string()),
                                        ("truth", &score.truth.to_string()),
                                    ],
                                );
                                let length = match score.median_abs_mm {
                                    Some(mm) => format!("{mm:.2} mm"),
                                    None => "—".into(),
                                };
                                egui::Grid::new("score").num_columns(2).show(ui, |ui| {
                                    ui.label(i18n::t().recog_precision);
                                    ui.label(precision);
                                    ui.end_row();
                                    ui.label(i18n::t().recog_recall);
                                    ui.label(recall);
                                    ui.end_row();
                                    ui.label(i18n::t().recog_matched);
                                    ui.label(matched);
                                    ui.end_row();
                                    ui.label(i18n::t().recog_median);
                                    ui.label(length);
                                    ui.end_row();
                                });
                            } else if self.recognition.is_some() {
                                ui.label(i18n::t().recog_no_truth);
                            }
                            if let Some(recognition) = &self.recognition {
                                ui.label(i18n::fill(
                                    i18n::t().recog_found_kept,
                                    &[
                                        ("found", &recognition.found.len().to_string()),
                                        ("kept", &recognition.kept.len().to_string()),
                                    ],
                                ));
                            }
                        });
                        if let Some(fit) = &self.fit {
                            ui.vertical(|ui| {
                                ui.label(i18n::fill(
                                    i18n::t().recog_loss,
                                    &[
                                        ("start", &format!("{:.3}", fit.loss_start)),
                                        ("end", &format!("{:.3}", fit.loss_end)),
                                    ],
                                ));
                                ui.label(i18n::fill(
                                    i18n::t().recog_fit_pixels,
                                    &[
                                        ("holes", &fit.hole_samples.to_string()),
                                        ("paper", &fit.paper_samples.to_string()),
                                    ],
                                ));
                                loss_plot(ui, &fit.losses);
                            });
                        }
                    });
                }
                if self.test_cartons {
                    ui.add_space(f32::from(theme::SPACE_MD));
                    let can_score = self.model.is_some() && self.idle();
                    let score_all = ui
                        .add_enabled(can_score, egui::Button::new(i18n::t().recog_score_all))
                        .on_disabled_hover_text(if self.idle() {
                            i18n::t().recog_train_prompt
                        } else {
                            i18n::t().recog_wait
                        });
                    if score_all.clicked() {
                        self.set_scores.clear();
                        self.phase = Phase::Scoring { next: 0 };
                    }
                    if !self.set_scores.is_empty() {
                        let values: Vec<f64> =
                            self.set_scores.iter().filter_map(|row| row.f1).collect();
                        if !values.is_empty() {
                            let mean = values.iter().sum::<f64>() / values.len() as f64;
                            ui.label(
                                egui::RichText::new(i18n::fill(
                                    i18n::t().recog_set_f1,
                                    &[("value", &format!("{mean:.2}"))],
                                ))
                                .strong(),
                            );
                        }
                        ui.label(i18n::t().recog_set_name);
                        for row in &self.set_scores {
                            ui.label(format!("{}   {}", row.detail, row.name));
                        }
                    }
                }
            },
        );
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_rect_before_wrap();
        let rect = egui::Rect::from_min_size(
            avail.min,
            egui::vec2(avail.width().max(1.0), avail.height().max(1.0)),
        );
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        self.shown_w = rect.width().max(1.0);
        self.shown_h = rect.height().max(1.0);
        if !self.has_picture {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                i18n::t().recog_open_first,
                egui::FontId::proportional(16.0),
                theme::TEXT,
            );
            return;
        }
        if self.fit_view {
            self.view.px_per_mm =
                fit_height_px_per_mm(f64::from(self.shown_h), f64::from(self.strip.height), 0.0);
            self.view.origin_y_mm = 0.0;
            self.fit_view = false;
            self.dirty = true;
        }
        self.clamp_view();
        self.handle_view(ui, &response, rect);
        self.place_crop();
        if self.view_tool == ViewTool::Paint {
            self.paint_from(ui, &response, rect);
        }
        if self.dirty || self.texture.is_none() {
            self.upload(ui.ctx());
        }
        if let Some(texture) = &self.texture {
            if let Some(image_rect) = self.image_rect(rect) {
                // Clip to the canvas. The rectangle itself stays at px_per_mm,
                // so a wider window reveals more of the strip instead of stretching it.
                ui.painter().with_clip_rect(rect).image(
                    texture.id(),
                    image_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
        }
        ui.painter().rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0, theme::STROKE),
            egui::StrokeKind::Inside,
        );
        if self.read_layer == ReadLayer::Holes {
            self.paint_book_holes(ui.painter(), rect);
        }
        self.paint_track_bounds(ui.painter(), rect);
        self.paint_zoom_box(ui.painter(), rect);
    }

    fn place_crop(&mut self) {
        let next = visible_crop(
            self.view.origin_x_mm,
            self.view.origin_y_mm,
            self.view.px_per_mm,
            self.shown_w,
            self.shown_h,
            self.strip.width,
            self.strip.height,
        );
        if next != (self.crop_x, self.crop_y, self.crop_w, self.crop_h) {
            (self.crop_x, self.crop_y, self.crop_w, self.crop_h) = next;
            self.dirty = true;
        }
    }

    fn image_rect(&self, rect: egui::Rect) -> Option<egui::Rect> {
        let image = strip_image_rect(
            self.view,
            rect.min,
            self.crop_x,
            self.crop_y,
            self.crop_w,
            self.crop_h,
        );
        image.intersects(rect).then_some(image)
    }

    fn handle_view(&mut self, ui: &egui::Ui, response: &egui::Response, rect: egui::Rect) {
        if response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            if scroll.abs() > 0.0 {
                if let Some(pos) = response.hover_pos() {
                    let local = pos - rect.min;
                    let factor = (f64::from(scroll) * 0.001).exp();
                    zoom_about(
                        &mut self.view,
                        f64::from(local.x),
                        f64::from(local.y),
                        factor,
                    );
                    self.clamp_view();
                    self.dirty = true;
                }
            }
        }
        let panning = response.dragged_by(egui::PointerButton::Middle)
            || (self.view_tool == ViewTool::Pan
                && response.dragged_by(egui::PointerButton::Primary));
        if panning {
            let delta = response.drag_delta();
            let scale = self.view.px_per_mm.max(1e-6);
            self.view.origin_x_mm -= f64::from(delta.x) / scale;
            self.view.origin_y_mm -= f64::from(delta.y) / scale;
            self.clamp_view();
            self.last_paint = None;
            self.zoom_drag = None;
            self.dirty = true;
            return;
        }
        if self.view_tool == ViewTool::Zoom {
            self.zoom_pointer(ui, response, rect);
        }
    }

    fn zoom_pointer(&mut self, ui: &egui::Ui, response: &egui::Response, rect: egui::Rect) {
        if response.drag_started() {
            if let Some((x, y)) = self.source_at(rect, response.interact_pointer_pos()) {
                self.zoom_drag = Some(ZoomDrag {
                    x0: x,
                    y0: y,
                    x1: x,
                    y1: y,
                });
            }
        }
        if response.dragged() {
            if let Some((x, y)) = self.source_at(rect, response.interact_pointer_pos()) {
                if let Some(drag) = &mut self.zoom_drag {
                    drag.x1 = x;
                    drag.y1 = y;
                }
            }
        }
        if response.drag_stopped() {
            let Some(drag) = self.zoom_drag.take() else {
                return;
            };
            let shift = ui.input(|input| input.modifiers.shift);
            zoom_box(
                &mut self.view,
                (drag.x0, drag.y0, drag.x1, drag.y1),
                (f64::from(rect.width()), f64::from(rect.height())),
                shift,
            );
            self.clamp_view();
            self.dirty = true;
        }
    }

    fn paint_zoom_box(&self, painter: &egui::Painter, rect: egui::Rect) {
        let Some(drag) = &self.zoom_drag else {
            return;
        };
        let (x0, y0) = self.view.mm_to_screen(drag.x0, drag.y0);
        let (x1, y1) = self.view.mm_to_screen(drag.x1, drag.y1);
        let box_rect = egui::Rect::from_two_pos(
            rect.min + egui::vec2(x0 as f32, y0 as f32),
            rect.min + egui::vec2(x1 as f32, y1 as f32),
        );
        painter.rect_stroke(
            box_rect,
            0.0,
            egui::Stroke::new(1.0, theme::ACCENT),
            egui::StrokeKind::Inside,
        );
    }

    fn source_at(&self, rect: egui::Rect, pos: Option<egui::Pos2>) -> Option<(f64, f64)> {
        let pos = pos?;
        if !rect.contains(pos) {
            return None;
        }
        let local = pos - rect.min;
        Some(
            self.view
                .screen_to_mm(f64::from(local.x), f64::from(local.y)),
        )
    }

    fn pixel_of(&self, rect: egui::Rect, pos: Option<egui::Pos2>) -> Option<(i32, i32)> {
        let (x, y) = self.source_at(rect, pos)?;
        let x = x.floor() as i32;
        let y = y.floor() as i32;
        if x < 0 || y < 0 || x >= self.strip.width as i32 || y >= self.strip.height as i32 {
            return None;
        }
        Some((x, y))
    }

    fn edit_pointer(&mut self, response: &egui::Response, rect: egui::Rect) {
        if response.drag_started() {
            if let Some((x, y)) = self.pixel_of(rect, response.interact_pointer_pos()) {
                self.begin_gesture(x, y);
            }
        }
        if response.dragged() {
            if let Some((x, y)) = self.pixel_of(rect, response.interact_pointer_pos()) {
                self.drag_gesture(x, y);
            }
        }
        if response.drag_stopped() {
            self.finish_gesture();
        }
    }

    fn begin_gesture(&mut self, x: i32, y: i32) {
        let holes = self.book.holes();
        let us = us_per_px(&self.strip, &self.scale);
        let hit = hole_at_pixel(
            &self.scale,
            &holes,
            x.max(0) as u32,
            y.max(0) as u32,
            self.strip.width,
            self.strip.height,
            us,
        );
        if let Some(id) = hit {
            if let Some(origin) = self.book.hole(id).copied() {
                self.selected = Some(id);
                self.gesture = Some(HoleGesture::Move {
                    id,
                    origin,
                    grab_x: x,
                });
                return;
            }
        }
        self.selected = None;
        self.gesture = Some(HoleGesture::Create {
            x0: x,
            y0: y,
            x1: x,
        });
    }

    fn drag_gesture(&mut self, x: i32, y: i32) {
        let us = us_per_px(&self.strip, &self.scale);
        if !(us.is_finite() && us > 0.0) {
            return;
        }
        match self.gesture {
            Some(HoleGesture::Move { id, origin, grab_x }) => {
                let start_px = (origin.start.0 as f64 / us) + f64::from(x - grab_x);
                let start_px = if start_px.is_finite() {
                    start_px.max(0.0)
                } else {
                    0.0
                };
                let track = track_at_row(&self.scale, y.max(0) as u32, self.strip.height)
                    .unwrap_or(origin.track);
                let hole = Hole::new(track, TimeUs((start_px * us) as i64), origin.length);
                let _ = self.book.replace_hole(id, hole);
            }
            Some(HoleGesture::Create { x0, y0, .. }) => {
                self.gesture = Some(HoleGesture::Create { x0, y0, x1: x });
            }
            None => {}
        }
    }

    fn finish_gesture(&mut self) {
        match self.gesture.take() {
            Some(HoleGesture::Move { id, origin, .. }) => {
                let Some(current) = self.book.hole(id).copied() else {
                    return;
                };
                if current != origin {
                    self.push_undo(Edit::ReplaceHoles {
                        holes: vec![(id, origin, current)],
                    });
                    self.status = i18n::fill(
                        i18n::t().recog_moved,
                        &[("n", &self.book.hole_count().to_string())],
                    );
                }
            }
            Some(HoleGesture::Create { x0, y0, x1, .. }) => self.commit_new_hole(x0, y0, x1),
            None => {}
        }
    }

    fn commit_new_hole(&mut self, x0: i32, y0: i32, x1: i32) {
        let Some(track) = track_at_row(&self.scale, y0.max(0) as u32, self.strip.height) else {
            self.status = i18n::t().recog_not_track.into();
            return;
        };
        let left = x0.min(x1).max(0) as u32;
        let right = (x0.max(x1).max(0) as u32).min(self.strip.width);
        if right <= left {
            return;
        }
        let us = us_per_px(&self.strip, &self.scale);
        if !(us.is_finite() && us > 0.0) {
            return;
        }
        let hole = Hole::new(
            track,
            TimeUs((f64::from(left) * us) as i64),
            TimeUs((f64::from(right - left) * us) as i64),
        );
        match self.book.add_hole(hole) {
            Ok(id) => {
                self.push_undo(Edit::AddHoles {
                    holes: vec![(id, hole)],
                });
                self.selected = Some(id);
                self.status = i18n::fill(
                    i18n::t().recog_added,
                    &[("n", &self.book.hole_count().to_string())],
                );
            }
            Err(err) => self.error = Some(format!("{err}")),
        }
    }

    fn track_column_on(&self, x: u32, y: u32) -> bool {
        let track = self.slot_row.get(y as usize).copied().unwrap_or(u16::MAX);
        if track == u16::MAX {
            return false;
        }
        let tracks = self.scale.tracks().len();
        if tracks == 0 {
            return false;
        }
        self.slot_on
            .get(x as usize * tracks + track as usize)
            .copied()
            .unwrap_or(false)
    }

    /// Track-width edges of the scale, on every view, so the photograph can be checked against the tracks.
    fn paint_track_bounds(&self, painter: &egui::Painter, rect: egui::Rect) {
        let height = self.strip.height;
        if height == 0 {
            return;
        }
        let mut edges = Vec::new();
        for index in 0..self.scale.tracks().len() {
            let track = TrackIndex(u16::try_from(index).unwrap_or(u16::MAX));
            let Some((start, end)) = track_band_percent(&self.scale, track, BandKind::TrackWidth)
            else {
                continue;
            };
            let Some(rows) = band_rows(start, end, height) else {
                continue;
            };
            edges.push(rows.start);
            edges.push(rows.end.saturating_add(1).min(height));
        }
        edges.sort_unstable();
        edges.dedup();
        let light = egui::Stroke::new(1.0, TRACK_BOUND_LIGHT);
        let dark = egui::Stroke::new(1.0, TRACK_BOUND_DARK);
        for y in edges {
            let (_, sy) = self.view.mm_to_screen(0.0, f64::from(y));
            let screen_y = rect.min.y + sy as f32;
            if screen_y < rect.min.y - 1.0 || screen_y > rect.max.y + 1.0 {
                continue;
            }
            let left = egui::pos2(rect.min.x, screen_y);
            let right = egui::pos2(rect.max.x, screen_y);
            painter.line_segment([left, right], dark);
            painter.line_segment(
                [
                    egui::pos2(rect.min.x, screen_y - 1.0),
                    egui::pos2(rect.max.x, screen_y - 1.0),
                ],
                light,
            );
        }
    }

    fn paint_book_holes(&self, painter: &egui::Painter, rect: egui::Rect) {
        let us = us_per_px(&self.strip, &self.scale);
        for (id, hole) in self.book.holes() {
            self.stroke_hole(painter, rect, &hole, us, self.selected == Some(id));
        }
        if let Some(HoleGesture::Create { x0, y0, x1, .. }) = self.gesture {
            if let Some(track) = track_at_row(&self.scale, y0.max(0) as u32, self.strip.height) {
                let left = x0.min(x1).max(0) as u32;
                let right = x0.max(x1).max(0) as u32;
                if right > left {
                    let hole = Hole::new(
                        track,
                        TimeUs((f64::from(left) * us) as i64),
                        TimeUs((f64::from(right - left) * us) as i64),
                    );
                    self.stroke_hole(painter, rect, &hole, us, true);
                }
            }
        }
    }

    fn stroke_hole(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        hole: &Hole,
        us: f64,
        selected: bool,
    ) {
        let Some((x0, x1, y0, y1)) =
            hole_bounds(hole, &self.scale, self.strip.width, self.strip.height, us)
        else {
            return;
        };
        let (sx0, sy0) = self.view.mm_to_screen(f64::from(x0), f64::from(y0));
        let (sx1, sy1) = self.view.mm_to_screen(
            f64::from(x1.saturating_add(1)),
            f64::from(y1.saturating_add(1)),
        );
        let hole_rect = egui::Rect::from_min_max(
            rect.min + egui::vec2(sx0 as f32, sy0 as f32),
            rect.min + egui::vec2(sx1 as f32, sy1 as f32),
        );
        let hole_rect = hole_rect.intersect(rect);
        if !hole_rect.is_positive() {
            return;
        }
        painter.rect_filled(
            hole_rect,
            0.0,
            egui::Color32::from_rgba_unmultiplied(210, 150, 20, 70),
        );
        let width = if selected { 2.5 } else { 1.5 };
        painter.rect_stroke(
            hole_rect,
            0.0,
            egui::Stroke::new(width, READ_INK),
            egui::StrokeKind::Inside,
        );
    }

    fn paint_from(&mut self, _ui: &egui::Ui, response: &egui::Response, rect: egui::Rect) {
        if !self.idle() || response.dragged_by(egui::PointerButton::Middle) {
            self.last_paint = None;
            return;
        }
        if self.edit_holes {
            self.edit_pointer(response, rect);
            return;
        }
        let primary = response.dragged_by(egui::PointerButton::Primary)
            || response.clicked_by(egui::PointerButton::Primary);
        let painting = primary;
        if painting {
            if let Some((x, y)) = self.pixel_of(rect, response.interact_pointer_pos()) {
                let class = match self.brush {
                    Brush::Hole => LABEL_HOLE,
                    Brush::Paper => LABEL_PAPER,
                    Brush::Erase => LABEL_NONE,
                };
                if let Some((px, py)) = self.last_paint {
                    paint_line(
                        &mut self.labels,
                        self.strip.width,
                        self.strip.height,
                        px,
                        py,
                        x,
                        y,
                        self.brush_px,
                        class,
                    );
                } else {
                    paint_disk(
                        &mut self.labels,
                        self.strip.width,
                        self.strip.height,
                        x,
                        y,
                        self.brush_px,
                        class,
                    );
                }
                self.last_paint = Some((x, y));
                self.dirty = true;
                self.note_labels_changed();
                self.recount();
            }
        }
        if response.drag_stopped() || response.clicked() {
            self.last_paint = None;
        }
    }

    fn upload(&mut self, ctx: &egui::Context) {
        let image = self.compose();
        match &mut self.texture {
            Some(texture) => texture.set(image, egui::TextureOptions::NEAREST),
            None => {
                self.texture = Some(ctx.load_texture("tile", image, egui::TextureOptions::NEAREST));
            }
        }
        self.dirty = false;
    }

    fn compose(&self) -> egui::ColorImage {
        let origin_x = self.crop_x.max(0) as u32;
        let origin_y = self.crop_y.max(0) as u32;
        let tile_w = self.crop_w.max(1);
        let height = self.crop_h.max(1);
        let mut rgba = Vec::with_capacity((tile_w * height * 4) as usize);
        for row in 0..height {
            for col in 0..tile_w {
                let x = origin_x + col;
                let y = origin_y + row;
                let src = (y * self.strip.width + x) as usize;
                let gray = self.shown_gray(self.strip.gray.get(src).copied().unwrap_or(0));
                let (mut r, mut g, mut b) = (gray, gray, gray);
                match self.read_layer {
                    ReadLayer::Pixels => {
                        if self
                            .prediction
                            .as_ref()
                            .and_then(|mask| mask.get(src).copied())
                            .is_some_and(|value| f64::from(value) > self.decision)
                        {
                            let ink = PRED_INK.to_array();
                            r = mix(gray, ink[0], 0.75);
                            g = mix(gray, ink[1], 0.75);
                            b = mix(gray, ink[2], 0.75);
                        }
                    }
                    ReadLayer::Tracks => {
                        if self.track_column_on(x, y) {
                            let ink = TRACK_INK.to_array();
                            r = mix(gray, ink[0], 0.7);
                            g = mix(gray, ink[1], 0.7);
                            b = mix(gray, ink[2], 0.7);
                        }
                    }
                    ReadLayer::Holes => {}
                }
                match self.labels.get(src).copied().unwrap_or(LABEL_NONE) {
                    LABEL_HOLE => {
                        let ink = HOLE_INK.to_array();
                        r = ink[0];
                        g = ink[1];
                        b = ink[2];
                    }
                    LABEL_PAPER => {
                        let ink = PAPER_INK.to_array();
                        r = ink[0];
                        g = ink[1];
                        b = ink[2];
                    }
                    _ => {}
                }
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        egui::ColorImage::from_rgba_unmultiplied([tile_w as usize, height as usize], &rgba)
    }

    fn shown_gray(&self, raw: u8) -> u8 {
        let span = (self.display_hi - self.display_lo).max(1.0);
        let t = (f32::from(raw) - self.display_lo) / span;
        (t.clamp(0.0, 1.0) * 255.0).round() as u8
    }
}

impl TrainerApp {
    /// Side controls and the carton. The binary and the studio window both call this.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.tick(&ctx);
        self.browse_keys(&ctx);
        self.book_keys(&ctx);
        let height = ui.available_height();
        let height = if height.is_finite() && height > 80.0 {
            height
        } else {
            720.0
        };
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(560.0);
                ui.set_height(height);
                egui::ScrollArea::vertical()
                    .id_salt("recog-side")
                    .show(ui, |ui| self.side(ui));
            });
            ui.vertical(|ui| {
                ui.set_height(height);
                self.view_toolbar(ui);
                ui.add_space(f32::from(theme::SPACE_SM));
                ui.label(&self.status);
                ui.add_space(f32::from(theme::SPACE_SM));
                self.canvas(ui);
            });
        });
    }

    fn view_toolbar(&mut self, ui: &mut egui::Ui) {
        let text = i18n::t();
        let labels = crate::preferences::current();
        editor_ui::toolbar(ui, "recognition-view", |bar| {
            bar.group(|ui| {
                let pan = editor_ui::tool_button(
                    ui,
                    self.view_tool == ViewTool::Pan,
                    crate::icons::PAN,
                    tool_word(labels.tool_labels, text.pan),
                );
                let pan = finish_tool(pan, labels.tool_labels, text.pan, text.tool_pan);
                if pan.clicked() {
                    self.view_tool = if self.view_tool == ViewTool::Pan {
                        ViewTool::Paint
                    } else {
                        ViewTool::Pan
                    };
                }
                let zoom = editor_ui::tool_button(
                    ui,
                    self.view_tool == ViewTool::Zoom,
                    crate::icons::ZOOM_BOX,
                    tool_word(labels.tool_labels, text.zoom),
                );
                let zoom = finish_tool(zoom, labels.tool_labels, text.zoom, text.tool_zoom);
                if zoom.clicked() {
                    self.view_tool = if self.view_tool == ViewTool::Zoom {
                        ViewTool::Paint
                    } else {
                        ViewTool::Zoom
                    };
                }
            });
            bar.group(|ui| {
                if editor_ui::command_button(
                    ui,
                    crate::icons::ZOOM_IN,
                    tool_word(labels.command_labels, text.zoom_in),
                )
                .clicked()
                {
                    self.view.px_per_mm = (self.view.px_per_mm * 1.25).clamp(0.05, 80.0);
                    self.clamp_view();
                    self.dirty = true;
                    self.status = text.zoomed_in.into();
                }
                if editor_ui::command_button(
                    ui,
                    crate::icons::ZOOM_OUT,
                    tool_word(labels.command_labels, text.zoom_out),
                )
                .clicked()
                {
                    self.view.px_per_mm = (self.view.px_per_mm / 1.25).clamp(0.05, 80.0);
                    self.clamp_view();
                    self.dirty = true;
                    self.status = text.zoomed_out.into();
                }
                if editor_ui::command_button(
                    ui,
                    crate::icons::FIT,
                    tool_word(labels.command_labels, text.view_fit),
                )
                .clicked()
                {
                    self.fit_view = true;
                    self.dirty = true;
                }
            });
        });
    }
}

impl eframe::App for TrainerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.send_viewport_cmd(egui::ViewportCommand::Title(self.title()));
        egui::CentralPanel::default().show(ui, |ui| self.show(ui));
    }
}

/// Source pixels under the canvas, plus a one-pixel margin, clamped to the strip.
fn visible_crop(
    origin_x: f64,
    origin_y: f64,
    px_per_mm: f64,
    shown_w: f32,
    shown_h: f32,
    strip_w: u32,
    strip_h: u32,
) -> (i32, i32, u32, u32) {
    let scale = px_per_mm.max(1e-6);
    let x0 = origin_x.floor() as i32;
    let y0 = origin_y.floor() as i32;
    let cols = ((f64::from(shown_w) / scale).ceil() as i32).saturating_add(1);
    let rows = ((f64::from(shown_h) / scale).ceil() as i32).saturating_add(1);
    let ix0 = x0.max(0);
    let iy0 = y0.max(0);
    let ix1 = (x0 + cols).min(strip_w as i32).max(ix0);
    let iy1 = (y0 + rows).min(strip_h as i32).max(iy0);
    (
        ix0,
        iy0,
        (ix1 - ix0).max(1) as u32,
        (iy1 - iy0).max(1) as u32,
    )
}

/// Where the crop sits on screen. Each source pixel is `px_per_mm` points on both axes.
fn strip_image_rect(
    view: ViewTransform,
    origin: egui::Pos2,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
) -> egui::Rect {
    let (sx, sy) = view.mm_to_screen(f64::from(x), f64::from(y));
    let (ex, ey) = view.mm_to_screen(f64::from(x + w as i32), f64::from(y + h as i32));
    egui::Rect::from_min_max(
        origin + egui::vec2(sx as f32, sy as f32),
        origin + egui::vec2(ex as f32, ey as f32),
    )
}

fn tool_word(show: bool, label: &str) -> &str {
    if show {
        label
    } else {
        ""
    }
}

fn finish_tool(
    response: egui::Response,
    show_label: bool,
    label: &str,
    hint: &str,
) -> egui::Response {
    if show_label {
        response.on_hover_text(hint)
    } else {
        response.on_hover_text(format!("{label}. {hint}"))
    }
}

fn display_range(gray: &[u8]) -> (f32, f32) {
    if gray.is_empty() {
        return (0.0, 255.0);
    }
    let mut sample: Vec<u8> = gray.iter().step_by(32).copied().collect();
    if sample.is_empty() {
        return (0.0, 255.0);
    }
    sample.sort_unstable();
    let last = sample.len() - 1;
    let lo = f32::from(sample[last / 50]);
    let hi = f32::from(sample[last - last / 50]);
    if hi - lo < 12.0 {
        (0.0, 255.0)
    } else {
        (lo, hi)
    }
}

fn mix(base: u8, ink: u8, t: f32) -> u8 {
    let t = t.clamp(0.0, 1.0);
    (f32::from(base) * (1.0 - t) + f32::from(ink) * t).round() as u8
}

fn loss_plot(ui: &mut egui::Ui, losses: &[f64]) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 96.0), egui::Sense::hover());
    ui.painter().rect_stroke(
        rect,
        2.0,
        egui::Stroke::new(1.0, theme::STROKE),
        egui::StrokeKind::Inside,
    );
    if losses.len() < 2 {
        return;
    }
    let min = losses.iter().copied().fold(f64::INFINITY, f64::min);
    let max = losses.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (max - min).max(1e-6);
    let mut points = Vec::with_capacity(losses.len());
    for (index, loss) in losses.iter().enumerate() {
        let x = rect.left() + rect.width() * index as f32 / (losses.len() - 1) as f32;
        let y = rect.bottom() - rect.height() * ((*loss - min) / span) as f32;
        points.push(egui::pos2(x, y));
    }
    for pair in points.windows(2) {
        ui.painter()
            .line_segment([pair[0], pair[1]], egui::Stroke::new(1.5, theme::ACCENT));
    }
}

fn section(ui: &mut egui::Ui, title: &str, hint: &str, body: impl FnOnce(&mut egui::Ui)) {
    editor_ui::section(ui, title, hint, body);
}

fn primary_button(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    editor_ui::primary_button(ui, enabled, text)
}

fn danger_button(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| editor_ui::danger_button(ui, text))
        .inner
}

fn error_plate(ui: &mut egui::Ui, text: &str) {
    editor_ui::error_banner(ui, text);
}

#[cfg(test)]
mod tests {
    use super::{strip_image_rect, visible_crop};
    use crate::view::ViewTransform;
    use eframe::egui;

    #[test]
    fn an_empty_launch_opens_without_a_picture() {
        let app = super::TrainerApp::open(super::Launch::default()).expect("empty");
        assert!(!app.has_picture);
        assert!(app.image_name.is_empty());
        assert!(!app.test_cartons);
    }

    #[test]
    fn test_cartons_stay_off_unless_asked() {
        let launch = super::Launch {
            test_cartons: true,
            ..super::Launch::default()
        };
        let app = super::TrainerApp::open(launch).expect("test set");
        assert!(app.test_cartons);
    }

    #[test]
    fn a_bookimage_opens_and_joins_its_tiles() {
        let dir = std::env::temp_dir().join(format!("aprint-recog-gui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("strip.bookimage");
        write_bookimage(&path);
        let launch = super::Launch {
            image: Some(path.clone()),
            tracks: Some(1),
            ..super::Launch::default()
        };
        let app = super::TrainerApp::open(launch).expect("bookimage");
        assert!(app.has_picture);
        assert_eq!(app.strip.tiles, 2);
        assert_eq!(app.strip.width, 4);
        assert_eq!(app.image_name, "strip");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn write_bookimage(path: &std::path::Path) {
        let tiles = [tile(20), tile(200)];
        aprint_formats::write_bookimage(path, &tiles).expect("bookimage");
    }

    fn tile(luma: u8) -> aprint_formats::BookTile {
        let mut rgba = Vec::with_capacity(2 * 2 * 4);
        for _ in 0..4 {
            rgba.extend_from_slice(&[luma, luma, luma, 255]);
        }
        aprint_formats::BookTile {
            width: 2,
            height: 2,
            rgba,
        }
    }

    #[test]
    fn a_wider_window_shows_more_of_the_strip_at_the_same_scale() {
        let view = ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: 2.0,
        };
        let (nx, ny, nw, nh) = visible_crop(0.0, 0.0, view.px_per_mm, 100.0, 40.0, 1000, 80);
        let (wx, wy, ww, wh) = visible_crop(0.0, 0.0, view.px_per_mm, 200.0, 40.0, 1000, 80);
        assert!(ww > nw);
        assert_eq!(wh, nh);

        let narrow_rect = strip_image_rect(view, egui::Pos2::ZERO, nx, ny, nw, nh);
        let wide_rect = strip_image_rect(view, egui::Pos2::ZERO, wx, wy, ww, wh);
        let scale = view.px_per_mm as f32;
        assert!((narrow_rect.width() - nw as f32 * scale).abs() < 0.01);
        assert!((narrow_rect.height() - nh as f32 * scale).abs() < 0.01);
        assert!((wide_rect.height() - narrow_rect.height()).abs() < 0.01);
        assert!((wide_rect.width() / ww as f32 - scale).abs() < 0.01);
        assert!(wide_rect.width() > 200.0);
    }
}
