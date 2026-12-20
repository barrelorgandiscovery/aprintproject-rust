//! Times the model-editor paint path without opening a window.
//!
//! ```text
//! cargo run -p aprint-model-editor --release --example measure_paint -- --repository data/repository
//! cargo run -p aprint-model-editor --release --example measure_paint -- --repository data/repository --quick
//! cargo run -p aprint-model-editor --release --example measure_paint -- --repository data/repository --model graph.model
//! ```

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use aprint_kernel::{Book, Scale};
use aprint_model_editor::ModelEditor;
use aprint_pipeline::{
    book_change, book_script, compile_script, midi_load, share, write_graph, FolderHost, Graph,
    Kind, OpenOutcome, PipelineHost,
};
use aprint_repository::Library;
use clap::Parser;
use eframe::egui;

const WIDTH: f32 = 1100.0;
const HEIGHT: f32 = 720.0;

#[derive(Parser)]
#[command(
    name = "measure_paint",
    about = "Headless timings for the model editor paint path"
)]
struct Args {
    /// Folder of scales and instruments.
    #[arg(long, value_name = "DIR")]
    repository: Option<PathBuf>,

    /// Extra `.model` file to paint after the built-in graphs.
    #[arg(long, value_name = "FILE")]
    model: Option<PathBuf>,

    /// Measured frames after warmup.
    #[arg(long)]
    frames: Option<usize>,

    /// Warmup frames discarded before measuring.
    #[arg(long, default_value_t = 2)]
    warmup: usize,

    /// Fewer frames, and skip the slow configured-distributor graphs.
    #[arg(long)]
    quick: bool,

    /// All built-in graphs, including eight distributors, with more frames.
    #[arg(long)]
    full: bool,

    /// Only the repository and host timings.
    #[arg(long)]
    host_only: bool,

    /// Only these scenarios. Repeat the flag, or pass a comma-separated list.
    #[arg(long = "only", value_name = "NAME", value_delimiter = ',')]
    only: Vec<String>,
}

struct CountingHost {
    inner: Mutex<FolderHost>,
    scale_names: AtomicUsize,
    scale: AtomicUsize,
    instrument_names: AtomicUsize,
    instrument_scale: AtomicUsize,
}

impl CountingHost {
    fn new(root: PathBuf) -> Self {
        Self {
            inner: Mutex::new(FolderHost::new(Some(root))),
            scale_names: AtomicUsize::new(0),
            scale: AtomicUsize::new(0),
            instrument_names: AtomicUsize::new(0),
            instrument_scale: AtomicUsize::new(0),
        }
    }

    fn reset(&self) {
        self.scale_names.store(0, Ordering::Relaxed);
        self.scale.store(0, Ordering::Relaxed);
        self.instrument_names.store(0, Ordering::Relaxed);
        self.instrument_scale.store(0, Ordering::Relaxed);
    }

    fn snapshot(&self) -> (usize, usize, usize, usize) {
        (
            self.scale_names.load(Ordering::Relaxed),
            self.scale.load(Ordering::Relaxed),
            self.instrument_names.load(Ordering::Relaxed),
            self.instrument_scale.load(Ordering::Relaxed),
        )
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, FolderHost> {
        self.inner.lock().unwrap_or_else(|err| err.into_inner())
    }

    fn scale_names(&self) -> Vec<String> {
        self.scale_names.fetch_add(1, Ordering::Relaxed);
        self.lock().scale_names()
    }

    fn scale(&self, name: &str) -> Option<Scale> {
        self.scale.fetch_add(1, Ordering::Relaxed);
        self.lock().scale(name)
    }

    fn instrument_names(&self) -> Vec<String> {
        self.instrument_names.fetch_add(1, Ordering::Relaxed);
        self.lock().instrument_names()
    }

    fn instrument_scale(&self, name: &str) -> Result<Scale, String> {
        self.instrument_scale.fetch_add(1, Ordering::Relaxed);
        self.lock().instrument_scale(name)
    }

    fn read_book(&self, path: &Path) -> Result<Book, String> {
        self.lock().read_book(path)
    }

    fn active_book(&self) -> Option<Book> {
        self.lock().active_book()
    }

    fn open_book(&self, book: Book, instrument: &str) -> Result<OpenOutcome, String> {
        self.lock().open_book(book, instrument)
    }

    fn repository(&self) -> Option<PathBuf> {
        self.lock().repository()
    }
}

struct SharedCount(Arc<CountingHost>);

impl PipelineHost for SharedCount {
    fn scale_names(&self) -> Vec<String> {
        self.0.scale_names()
    }

    fn scale(&self, name: &str) -> Option<Scale> {
        self.0.scale(name)
    }

    fn instrument_names(&self) -> Vec<String> {
        self.0.instrument_names()
    }

    fn instrument_scale(&self, name: &str) -> Result<Scale, String> {
        self.0.instrument_scale(name)
    }

    fn read_book(&self, path: &Path) -> Result<Book, String> {
        self.0.read_book(path)
    }

    fn active_book(&self) -> Option<Book> {
        self.0.active_book()
    }

    fn open_book(&mut self, book: Book, instrument: &str) -> Result<OpenOutcome, String> {
        self.0.open_book(book, instrument)
    }

    fn repository(&self) -> Option<PathBuf> {
        self.0.repository()
    }
}

fn main() {
    let args = Args::parse();
    if args.quick && args.full {
        eprintln!("use either --quick or --full");
        std::process::exit(1);
    }
    let repository = resolve_repository(args.repository.as_deref());
    if let Some(path) = &args.model {
        if !path.is_file() {
            eprintln!("Could not open {}: not a file", path.display());
            std::process::exit(1);
        }
    }

    println!("repository {}", repository.display());
    bench_host(&repository);
    if args.host_only {
        return;
    }

    let frames = args.frames.unwrap_or(if args.full {
        12
    } else if args.quick {
        3
    } else {
        4
    });
    let first_scale = FolderHost::new(Some(repository.clone()))
        .scale_names()
        .into_iter()
        .next()
        .unwrap_or_default();

    let mut scenarios = built_in_scenarios(&first_scale, args.quick, args.full);
    if let Some(path) = args.model {
        scenarios.push(Scenario::File {
            name: format!("file {}", path.display()),
            path,
        });
    }
    if !args.only.is_empty() {
        scenarios.retain(|scenario| args.only.iter().any(|name| scenario.matches(name)));
        if scenarios.is_empty() {
            eprintln!(
                "no scenario matched --only. names: empty, script, midi-distributor, distributor, concentrator, configured-distributor, midi-load, book-change, eight-distributors"
            );
            std::process::exit(1);
        }
    }

    let scratch = std::env::temp_dir().join(format!(
        "aprint-model-editor-measure-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&scratch).expect("scratch dir");

    bench_paint(
        "empty, with repository",
        share(FolderHost::new(Some(repository.clone()))),
        None,
        None,
        args.warmup,
        frames,
    );

    for scenario in scenarios {
        match scenario {
            Scenario::Graph { name, graph } => {
                let path = scratch.join(format!("{}.model", slug(&name)));
                write_model(&path, &graph);
                bench_with_counter(&name, &repository, &path, args.warmup, frames);
            }
            Scenario::File { name, path } => {
                bench_with_counter(&name, &repository, &path, args.warmup, frames);
            }
        }
    }

    let _ = std::fs::remove_dir_all(&scratch);
}

enum Scenario {
    Graph { name: String, graph: Graph },
    File { name: String, path: PathBuf },
}

impl Scenario {
    fn matches(&self, name: &str) -> bool {
        let key = slug(name);
        match self {
            Self::Graph { name: label, .. } | Self::File { name: label, .. } => {
                slug(label) == key || label == name
            }
        }
    }
}

fn built_in_scenarios(first_scale: &str, quick: bool, full: bool) -> Vec<Scenario> {
    let mut scenarios = vec![
        Scenario::Graph {
            name: "script".into(),
            graph: one_kind(Kind::Script {
                source: book_script().into(),
            }),
        },
        Scenario::Graph {
            name: "midi-distributor".into(),
            graph: one_kind(Kind::MidiDistributor {
                first: 0,
                last: 127,
                channels: String::new(),
            }),
        },
        Scenario::Graph {
            name: "distributor".into(),
            graph: one_kind(Kind::Distributor {
                scale: String::new(),
            }),
        },
        Scenario::Graph {
            name: "concentrator".into(),
            graph: one_kind(Kind::Concentrator {
                scale: String::new(),
            }),
        },
        Scenario::Graph {
            name: "midi-load".into(),
            graph: midi_load(),
        },
        Scenario::Graph {
            name: "book-change".into(),
            graph: book_change(),
        },
    ];
    if !quick {
        scenarios.push(Scenario::Graph {
            name: "configured-distributor".into(),
            graph: one_kind(Kind::Distributor {
                scale: first_scale.to_string(),
            }),
        });
    }
    if full {
        scenarios.push(Scenario::Graph {
            name: "eight-distributors".into(),
            graph: many_distributors(8),
        });
    }
    scenarios
}

fn resolve_repository(explicit: Option<&Path>) -> PathBuf {
    if let Some(path) = explicit {
        if !path.is_dir() {
            eprintln!(
                "Could not open repository {}: not a directory",
                path.display()
            );
            std::process::exit(1);
        }
        return path.to_path_buf();
    }
    for candidate in [
        PathBuf::from("data/repository"),
        PathBuf::from("../data/repository"),
        PathBuf::from("../../data/repository"),
    ] {
        if candidate.is_dir() {
            return candidate;
        }
    }
    eprintln!("pass --repository DIR");
    std::process::exit(1);
}

fn bench_host(repository: &Path) {
    summarize(
        "Library::instruments",
        time_n(6, || {
            let library = Library::read(repository).expect("library");
            let _ = library.instruments().expect("instruments");
        }),
    );
    let folder = FolderHost::new(Some(repository.to_path_buf()));
    summarize(
        "FolderHost::scale_names",
        time_n(6, || {
            let _ = folder.scale_names();
        }),
    );
    summarize(
        "FolderHost::scale(\"\")",
        time_n(6, || {
            let _ = folder.scale("");
        }),
    );
    summarize(
        "FolderHost::instrument_names",
        time_n(6, || {
            let _ = folder.instrument_names();
        }),
    );

    let host = share(FolderHost::new(Some(repository.to_path_buf())));
    let names = host.with(|inner| inner.scale_names());
    println!("scale names: {names:?}");
    summarize(
        "Kind::Distributor unconfigured ports()",
        time_n(6, || {
            let _ = Kind::Distributor {
                scale: String::new(),
            }
            .ports(&host);
        }),
    );
    if let Some(scale) = names.first() {
        let configured = Kind::Distributor {
            scale: scale.clone(),
        };
        summarize(
            &format!("Kind::Distributor scale={scale:?} ports()"),
            time_n(6, || {
                let _ = configured.ports(&host);
            }),
        );
        if let Ok(ports) = configured.ports(&host) {
            println!("  configured distributor ports: {}", ports.len());
        }
    }
    summarize(
        "Kind::MidiDistributor 0-127 ports()",
        time_n(12, || {
            let _ = Kind::MidiDistributor {
                first: 0,
                last: 127,
                channels: String::new(),
            }
            .ports(&host);
        }),
    );
    let script = book_script();
    summarize(
        "Kind::Script ports()",
        time_n(12, || {
            let _ = Kind::Script {
                source: script.into(),
            }
            .ports(&host);
        }),
    );
    summarize(
        "compile_script book_script",
        time_n(12, || {
            let _ = compile_script(script, &host);
        }),
    );
}

fn bench_with_counter(label: &str, repository: &Path, model: &Path, warmup: usize, frames: usize) {
    let counter = Arc::new(CountingHost::new(repository.to_path_buf()));
    let host = share(SharedCount(Arc::clone(&counter)));
    bench_paint(label, host, Some(model), Some(&counter), warmup, frames);
}

fn bench_paint(
    label: &str,
    host: aprint_pipeline::HostHandle,
    model: Option<&Path>,
    counter: Option<&CountingHost>,
    warmup: usize,
    frames: usize,
) {
    let mut editor = ModelEditor::new(host);
    if let Some(path) = model {
        editor
            .load_path(path)
            .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    }
    let ctx = egui::Context::default();
    for _ in 0..warmup {
        let _ = paint(&ctx, &mut editor);
    }
    if let Some(counter) = counter {
        counter.reset();
    }
    let mut ui = Vec::with_capacity(frames);
    let mut tess = Vec::with_capacity(frames);
    let mut total = Vec::with_capacity(frames);
    let mut shapes = 0;
    for _ in 0..frames {
        let (ui_ms, tess_ms, n) = paint(&ctx, &mut editor);
        ui.push(ui_ms);
        tess.push(tess_ms);
        total.push(ui_ms + tess_ms);
        shapes = n;
    }
    println!("\n== paint {label}  shapes {shapes} ==");
    summarize("  ui", ui);
    summarize("  tessellate", tess);
    summarize("  ui+tessellate", total);
    if let Some(counter) = counter {
        let (scale_names, scale, instrument_names, instrument_scale) = counter.snapshot();
        let frames = frames.max(1) as f64;
        println!(
            "  host calls per frame: scale_names {:.1}  scale {:.1}  instrument_names {:.1}  instrument_scale {:.1}",
            scale_names as f64 / frames,
            scale as f64 / frames,
            instrument_names as f64 / frames,
            instrument_scale as f64 / frames
        );
    }
}

fn paint(ctx: &egui::Context, editor: &mut ModelEditor) -> (f64, f64, usize) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(WIDTH, HEIGHT),
        )),
        ..Default::default()
    };
    let start = Instant::now();
    let output = ctx.run_ui(input, |ui| {
        editor.ui(ui);
    });
    let ui_ms = start.elapsed().as_secs_f64() * 1000.0;
    let shapes = output.shapes.len();
    let tess_start = Instant::now();
    let _ = ctx.tessellate(output.shapes, output.pixels_per_point);
    let tess_ms = tess_start.elapsed().as_secs_f64() * 1000.0;
    (ui_ms, tess_ms, shapes)
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = ((p / 100.0) * (sorted.len() as f64 - 1.0)).round() as usize;
    sorted[rank.min(sorted.len() - 1)]
}

fn summarize(label: &str, mut samples_ms: Vec<f64>) {
    samples_ms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mean = samples_ms.iter().sum::<f64>() / samples_ms.len().max(1) as f64;
    let p50 = percentile(&samples_ms, 50.0);
    println!(
        "{label}: n={}  mean {:.2} ms  p50 {:.2} ms  p95 {:.2} ms  min {:.2}  max {:.2}",
        samples_ms.len(),
        mean,
        p50,
        percentile(&samples_ms, 95.0),
        samples_ms.first().copied().unwrap_or(0.0),
        samples_ms.last().copied().unwrap_or(0.0),
    );
}

fn time_n(n: usize, mut body: impl FnMut()) -> Vec<f64> {
    let mut samples = Vec::with_capacity(n);
    for _ in 0..n {
        let start = Instant::now();
        body();
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples
}

fn write_model(path: &Path, graph: &Graph) {
    std::fs::write(path, write_graph(graph).expect("write graph")).expect("save model");
}

fn one_kind(kind: Kind) -> Graph {
    let mut graph = Graph::default();
    graph.add_node(kind, 80.0, 80.0);
    graph
}

fn many_distributors(count: usize) -> Graph {
    let mut graph = Graph::default();
    for i in 0..count {
        graph.add_node(
            Kind::Distributor {
                scale: String::new(),
            },
            40.0 + (i as f32) * 30.0,
            40.0 + (i as f32) * 20.0,
        );
    }
    graph
}

fn slug(name: &str) -> String {
    name.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}
