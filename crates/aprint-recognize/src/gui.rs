//! Window for labelling a carton, fitting a pixel network, and scoring the holes.
//!
//! Launch on Les pantins:
//! `aprint-recognize-gui --preset numerisations`

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{anyhow, bail, Context, Result};
use aprint_kernel::{replace_all_holes, Book, Edit, Hole, HoleId, Scale, TimeUs};
use aprint_recognize::{
    carton_index, contributions_root, fill_unmarked_tracks, hole_at_pixel, hole_bounds,
    holes_on_strip, label_counts, load_book_file, load_scale, load_strip, paint_disk, paint_line,
    preset_paths, read_mask, read_scale_path, resolve_under, save_book, scales_in_folder,
    score_holes, set_view_inverted, stamp_truth_holes, test_cartons, track_at_row, uniform_scale,
    us_per_px, PixelModel, Recognition, Score, StoredScale, StripImage, TrainConfig, Trainer,
    LABEL_HOLE, LABEL_NONE, LABEL_PAPER,
};
use clap::Parser;
use eframe::egui;

const SPACE_SM: f32 = 8.0;
const SPACE_MD: f32 = 12.0;
const SPACE_LG: f32 = 16.0;

const PANEL: egui::Color32 = egui::Color32::from_rgb(245, 243, 238);
const WINDOW: egui::Color32 = egui::Color32::from_rgb(250, 248, 244);
const TEXT: egui::Color32 = egui::Color32::from_rgb(28, 28, 28);
const STROKE: egui::Color32 = egui::Color32::from_rgb(196, 190, 180);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(20, 80, 160);
const ERROR: egui::Color32 = egui::Color32::from_rgb(140, 32, 24);
const ERROR_PLATE: egui::Color32 = egui::Color32::from_rgb(255, 236, 232);

const HOLE_INK: egui::Color32 = egui::Color32::from_rgb(36, 150, 72);
const PAPER_INK: egui::Color32 = egui::Color32::from_rgb(176, 48, 40);
const PRED_INK: egui::Color32 = egui::Color32::from_rgb(30, 70, 210);
/// Outline of a hole the reader kept.
const READ_INK: egui::Color32 = egui::Color32::from_rgb(210, 150, 20);

#[derive(Parser)]
#[command(
    name = "aprint-recognize-gui",
    about = "Paint hole and paper labels, train a pixel model, and score the holes",
    after_help = "Examples:\n  \
aprint-recognize-gui --preset numerisations\n  \
aprint-recognize-gui --preset numerisations --tiles 4"
)]
struct Args {
    /// `.bookimage`, a folder of numbered tiles, or one JPEG or PNG.
    picture: Option<PathBuf>,
    /// Same path as the positional argument.
    #[arg(long)]
    image: Option<PathBuf>,
    /// Folder joined in front of a relative image, scale, or truth path.
    #[arg(long)]
    contributions: Option<PathBuf>,
    /// Scale file (`.gamme`). Without it, the truth book supplies the scale.
    #[arg(long)]
    gamme: Option<PathBuf>,
    /// Track count for a uniform scale, used when no `.gamme` and no truth book are given.
    #[arg(long)]
    tracks: Option<u16>,
    /// Strip width in millimetres for the uniform scale.
    #[arg(long, default_value_t = 100.0)]
    width_mm: f64,
    /// Paper speed for the uniform scale, millimetres per second.
    #[arg(long, default_value_t = 100.0)]
    speed: f64,
    /// Flip the scale's inverted-view flag on.
    #[arg(long)]
    invert: bool,
    /// Load only the first N tiles. Omit it to load the whole book image.
    #[arg(long)]
    tiles: Option<usize>,
    /// Book XML whose holes are the truth for the score.
    #[arg(long)]
    truth: Option<PathBuf>,
    /// Open a known carton. `numerisations` is Les pantins from the 2021-04 set.
    #[arg(long)]
    preset: Option<String>,
    /// Folder of `.instrumentbundle` and `.gamme` files. The scale list is filled from it.
    #[arg(long)]
    repository: Option<PathBuf>,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("aprint-recognize-gui: {err:#}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<()> {
    let args = Args::parse();
    if args.tiles == Some(0) {
        bail!("--tiles must be at least 1");
    }
    let session = open_session(&args)?;
    let title = format!("Recognition trainer — {}", session.image_name);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_title(&title),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            surface: eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY,
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native(
        &title,
        options,
        Box::new(move |cc| {
            install(&cc.egui_ctx);
            Ok(Box::new(TrainerApp::new(session)))
        }),
    )
    .map_err(|err| anyhow!("{err}"))?;
    Ok(())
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
}

fn open_session(args: &Args) -> Result<Session> {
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
    let image =
        image.ok_or_else(|| anyhow!("pass a picture path, --image, or --preset numerisations"))?;
    let image_path = resolve_under(contributions.as_deref(), &image);
    let strip = load_strip(&image_path, args.tiles)
        .with_context(|| format!("loading {}", image_path.display()))?;
    let truth_book = match &truth {
        Some(path) => {
            let path = resolve_under(contributions.as_deref(), path);
            Some(load_book_file(&path).with_context(|| format!("loading {}", path.display()))?)
        }
        None => None,
    };
    let scale = open_scale(args, contributions.as_deref(), truth_book.as_ref())?;
    let truth = truth_book
        .map(|book| book.holes().into_iter().map(|(_, hole)| hole).collect())
        .unwrap_or_default();
    let image_name = image_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("carton")
        .to_string();
    let contributions = contributions.unwrap_or_else(contributions_root);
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
        repository: repository_scales(args.repository.as_deref()),
    })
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

fn open_scale(args: &Args, contributions: Option<&Path>, truth: Option<&Book>) -> Result<Scale> {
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

struct TrainerApp {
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
    tile: usize,
    epochs: u32,
    learning_rate: f64,
    decision: f64,
    min_mm: f64,
    phase: Phase,
    trainer: Option<Trainer>,
    model: Option<PixelModel>,
    contributions: PathBuf,
    /// `None` loads every tile. A number keeps that many from the start.
    tiles: Option<usize>,
    carton: Option<usize>,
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
}

impl TrainerApp {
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
            tile: 0,
            epochs: 30,
            learning_rate: 0.4,
            decision: 50.0,
            min_mm: 3.0,
            phase: Phase::Idle,
            trainer: None,
            model: None,
            contributions: session.contributions,
            tiles: session.tiles,
            carton: session.carton,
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
            recognition: None,
            score: None,
            fit: None,
            stale: false,
            error: None,
            status: format!("Loaded {tiles} tiles. Paint a hole and some paper, then train."),
            texture: None,
            dirty: true,
            last_paint: None,
            display_lo,
            display_hi,
        }
    }

    fn idle(&self) -> bool {
        matches!(self.phase, Phase::Idle)
    }

    fn browse_keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let tiles = self.tile_count();
        let (left, right) = ctx.input(|input| {
            (
                input.key_pressed(egui::Key::ArrowLeft),
                input.key_pressed(egui::Key::ArrowRight),
            )
        });
        let next = if right {
            self.tile.saturating_add(1).min(tiles.saturating_sub(1))
        } else if left {
            self.tile.saturating_sub(1)
        } else {
            return;
        };
        if next != self.tile {
            self.tile = next;
            self.last_paint = None;
            self.dirty = true;
        }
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

    fn tile_count(&self) -> usize {
        self.strip.tile_widths.len().max(1)
    }

    fn tile_span(&self) -> (u32, u32) {
        let widths = &self.strip.tile_widths;
        if widths.is_empty() {
            return (0, self.strip.width.max(1));
        }
        let index = self.tile.min(widths.len() - 1);
        let origin = widths.iter().take(index).sum();
        (origin, widths[index].max(1))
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
                    self.error =
                        Some("The fit diverged. Lower the learning rate and train again.".into());
                    self.status = "The fit diverged.".into();
                    return;
                }
                let done = done + 1;
                self.status = format!("Epoch {done} of {target}, loss {loss:.3}");
                if done >= target {
                    self.phase = Phase::Reading { armed: false };
                } else {
                    self.phase = Phase::Training { done, target };
                }
                ctx.request_repaint();
            }
            Phase::Reading { armed: false } => {
                self.status = "Reading the strip…".into();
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
            self.status = format!("Scored {scored} cartons.");
            self.phase = Phase::Idle;
            return;
        }
        let name = cartons[next].name;
        self.status = format!("Scoring {name}, {} of {}.", next + 1, cartons.len());
        self.set_scores.push(self.score_catalog(next));
        self.phase = Phase::Scoring { next: next + 1 };
        ctx.request_repaint();
    }

    fn start_train(&mut self) {
        match Trainer::prepare(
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
                self.status = "Training…".into();
            }
            Err(err) => {
                self.error = Some(err.to_string());
                self.status = "Training did not start.".into();
            }
        }
    }

    fn stop(&mut self) {
        match self.phase {
            Phase::Training { done, .. } => {
                if done == 0 {
                    self.trainer = None;
                    self.phase = Phase::Idle;
                    self.status = "Training stopped before the first epoch.".into();
                    return;
                }
                self.status = "Training stopped. Reading the strip…".into();
                self.phase = Phase::Reading { armed: false };
            }
            Phase::Scoring { .. } => {
                self.phase = Phase::Idle;
                self.status = "Scoring stopped.".into();
            }
            Phase::Idle | Phase::Reading { .. } => {}
        }
    }

    fn finish_read(&mut self) {
        let Some(trainer) = self.trainer.take() else {
            self.phase = Phase::Idle;
            return;
        };
        let model = trainer.into_model();
        self.model = Some(model);
        if let Err(err) = self.infer_current() {
            self.error = Some(format!("{err} Train again."));
            self.status = "The strip could not be read.".into();
        }
        self.phase = Phase::Idle;
    }

    fn infer_current(&mut self) -> Result<()> {
        let Some(model) = &self.model else {
            bail!("Train and read first.");
        };
        let mask =
            model.probability_image(&self.strip.gray, self.strip.width, self.strip.height)?;
        self.prediction = Some(mask);
        self.dirty = true;
        self.apply_reader(true);
        Ok(())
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
                let (display_lo, display_hi) = display_range(&strip.gray);
                let truth_here =
                    holes_on_strip(&truth, us_per_px(&strip, &scale), strip.width).len();
                self.labels = vec![LABEL_NONE; strip.gray.len()];
                self.recount();
                self.strip = strip;
                self.scale = scale;
                self.fresh_book();
                self.truth = truth;
                self.truth_here = truth_here;
                self.image_name = name.to_string();
                self.carton = Some(index);
                self.tile = 0;
                self.display_lo = display_lo;
                self.display_hi = display_hi;
                self.prediction = None;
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
                        self.status = format!("Opened {name}. The strip could not be read.");
                    }
                } else {
                    self.status =
                        format!("Opened {name}. Paint a hole and some paper, then train.");
                }
            }
            Err(err) => {
                self.error = Some(format!("{err}"));
                self.status = format!("Could not open {name}.");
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
        match self.load_catalog(index).and_then(|(strip, scale, truth)| {
            let Some(model) = &self.model else {
                bail!("Train and read first.");
            };
            let mask = model.probability_image(&strip.gray, strip.width, strip.height)?;
            let recognition = read_mask(&strip, &scale, &mask, self.decision, self.min_mm)?;
            let on_strip = holes_on_strip(&truth, us_per_px(&strip, &scale), strip.width);
            let score = score_holes(&scale, &recognition.kept, &on_strip);
            Ok(SetRow {
                name: carton.name,
                f1: Some(score.f1),
                detail: format!("{:.2}   {} of {}", score.f1, score.matched, score.truth),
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
        self.status = format!("{} holes in the book.", self.book.hole_count());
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
        let view = if self.scale.preferred_viewed_inverted() {
            "inverted"
        } else {
            "upright"
        };
        self.status = format!(
            "Scale {} · {} tracks · {view} view.",
            self.scale.name(),
            self.scale.tracks().len()
        );
    }

    fn open_scale_file(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Open scale")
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
                self.status = "The scale could not be opened.".into();
            }
        }
    }

    fn save_book_file(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Save book")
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
                self.status = format!("Saved {} holes to {}.", holes.len(), path.display());
            }
            Err(err) => {
                self.error = Some(format!("{err}"));
                self.status = "The book could not be saved.".into();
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
        self.status = format!("Removed one hole. {} remain.", self.book.hole_count());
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
                    self.status = format!("Read {kept} holes.");
                } else {
                    let truth = holes_on_strip(
                        &self.truth,
                        us_per_px(&self.strip, &self.scale),
                        self.strip.width,
                    );
                    let score = score_holes(&self.scale, &recognition.kept, &truth);
                    self.status = format!("Read {kept} holes. F1 {:.2}.", score.f1);
                    self.score = Some(score);
                }
                self.place_kept(&recognition.kept);
                self.recognition = Some(recognition);
                if fresh {
                    self.stale = false;
                }
                self.error = None;
            }
            Err(err) => {
                self.error = Some(format!("{err} Train again."));
                self.status = "The strip could not be read.".into();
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
        if n > 0 {
            self.tile = self.first_labelled_tile();
        }
        self.status = format!("Stamped {n} hole pixels from the truth book.");
    }

    fn first_labelled_tile(&self) -> usize {
        let mut origin = 0u32;
        for (index, width) in self.strip.tile_widths.iter().enumerate() {
            let width = *width as usize;
            let row_stride = self.strip.width as usize;
            for y in 0..self.strip.height as usize {
                let row = y * row_stride + origin as usize;
                if self.labels[row..row + width]
                    .iter()
                    .any(|label| *label != LABEL_NONE)
                {
                    return index;
                }
            }
            origin += width as u32;
        }
        self.tile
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
        self.status = format!("Marked {n} unmarked track pixels as paper.");
    }

    fn clear_labels(&mut self) {
        self.labels.fill(LABEL_NONE);
        self.recount();
        self.prediction = None;
        self.recognition = None;
        self.score = None;
        self.fit = None;
        self.stale = false;
        self.error = None;
        self.dirty = true;
        self.last_paint = None;
        self.status = "Labels cleared. Paint a hole and some paper, then train.".into();
    }

    fn note_labels_changed(&mut self) {
        if self.recognition.is_some() {
            self.stale = true;
        }
    }

    fn side(&mut self, ui: &mut egui::Ui) {
        self.picture_section(ui);
        ui.add_space(SPACE_LG);
        self.scale_section(ui);
        ui.add_space(SPACE_LG);
        self.label_section(ui);
        ui.add_space(SPACE_LG);
        self.train_section(ui);
        ui.add_space(SPACE_LG);
        self.book_section(ui);
        ui.add_space(SPACE_LG);
        self.result_section(ui);
    }

    fn picture_section(&mut self, ui: &mut egui::Ui) {
        let tiles = self.tile_count();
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
            "Picture",
            "Choose a carton, then drag on the tile to paint the selected label.",
            |ui| {
                ui.label("Carton");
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
                        .on_disabled_hover_text("Wait until the current job finishes.");
                }
                ui.label(format!("{name} · {scale_name} · {tracks} tracks"));
                ui.label(format!("{tiles} tiles loaded, {width}×{height} px"));
                if has_truth {
                    ui.label(format!("{truth_here} truth holes on these tiles"));
                } else {
                    ui.label("No truth book was loaded.");
                }
                let tile = self.tile;
                if tiles > 1 {
                    ui.label("Tile");
                    let mut shown = tile as i32 + 1;
                    ui.add(
                        egui::Slider::new(&mut shown, 1..=tiles as i32)
                            .max_decimals(0)
                            .trailing_fill(true),
                    );
                    let next = (shown as usize)
                        .saturating_sub(1)
                        .min(tiles.saturating_sub(1));
                    if next != self.tile {
                        self.tile = next;
                        self.last_paint = None;
                        self.dirty = true;
                    }
                }
                ui.horizontal(|ui| {
                    let prev = ui
                        .add_enabled(tile > 0, egui::Button::new("Previous tile"))
                        .on_disabled_hover_text("This is the first tile.");
                    if prev.clicked() {
                        self.tile = self.tile.saturating_sub(1);
                        self.last_paint = None;
                        self.dirty = true;
                    }
                    let next = ui
                        .add_enabled(tile + 1 < tiles, egui::Button::new("Next tile"))
                        .on_disabled_hover_text("This is the last tile.");
                    if next.clicked() {
                        self.tile = (self.tile + 1).min(tiles.saturating_sub(1));
                        self.last_paint = None;
                        self.dirty = true;
                    }
                });
                ui.label(format!("Tile {} of {tiles}", self.tile + 1));
            },
        );
        if let Some(index) = self.pending_carton.take() {
            self.open_carton(index);
        }
    }

    fn label_section(&mut self, ui: &mut egui::Ui) {
        let idle = self.idle();
        let brush = self.brush;
        let hole_px = self.hole_px;
        let paper_px = self.paper_px;
        let truth_here = self.truth_here;
        let has_truth = !self.truth.is_empty();
        section(
            ui,
            "Labels",
            "Paint a hole and some paper. Green is a hole and red is paper.",
            |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (mode, label) in [
                        (Brush::Hole, "Hole"),
                        (Brush::Paper, "Paper"),
                        (Brush::Erase, "Erase"),
                    ] {
                        let response =
                            ui.add_enabled(idle, egui::Button::new(label).selected(brush == mode));
                        if response.clicked() {
                            self.brush = mode;
                        }
                        if !idle {
                            response.on_disabled_hover_text("Wait until the current job finishes.");
                        }
                    }
                });
                ui.label("Brush (px)");
                let mut radius = self.brush_px as i32;
                ui.add(egui::Slider::new(&mut radius, 1..=40));
                self.brush_px = radius as u32;
                ui.label(format!("Hole labels  {hole_px} px"));
                ui.label(format!("Paper labels  {paper_px} px"));
                let stamp = ui
                    .add_enabled(
                        idle && truth_here > 0,
                        egui::Button::new("Stamp truth holes"),
                    )
                    .on_disabled_hover_text(if !idle {
                        "Wait until the current job finishes."
                    } else if !has_truth {
                        "No truth book was loaded."
                    } else {
                        "No truth holes fall on the loaded tiles."
                    });
                if stamp.clicked() {
                    self.stamp_holes();
                }
                let fill = ui
                    .add_enabled(idle, egui::Button::new("Fill unmarked tracks with paper"))
                    .on_disabled_hover_text("Wait until the current job finishes.");
                if fill.clicked() {
                    self.fill_paper();
                }
                ui.add_space(SPACE_LG);
                let clear =
                    danger_button(ui, idle && (hole_px > 0 || paper_px > 0), "Clear labels")
                        .on_disabled_hover_text(if !idle {
                            "Wait until the current job finishes."
                        } else {
                            "There are no labels."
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
        let name = self.scale.name().to_string();
        let tracks = self.scale.tracks().len();
        let has_list = !self.repository.is_empty();
        section(
            ui,
            "Scale",
            "The gamme places the tracks. An inverted gamme draws track 0 on the other edge.",
            |ui| {
                if has_list {
                    ui.label("Instrument");
                    let selected = self
                        .scale_choice
                        .and_then(|index| self.repository.get(index).map(|item| item.label.clone()))
                        .unwrap_or_else(|| "From the carton book".to_string());
                    if idle {
                        let mut unpin = false;
                        let mut pick = None;
                        egui::ComboBox::from_id_salt("scale")
                            .selected_text(selected)
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(!self.scale_pinned, "From the carton book")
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
                            .on_disabled_hover_text("Wait until the current job finishes.");
                    }
                }
                let open = ui
                    .add_enabled(idle, egui::Button::new("Open gamme…"))
                    .on_disabled_hover_text("Wait until the current job finishes.");
                if open.clicked() {
                    self.open_scale_file();
                }
                ui.label(format!("{name} · {tracks} tracks"));
                let mut flipped = inverted;
                let check = ui
                    .add_enabled(idle, egui::Checkbox::new(&mut flipped, "Inverted view"))
                    .on_disabled_hover_text("Wait until the current job finishes.");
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
        section(
            ui,
            "Book",
            "Gold holes sit on the carton. Drag a hole to move it, or drag empty paper to add one.",
            |ui| {
                let edit = ui
                    .add_enabled(idle, egui::Button::new("Edit holes").selected(editing))
                    .on_disabled_hover_text("Wait until the current job finishes.");
                if edit.clicked() {
                    self.edit_holes = !self.edit_holes;
                    self.gesture = None;
                    self.last_paint = None;
                }
                ui.label(format!("{holes} holes in the book"));
                ui.add_space(SPACE_MD);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_SM;
                    let save = primary_button(ui, idle, "Save book")
                        .on_disabled_hover_text("Wait until the current job finishes.");
                    if save.clicked() {
                        self.save_book_file();
                    }
                    let undo = ui
                        .add_enabled(can_undo, egui::Button::new("Undo"))
                        .on_disabled_hover_text(if !idle {
                            "Wait until the current job finishes."
                        } else {
                            "Nothing to undo."
                        });
                    if undo.clicked() {
                        self.undo_book();
                    }
                });
            },
        );
    }

    fn train_section(&mut self, ui: &mut egui::Ui) {
        let idle = self.idle();
        let can_train = idle && self.hole_px > 0 && self.paper_px > 0;
        let why = if !idle {
            "Wait until the current job finishes."
        } else {
            "Paint a hole label and a paper label first."
        };
        section(
            ui,
            "Train",
            "Fits the network on the labels, then reads holes on the loaded tiles.",
            |ui| {
                if let Some(error) = &self.error {
                    error_plate(ui, error);
                    ui.add_space(SPACE_SM);
                }
                ui.label("Epochs");
                let mut epochs = self.epochs as i32;
                ui.add(egui::Slider::new(&mut epochs, 1..=80));
                self.epochs = epochs as u32;
                ui.label("Learning rate");
                ui.add(
                    egui::Slider::new(&mut self.learning_rate, 0.05..=1.0)
                        .max_decimals(2)
                        .min_decimals(2),
                );
                ui.add_space(SPACE_MD);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_SM;
                    let train =
                        primary_button(ui, can_train, "Train and read").on_disabled_hover_text(why);
                    if train.clicked() {
                        self.start_train();
                    }
                    let stop = ui
                        .add_enabled(!self.idle(), egui::Button::new("Stop"))
                        .on_disabled_hover_text("Nothing is running.");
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
            "Result",
            "Gold outlines are the holes the reader kept, scored on these tiles.",
            |ui| {
                ui.label("Decision (0–255)");
                let decision = self.decision;
                ui.add(egui::Slider::new(&mut self.decision, 0.0..=255.0).max_decimals(0));
                ui.label("Minimum (mm)");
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
                    ui.label("No column reached the decision. Lower the decision.");
                }
                if self.fit.is_none() && self.recognition.is_none() {
                    ui.label("Train to read the strip and score it.");
                } else {
                    if self.stale {
                        ui.label("Labels changed. Train again to refresh this score.");
                        ui.add_space(SPACE_SM);
                    }
                    if let Some(score) = &self.score {
                        ui.label(egui::RichText::new(format!("F1  {:.2}", score.f1)).strong());
                        let precision = format!("{:.2}", score.precision);
                        let recall = format!("{:.2}", score.recall);
                        let matched = format!("{} of {}", score.matched, score.truth);
                        let length = match score.median_abs_mm {
                            Some(mm) => format!("{mm:.2} mm"),
                            None => "—".into(),
                        };
                        egui::Grid::new("score").num_columns(2).show(ui, |ui| {
                            ui.label("Precision");
                            ui.label(precision);
                            ui.end_row();
                            ui.label("Recall");
                            ui.label(recall);
                            ui.end_row();
                            ui.label("Matched");
                            ui.label(matched);
                            ui.end_row();
                            ui.label("Median length error");
                            ui.label(length);
                            ui.end_row();
                        });
                    } else if self.recognition.is_some() {
                        ui.label("No truth book was loaded.");
                    }
                    if let Some(recognition) = &self.recognition {
                        ui.label(format!(
                            "Found {}, kept {}",
                            recognition.found.len(),
                            recognition.kept.len()
                        ));
                    }
                    if let Some(fit) = &self.fit {
                        ui.add_space(SPACE_SM);
                        ui.label(format!("Loss {:.3} → {:.3}", fit.loss_start, fit.loss_end));
                        ui.label(format!(
                            "Fit on {} hole and {} paper pixels.",
                            fit.hole_samples, fit.paper_samples
                        ));
                        loss_plot(ui, &fit.losses);
                    }
                }
                ui.add_space(SPACE_MD);
                let can_score = self.model.is_some() && self.idle();
                let score_all = ui
                    .add_enabled(can_score, egui::Button::new("Score all cartons"))
                    .on_disabled_hover_text(if self.idle() {
                        "Train and read first."
                    } else {
                        "Wait until the current job finishes."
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
                        ui.label(egui::RichText::new(format!("Set F1  {mean:.2}")).strong());
                    }
                    ui.label("2021-04 numerisations");
                    for row in &self.set_scores {
                        ui.label(format!("{}   {}", row.detail, row.name));
                    }
                }
            },
        );
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_rect_before_wrap();
        let (origin, tile_w) = self.tile_span();
        let height = self.strip.height.max(1);
        let scale = (avail.width() / tile_w as f32)
            .min(avail.height() / height as f32)
            .max(0.01);
        let size = egui::vec2(tile_w as f32 * scale, height as f32 * scale);
        let rect = egui::Rect::from_center_size(avail.center(), size);
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        self.paint_from(&response, rect, origin, tile_w, height);
        if self.dirty || self.texture.is_none() {
            self.upload(ui.ctx());
        }
        if let Some(texture) = &self.texture {
            ui.painter().image(
                texture.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        ui.painter().rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0, STROKE),
            egui::StrokeKind::Inside,
        );
        self.paint_book_holes(ui.painter(), rect, origin, tile_w, height);
    }

    fn edit_pointer(
        &mut self,
        response: &egui::Response,
        rect: egui::Rect,
        origin: u32,
        tile_w: u32,
        height: u32,
    ) {
        if response.drag_started() {
            if let Some(pos) = response.interact_pointer_pos() {
                if let Some((x, y)) = pixel_at(rect, pos, origin, tile_w, height) {
                    self.begin_gesture(x, y);
                }
            }
        }
        if response.dragged() {
            if let Some(pos) = response.interact_pointer_pos() {
                if let Some((x, y)) = pixel_at(rect, pos, origin, tile_w, height) {
                    self.drag_gesture(x, y);
                }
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
                    self.status = format!("Moved a hole. {} in the book.", self.book.hole_count());
                }
            }
            Some(HoleGesture::Create { x0, y0, x1, .. }) => self.commit_new_hole(x0, y0, x1),
            None => {}
        }
    }

    fn commit_new_hole(&mut self, x0: i32, y0: i32, x1: i32) {
        let Some(track) = track_at_row(&self.scale, y0.max(0) as u32, self.strip.height) else {
            self.status = "That row is not on a track.".into();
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
                self.status = format!("Added a hole. {} in the book.", self.book.hole_count());
            }
            Err(err) => self.error = Some(format!("{err}")),
        }
    }

    fn paint_book_holes(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        origin: u32,
        tile_w: u32,
        height: u32,
    ) {
        let us = us_per_px(&self.strip, &self.scale);
        for (id, hole) in self.book.holes() {
            self.stroke_hole(
                painter,
                rect,
                origin,
                tile_w,
                height,
                &hole,
                us,
                self.selected == Some(id),
            );
        }
        if let Some(HoleGesture::Create { x0, y0, x1, .. }) = self.gesture {
            if let Some(track) = track_at_row(&self.scale, y0.max(0) as u32, height) {
                let left = x0.min(x1).max(0) as u32;
                let right = x0.max(x1).max(0) as u32;
                if right > left {
                    let hole = Hole::new(
                        track,
                        TimeUs((f64::from(left) * us) as i64),
                        TimeUs((f64::from(right - left) * us) as i64),
                    );
                    self.stroke_hole(painter, rect, origin, tile_w, height, &hole, us, true);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke_hole(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        origin: u32,
        tile_w: u32,
        height: u32,
        hole: &Hole,
        us: f64,
        selected: bool,
    ) {
        let Some((x0, x1, y0, y1)) =
            hole_bounds(hole, &self.scale, self.strip.width, self.strip.height, us)
        else {
            return;
        };
        let tile_end = origin.saturating_add(tile_w).saturating_sub(1);
        let left = x0.max(origin);
        let right = x1.min(tile_end);
        if right < left || tile_w == 0 || height == 0 {
            return;
        }
        let map_x = |x: u32| rect.min.x + (x as f32 - origin as f32) / tile_w as f32 * rect.width();
        let map_y = |y: u32| rect.min.y + y as f32 / height as f32 * rect.height();
        let hole_rect = egui::Rect::from_min_max(
            egui::pos2(map_x(left), map_y(y0)),
            egui::pos2(map_x(right.saturating_add(1)), map_y(y1.saturating_add(1))),
        );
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

    fn paint_from(
        &mut self,
        response: &egui::Response,
        rect: egui::Rect,
        origin: u32,
        tile_w: u32,
        height: u32,
    ) {
        if !self.idle() {
            self.last_paint = None;
            return;
        }
        if self.edit_holes {
            self.edit_pointer(response, rect, origin, tile_w, height);
            return;
        }
        let painting = response.dragged() || response.clicked();
        if painting {
            if let Some(pos) = response.interact_pointer_pos() {
                if let Some((x, y)) = pixel_at(rect, pos, origin, tile_w, height) {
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
        let (origin, tile_w) = self.tile_span();
        let height = self.strip.height;
        let mut rgba = Vec::with_capacity((tile_w * height * 4) as usize);
        for y in 0..height {
            for x in 0..tile_w {
                let src = (y * self.strip.width + origin + x) as usize;
                let gray = self.shown_gray(self.strip.gray.get(src).copied().unwrap_or(0));
                let (mut r, mut g, mut b) = (gray, gray, gray);
                if let Some(prediction) = &self.prediction {
                    let t = f32::from(prediction.get(src).copied().unwrap_or(0)) / 255.0 * 0.7;
                    let ink = PRED_INK.to_array();
                    r = mix(gray, ink[0], t * 0.25);
                    g = mix(gray, ink[1], t * 0.45);
                    b = mix(gray, ink[2], t);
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

impl eframe::App for TrainerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.tick(&ctx);
        self.browse_keys(&ctx);
        self.book_keys(&ctx);
        egui::Panel::left("trainer")
            .resizable(false)
            .exact_size(320.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.side(ui));
            });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.label(&self.status);
        });
        egui::CentralPanel::default().show(ui, |ui| self.canvas(ui));
    }
}

fn pixel_at(
    rect: egui::Rect,
    pos: egui::Pos2,
    origin: u32,
    tile_w: u32,
    height: u32,
) -> Option<(i32, i32)> {
    if !rect.contains(pos) || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    let u = ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 0.999);
    let v = ((pos.y - rect.min.y) / rect.height()).clamp(0.0, 0.999);
    let x = origin as i32 + (u * tile_w as f32) as i32;
    let y = (v * height as f32) as i32;
    Some((
        x.clamp(origin as i32, origin as i32 + tile_w as i32 - 1),
        y.clamp(0, height as i32 - 1),
    ))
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
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), egui::Sense::hover());
    ui.painter().rect_stroke(
        rect,
        2.0,
        egui::Stroke::new(1.0, STROKE),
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
            .line_segment([pair[0], pair[1]], egui::Stroke::new(1.5, ACCENT));
    }
}

fn section(ui: &mut egui::Ui, title: &str, hint: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::group(ui.style())
        .fill(WINDOW)
        .inner_margin(SPACE_MD)
        .corner_radius(4)
        .show(ui, |ui| {
            let width = ui.available_width();
            if width.is_finite() {
                ui.set_min_width(width);
            }
            ui.strong(title);
            if !hint.is_empty() {
                ui.label(egui::RichText::new(hint).small().weak());
            }
            ui.add_space(SPACE_SM);
            body(ui);
        });
}

fn primary_button(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::RichText::new(text).color(egui::Color32::WHITE)).fill(ACCENT),
    )
}

fn danger_button(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::RichText::new(text).color(ERROR))
            .stroke(egui::Stroke::new(1.0, ERROR)),
    )
}

fn error_plate(ui: &mut egui::Ui, text: &str) {
    egui::Frame::new()
        .fill(ERROR_PLATE)
        .stroke(egui::Stroke::new(1.0, ERROR))
        .corner_radius(4)
        .inner_margin(SPACE_SM)
        .show(ui, |ui| {
            ui.colored_label(ERROR, text);
        });
}

fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = PANEL;
    visuals.window_fill = WINDOW;
    visuals.extreme_bg_color = egui::Color32::WHITE;
    visuals.error_fg_color = ERROR;
    visuals.selection.bg_fill = egui::Color32::from_rgb(214, 226, 242);
    visuals.selection.stroke = egui::Stroke::new(1.0, ACCENT);
    visuals.button_frame = true;
    visuals.interact_cursor = None;
    let hairline = egui::Stroke::new(1.0, STROKE);
    let text = egui::Stroke::new(1.0, TEXT);
    for widgets in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widgets.bg_stroke = hairline;
        widgets.fg_stroke = text;
        widgets.corner_radius = egui::CornerRadius::same(2);
        widgets.expansion = 0.0;
    }
    visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(236, 232, 224);
    visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(228, 223, 214);
    visuals.widgets.active.weak_bg_fill = egui::Color32::from_rgb(220, 214, 204);
    visuals.widgets.open.weak_bg_fill = egui::Color32::from_rgb(228, 223, 214);
    ctx.set_visuals(visuals);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(SPACE_SM, 6.0);
        style.spacing.scroll.fade.strength = 0.0;
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.spacing.interact_size.y = 28.0;
        style.spacing.window_margin = egui::Margin::same(12);
    });
}
