//! Book studio: menu, transport, canvas, and the book panel.
//!
//! Desktop tools open as their own OS windows. The browser keeps those tools
//! as floating windows inside this canvas.

#[cfg(not(target_arch = "wasm32"))]
#[path = "agent_desk.rs"]
mod agent_desk;
#[cfg(not(target_arch = "wasm32"))]
#[path = "agent_facts.rs"]
mod agent_facts;
#[cfg(not(target_arch = "wasm32"))]
#[path = "agent_files.rs"]
mod agent_files;
#[cfg(not(target_arch = "wasm32"))]
#[path = "agent_music.rs"]
mod agent_music;
#[cfg(not(target_arch = "wasm32"))]
#[path = "agent_script.rs"]
mod agent_script;
#[path = "agent_selection.rs"]
mod agent_selection;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc,
};
use web_time::Instant;

use aprint_host::Host;
use aprint_kernel::{
    add_merged, add_octaves, check, cut_span, default_ligature_mm, default_pick_mm, ligature_notes,
    merge_overlaps, pick_notes, replace_all_holes, scale_hole_times, shift_holes_from,
    transpose_semitones, ArrangeError, Book, Edit, Hole, HoleId, Issue, IssueKind, Mm, Scale,
    TimeUs, TrackDef, TrackIndex,
};
use aprint_playback::{notes_at, soundbank, AudioPlayer, PresetMap, WavZone};
#[cfg(target_arch = "wasm32")]
use aprint_repository::MemoryLibrary;
use aprint_repository::{InstalledInstrument, InstrumentSample, Library};
use eframe::egui;

use crate::display_metrics::{as_count, frame_us_from_cpu, DisplayMetrics, DisplaySample};
use crate::editor_ui;
use crate::icons;
use crate::instrument_editor::InstrumentEditor;
use crate::view::{
    edit_changes_holes, fit_height_px_per_mm, follow_origin_x_mm, format_minutes_seconds,
    fresh_hole_ids, hit_hole, hole_rect_mm, hole_screen_rect, hole_stroke_visible, holes_at_time,
    holes_in_time_span, holes_on_track_span, nudge_punch_mm, paste_delta_us, pitch_class_name,
    pitch_rgb, punch_ghost, reference_mark, ruler_step_us, shifted_paste, track_at,
    track_overlaps_view, track_span, zoom_about, zoom_box, TrackSpan, ViewTransform, FIT_MARGIN_MM,
};

const RULER_H: f32 = 24.0;

/// Platform help opened from the About menu.
const HELP_URL: &str = "https://www.barrel-organ-discovery.org";

/// Desktop archives of this studio, linked from the browser menu bar.
#[cfg(target_arch = "wasm32")]
const RELEASES_URL: &str = "https://github.com/barrelorgandiscovery/aprintproject-rust/releases";

/// Opens the platform help page. The web build uses a new browser tab.
/// The desktop build hands the address to the platform opener.
fn open_help_page(ctx: &egui::Context) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        ctx.open_url(egui::OpenUrl::new_tab(HELP_URL));
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = ctx;
        let mut child = help_command().spawn().map_err(|err| err.to_string())?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

#[cfg(all(not(target_arch = "wasm32"), target_os = "macos"))]
fn help_command() -> std::process::Command {
    let mut command = std::process::Command::new("open");
    command.arg(HELP_URL);
    command
}

#[cfg(all(not(target_arch = "wasm32"), target_os = "windows"))]
fn help_command() -> std::process::Command {
    let mut command = std::process::Command::new("cmd");
    command.args(["/C", "start", "", HELP_URL]);
    command
}

#[cfg(all(
    not(target_arch = "wasm32"),
    not(target_os = "macos"),
    not(target_os = "windows")
))]
fn help_command() -> std::process::Command {
    let mut command = std::process::Command::new("xdg-open");
    command.arg(HELP_URL);
    command
}

fn playback_zones<'a>(scale: &Scale, samples: &'a [InstrumentSample]) -> Vec<WavZone<'a>> {
    let map = PresetMap::from_scale(scale);
    let mut zones = Vec::new();
    for sample in samples {
        if !sample.mapped {
            continue;
        }
        let program = if sample.drum {
            map.drum_program()
        } else if let Some(program) = map.program(&sample.group) {
            program
        } else {
            continue;
        };
        zones.push(WavZone {
            program,
            key_lo: sample.key_lo,
            key_hi: sample.key_hi,
            root: sample.root,
            loop_start: sample.loop_start,
            loop_end: sample.loop_end,
            drum: sample.drum,
            bytes: &sample.bytes,
        });
    }
    zones
}

/// The sound bank built from the recordings of an instrument, if they make one.
fn bank_of(installed: &InstalledInstrument, samples: &[InstrumentSample]) -> Option<Vec<u8>> {
    if samples.is_empty() {
        return None;
    }
    soundbank(
        &installed.instrument.name,
        &playback_zones(&installed.instrument.scale, samples),
    )
    .ok()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Pan,
    Create,
    Punch,
    Select,
    SelectTime,
    SelectTracks,
    Space,
    ScaleTimes,
    ZoomBox,
    PlayAtTime,
    #[cfg(not(target_arch = "wasm32"))]
    Lua,
}

enum InstrumentNote {
    None,
    Ready(String),
    Problem(String),
}

/// Play was pressed and the audio is being rendered off the UI thread.
#[cfg(not(target_arch = "wasm32"))]
struct PreparingPlay {
    job: aprint_playback::Preparation,
    /// Open book this audio belongs to.
    index: usize,
    /// Status shown once the sound starts.
    status: String,
}

enum Gesture {
    None,
    Pan,
    Audition,
    Rubber {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        secondary: bool,
        shift: bool,
        ctrl: bool,
    },
}

enum Pending {
    OpenBook,
    Save,
    SaveAs,
    Save2010,
    #[cfg(not(target_arch = "wasm32"))]
    OpenFolder,
    ImportMidi,
    #[cfg(not(target_arch = "wasm32"))]
    ExportWav,
    #[cfg(not(target_arch = "wasm32"))]
    ExportOgg,
    #[cfg(not(target_arch = "wasm32"))]
    ExportMovie,
    #[cfg(not(target_arch = "wasm32"))]
    ExportPdf,
}

/// What the next canvas pass should do to the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PendingView {
    None,
    /// Fit the paper height and keep the current time.
    FitHeight,
    /// Fit the paper height and show the start of the book.
    ShowStart,
}

/// One open book's canvas and the instrument that renders its sound.
#[derive(Debug)]
struct DocumentView {
    transform: ViewTransform,
    /// Horizontal zoom of the staff score, independent of the carton.
    score_px_per_mm: f64,
    /// Readable score zoom has been chosen for this book.
    score_zoom_ready: bool,
    pending: PendingView,
    /// Instrument whose bank is loaded for this book, when one is.
    instrument: Option<String>,
    /// Row highlighted in the instrument list.
    selected_instrument: Option<String>,
    /// Rendered bank. Empty when this book has no playable instrument.
    soundfont: Option<Vec<u8>>,
    /// Playhead of this book while it is not the one whose audio is running.
    playhead_us: i64,
    /// MIDI notes that found no track when this book was imported.
    unmatched: Vec<aprint_formats::UnmatchedNote>,
}

impl DocumentView {
    fn at_start() -> Self {
        Self {
            transform: ViewTransform {
                origin_x_mm: 0.0,
                origin_y_mm: 0.0,
                px_per_mm: 4.0,
            },
            score_px_per_mm: 3.5,
            score_zoom_ready: false,
            pending: PendingView::ShowStart,
            instrument: None,
            selected_instrument: None,
            soundfont: None,
            playhead_us: 0,
            unmatched: Vec::new(),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn run(
    host: Host,
    repository: Option<PathBuf>,
    book: Option<PathBuf>,
    link: crate::AgentLink,
) -> eframe::Result<()> {
    // One frame queued keeps the book view responsive.
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: wgpu_options(),
        ..Default::default()
    };
    eframe::run_native(
        "APrint Studio",
        options,
        Box::new(move |cc| {
            crate::theme::install(&cc.egui_ctx);
            let mut app = StudioApp::new(
                host,
                repository,
                book,
                Some(link.inbox),
                Some(link.client),
                link.local,
            );
            app.begin_mcp(link.server, link.port);
            Ok(Box::new(app))
        }),
    )
}

/// Answers `agent` without a window, until every client is gone.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn serve_headless(
    host: Host,
    repository: Option<PathBuf>,
    book: Option<PathBuf>,
    agent: aprint_host::AgentInbox,
) {
    // The app keeps no client: the last one to go ends the loop.
    StudioApp::new(host, repository, book, Some(agent), None, None).serve_headless();
}

/// Starts the same studio on a page canvas. `runner` must outlive the page.
#[cfg(target_arch = "wasm32")]
pub(crate) async fn start(
    runner: &eframe::WebRunner,
    canvas: web_sys::HtmlCanvasElement,
) -> Result<(), wasm_bindgen::JsValue> {
    crate::preferences::begin_session(None);
    let options = eframe::WebOptions {
        wgpu_options: wgpu_options(),
        ..Default::default()
    };
    runner
        .start(
            canvas,
            options,
            Box::new(|cc| {
                log_selected_wgpu(cc);
                crate::theme::install(&cc.egui_ctx);
                let mut host = Host::new();
                aprint_app::load_extensions(&mut host);
                let mut app = StudioApp::new(host, None, None, None, None);
                app.begin_web_library(&cc.egui_ctx);
                app.begin_web_book(&cc.egui_ctx);
                Ok(Box::new(app))
            }),
        )
        .await
}

fn wgpu_options() -> eframe::egui_wgpu::WgpuConfiguration {
    let options = eframe::egui_wgpu::WgpuConfiguration {
        surface: eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY,
        ..Default::default()
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        options
    }
    #[cfg(target_arch = "wasm32")]
    {
        firefox_wgpu_options(options)
    }
}

#[cfg(target_arch = "wasm32")]
fn firefox_wgpu_options(
    mut options: eframe::egui_wgpu::WgpuConfiguration,
) -> eframe::egui_wgpu::WgpuConfiguration {
    if firefox() {
        if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_setup {
            // Firefox exposes `navigator.gpu` and then presents a black canvas.
            // Once WebGPU is detected, wgpu will not fall back, so ask for WebGL2.
            setup.instance_descriptor.backends = eframe::egui_wgpu::wgpu::Backends::GL;
        }
        log::info!("Firefox WebGPU presents a black canvas; using the wgpu WebGL2 backend.");
    }
    options
}

#[cfg(target_arch = "wasm32")]
fn firefox() -> bool {
    web_sys::window()
        .and_then(|window| window.navigator().user_agent().ok())
        .is_some_and(|agent| agent.contains("Firefox"))
}

/// Logs the adapter wgpu created. The page script has already logged the
/// browser's WebGPU and WebGL report, which remains when device creation fails.
#[cfg(target_arch = "wasm32")]
fn log_selected_wgpu(cc: &eframe::CreationContext<'_>) {
    let Some(state) = cc.wgpu_render_state.as_ref() else {
        log::warn!("wgpu render state is missing");
        return;
    };
    let info = state.adapter.get_info();
    log::info!(
        "wgpu selected {}",
        eframe::egui_wgpu::adapter_info_summary(&info)
    );
    log::info!("wgpu surface format: {:?}", state.target_format);
    log::info!("wgpu adapter features: {:?}", state.adapter.features());
    log::info!("wgpu adapter limits: {:?}", state.adapter.limits());
    let downlevel = state.adapter.get_downlevel_capabilities();
    log::info!(
        "wgpu downlevel: webgpu_compliant={} shader_model={:?} flags={:?}",
        downlevel.is_webgpu_compliant(),
        downlevel.shader_model,
        downlevel.flags
    );
    log::info!("wgpu device features: {:?}", state.device.features());
    log::info!("wgpu device limits: {:?}", state.device.limits());
}

/// Which Preferences page is in front. Labels is first, as in the stacked panel.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, PartialEq, Eq)]
enum PreferencesPage {
    Labels,
    Toolbar,
    Startup,
    Assistant,
}

struct StudioApp {
    host: Host,
    player: AudioPlayer,
    soundfont: Option<Vec<u8>>,
    /// Repository instrument currently loaded into `soundfont`.
    instrument_for: Option<String>,
    library: Option<Library>,
    #[cfg(target_arch = "wasm32")]
    web_library: MemoryLibrary,
    #[cfg(target_arch = "wasm32")]
    web_library_port: Option<crate::web_library::Port>,
    #[cfg(target_arch = "wasm32")]
    web_book_port: Option<crate::web_book::Port>,
    /// Query-book error kept until the shipped library finishes loading.
    #[cfg(target_arch = "wasm32")]
    web_book_error: Option<String>,
    /// Play was asked for before the book's shipped instrument arrived.
    #[cfg(target_arch = "wasm32")]
    pending_play: bool,
    instruments: Vec<InstalledInstrument>,
    scales: Vec<Scale>,
    selected_instrument: Option<String>,
    working_scale: Option<Scale>,
    view: ViewTransform,
    /// One entry per open book, in the same order as the host documents.
    document_views: Vec<DocumentView>,
    selection: HashSet<HoleId>,
    /// Where the selection was dragged.
    drags: agent_selection::Drags,
    clipboard: Vec<Hole>,
    tool: Tool,
    /// Width of the punch die, in millimetres.
    punch_mm: f64,
    /// Pointer on the book while Punch is the tool, in millimetres.
    punch_hover: Option<(f64, f64)>,
    preferences_open: bool,
    #[cfg(not(target_arch = "wasm32"))]
    preferences_page: PreferencesPage,
    draft_command_labels: bool,
    draft_tool_labels: bool,
    #[cfg(not(target_arch = "wasm32"))]
    draft_toolbar_exports: bool,
    #[cfg(not(target_arch = "wasm32"))]
    draft_reload_last_instrument_folder: bool,
    #[cfg(not(target_arch = "wasm32"))]
    draft_ai_enabled: bool,
    #[cfg(not(target_arch = "wasm32"))]
    draft_ai_provider: String,
    #[cfg(not(target_arch = "wasm32"))]
    draft_ai_model: String,
    #[cfg(not(target_arch = "wasm32"))]
    draft_ai_base_url: String,
    #[cfg(not(target_arch = "wasm32"))]
    draft_ai_key: String,
    #[cfg(not(target_arch = "wasm32"))]
    draft_ai_send_book: bool,
    #[cfg(not(target_arch = "wasm32"))]
    draft_ai_send_holes: bool,
    #[cfg(not(target_arch = "wasm32"))]
    draft_ai_max_steps: u64,
    #[cfg(not(target_arch = "wasm32"))]
    ai_test_status: Option<String>,
    gesture: Gesture,
    /// Playhead in microseconds when playback is stopped. Playback uses the player clock.
    playhead_us: i64,
    audition_holes: HashSet<HoleId>,
    color_by_pitch: bool,
    color_by_stop: bool,
    /// Draw the reference edge at the start of the book. Saved in preferences.
    show_reference_edge: bool,
    /// Draw the piano-roll score under the carton. Saved in preferences.
    show_score: bool,
    /// Fold the score strip to its title bar. Saved in preferences.
    score_folded: bool,
    /// Height of the score strip, in points. Saved in preferences.
    score_height: f32,
    /// Horizontal zoom of the staff score, in points per millimetre.
    score_px_per_mm: f64,
    /// Last score time width, used to keep the playhead on the staff.
    score_width_px: f32,
    /// Last carton width, used to compare the two time spans while playing.
    carton_width_px: f32,
    /// Carton paint waiting to be joined with the score paint for the HUD.
    pending_paint: Option<(PaintLoad, Instant, egui::Rect)>,
    brief_index: Option<usize>,
    brief_title: String,
    brief_author: String,
    brief_arranger: String,
    brief_genre: String,
    brief_instrument: String,
    brief_description: String,
    /// Derived staff reading, rebuilt when the open book or its hole count changes.
    staff_cache: Option<(usize, usize, aprint_kernel::StaffScore)>,
    /// Checker findings, rebuilt when the open book or its edit stamp changes.
    issue_cache: Option<IssueCache>,
    midi_import: Option<crate::midi_import::MidiImportDraft>,
    pending_view: PendingView,
    playing: bool,
    /// Open book whose rendered audio is running.
    playing_index: Option<usize>,
    /// Dropping this cancels the render.
    #[cfg(not(target_arch = "wasm32"))]
    preparing: Option<PreparingPlay>,
    /// End of the preview an agent started. The open book is not playing then.
    preview_end_us: Option<i64>,
    scroll_to: Option<HoleId>,
    /// Time to bring into view when a leftover MIDI note has no hole yet.
    scroll_us: Option<i64>,
    semitones: i32,
    transpose_open: bool,
    #[cfg(not(target_arch = "wasm32"))]
    movie_open: bool,
    #[cfg(not(target_arch = "wasm32"))]
    movie_width: u32,
    #[cfg(not(target_arch = "wasm32"))]
    movie_height: u32,
    #[cfg(not(target_arch = "wasm32"))]
    movie_layers: aprint_video::MovieLayers,
    #[cfg(not(target_arch = "wasm32"))]
    pdf_open: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pdf_paper: aprint_print::Paper,
    #[cfg(not(target_arch = "wasm32"))]
    pdf_orientation: aprint_print::Orientation,
    new_book: Option<crate::new_book::NewBook>,
    pending: Option<Pending>,
    /// Book index waiting for a close decision because it has unsaved edits.
    close_confirm: Option<usize>,
    /// Close this book after the next successful save.
    close_after_save: Option<usize>,
    instrument_window: Option<InstrumentEditor>,
    /// Set after a close click while the instrument editor still has unsaved edits.
    discard_instrument_edits: bool,
    #[cfg(not(target_arch = "wasm32"))]
    model_tools: crate::model_tool::ModelTools,
    #[cfg(not(target_arch = "wasm32"))]
    script_desk: crate::script_desk::ScriptDesk,
    #[cfg(not(target_arch = "wasm32"))]
    tool_desk: crate::tool_desk::ToolDesk,
    #[cfg(not(target_arch = "wasm32"))]
    lua_tool: Option<aprint_pipeline::BookTool>,
    #[cfg(not(target_arch = "wasm32"))]
    lua_tool_name: Option<String>,
    #[cfg(not(target_arch = "wasm32"))]
    lua_session: Option<std::sync::Arc<std::sync::Mutex<aprint_pipeline::SessionBinding>>>,
    #[cfg(not(target_arch = "wasm32"))]
    lua_overlays: Vec<aprint_pipeline::ToolOverlay>,
    #[cfg(not(target_arch = "wasm32"))]
    lua_dragging: bool,
    /// Last pointer sent to `mouse_moved`, so a still pointer does not rerun Lua.
    #[cfg(not(target_arch = "wasm32"))]
    lua_last_pointer: Option<aprint_pipeline::ToolPointer>,
    #[cfg(not(target_arch = "wasm32"))]
    assistant_desk: crate::assistant_desk::AssistantDesk,
    #[cfg(not(target_arch = "wasm32"))]
    agent_client: Option<aprint_host::AgentClient>,
    #[cfg(not(target_arch = "wasm32"))]
    local_mcp: Option<aprint_app::LocalMcp>,
    #[cfg(not(target_arch = "wasm32"))]
    agent_wake_armed: bool,
    #[cfg(not(target_arch = "wasm32"))]
    recognition: Option<crate::recognition::TrainerApp>,
    #[cfg(not(target_arch = "wasm32"))]
    capture: Option<crate::capture::CaptureApp>,
    /// Book-image tiles for the book that was just written from a video.
    #[cfg(not(target_arch = "wasm32"))]
    strip: Option<crate::capture::StripBackground>,
    status: String,
    /// Thousandths done while a WAV, Ogg, or movie is being written.
    #[cfg(not(target_arch = "wasm32"))]
    export_progress: Option<Arc<AtomicU32>>,
    /// Set when the status-bar Cancel is pressed. The worker stops before the next frame.
    #[cfg(not(target_arch = "wasm32"))]
    export_cancel: Option<Arc<AtomicBool>>,
    /// Cancel was pressed and the worker has not stopped yet.
    #[cfg(not(target_arch = "wasm32"))]
    export_stopping: bool,
    /// A file chooser is open on a worker. A second chooser waits, so this
    /// window can keep answering the compositor.
    file_dialog: bool,
    files: crate::files::Port,
    display: DisplayMetrics,
    /// Previous frame CPU, excluding the vsync wait.
    frame_us: Option<u32>,
    /// Agent inbox. Present on the desktop so MCP and the assistant share the desk.
    #[cfg(not(target_arch = "wasm32"))]
    agent: Option<agent_desk::AgentSlot>,
    /// The MCP listener, while it runs.
    #[cfg(not(target_arch = "wasm32"))]
    mcp_server: Option<aprint_app::McpServer>,
    #[cfg(not(target_arch = "wasm32"))]
    mcp_port: u16,
    /// Why the listener did not start. Empty when it did.
    #[cfg(not(target_arch = "wasm32"))]
    mcp_error: String,
    #[cfg(not(target_arch = "wasm32"))]
    draft_mcp_enabled: bool,
    /// Files an agent asked for, being written on a worker.
    #[cfg(not(target_arch = "wasm32"))]
    jobs: agent_files::Jobs,
    /// Named control or hole the agent asked the person to look at.
    guide: Option<String>,
    /// Window id last focused by the agent.
    #[cfg(not(target_arch = "wasm32"))]
    focus_window: String,
    /// Pierre Louis splash, shown on the first frames of a launch.
    splash: crate::splash::Splash,
}

impl StudioApp {
    fn new(
        host: Host,
        repository: Option<PathBuf>,
        book: Option<PathBuf>,
        agent: Option<aprint_host::AgentInbox>,
        agent_client: Option<aprint_host::AgentClient>,
        #[cfg(not(target_arch = "wasm32"))] local_mcp: Option<aprint_app::LocalMcp>,
    ) -> Self {
        #[cfg(target_arch = "wasm32")]
        let _ = agent_client;
        #[cfg(target_arch = "wasm32")]
        let _ = agent;
        let pending_view = if host.active_book().is_some() {
            PendingView::ShowStart
        } else {
            PendingView::None
        };
        let document_views = (0..host.document_count())
            .map(|index| {
                let mut view = DocumentView::at_start();
                view.pending = if host.active_index() == Some(index) {
                    pending_view
                } else {
                    PendingView::ShowStart
                };
                view
            })
            .collect();
        let mut app = Self {
            host,
            player: AudioPlayer::new(),
            soundfont: None,
            instrument_for: None,
            library: None,
            #[cfg(target_arch = "wasm32")]
            web_library: MemoryLibrary::new(),
            #[cfg(target_arch = "wasm32")]
            web_library_port: None,
            #[cfg(target_arch = "wasm32")]
            web_book_port: None,
            #[cfg(target_arch = "wasm32")]
            web_book_error: None,
            #[cfg(target_arch = "wasm32")]
            pending_play: false,
            instruments: Vec::new(),
            scales: Vec::new(),
            selected_instrument: None,
            working_scale: None,
            view: ViewTransform {
                origin_x_mm: 0.0,
                origin_y_mm: 0.0,
                px_per_mm: 4.0,
            },
            document_views,
            selection: HashSet::new(),
            drags: agent_selection::Drags::default(),
            clipboard: Vec::new(),
            tool: Tool::Create,
            punch_mm: 5.0,
            punch_hover: None,
            preferences_open: false,
            #[cfg(not(target_arch = "wasm32"))]
            preferences_page: PreferencesPage::Labels,
            draft_command_labels: true,
            draft_tool_labels: true,
            #[cfg(not(target_arch = "wasm32"))]
            draft_toolbar_exports: true,
            #[cfg(not(target_arch = "wasm32"))]
            draft_reload_last_instrument_folder: true,
            #[cfg(not(target_arch = "wasm32"))]
            draft_ai_enabled: false,
            #[cfg(not(target_arch = "wasm32"))]
            draft_ai_provider: "off".into(),
            #[cfg(not(target_arch = "wasm32"))]
            draft_ai_model: String::new(),
            #[cfg(not(target_arch = "wasm32"))]
            draft_ai_base_url: String::new(),
            #[cfg(not(target_arch = "wasm32"))]
            draft_ai_key: String::new(),
            #[cfg(not(target_arch = "wasm32"))]
            draft_ai_send_book: true,
            #[cfg(not(target_arch = "wasm32"))]
            draft_ai_send_holes: false,
            #[cfg(not(target_arch = "wasm32"))]
            draft_ai_max_steps: 24,
            #[cfg(not(target_arch = "wasm32"))]
            ai_test_status: None,
            gesture: Gesture::None,
            playhead_us: 0,
            audition_holes: HashSet::new(),
            color_by_pitch: false,
            color_by_stop: true,
            show_reference_edge: crate::preferences::current().reference_edge,
            show_score: crate::preferences::current().score_shown,
            score_folded: crate::preferences::current().score_folded,
            score_height: crate::preferences::current().score_height,
            score_px_per_mm: 3.5,
            score_width_px: 800.0,
            carton_width_px: 800.0,
            pending_paint: None,
            brief_index: None,
            brief_title: String::new(),
            brief_author: String::new(),
            brief_arranger: String::new(),
            brief_genre: String::new(),
            brief_instrument: String::new(),
            brief_description: String::new(),
            staff_cache: None,
            issue_cache: None,
            midi_import: None,
            pending_view,
            playing: false,
            playing_index: None,
            #[cfg(not(target_arch = "wasm32"))]
            preparing: None,
            preview_end_us: None,
            scroll_to: None,
            scroll_us: None,
            semitones: 0,
            transpose_open: false,
            #[cfg(not(target_arch = "wasm32"))]
            movie_open: false,
            #[cfg(not(target_arch = "wasm32"))]
            movie_width: aprint_video::DEFAULT_WIDTH,
            #[cfg(not(target_arch = "wasm32"))]
            movie_height: aprint_video::DEFAULT_HEIGHT,
            #[cfg(not(target_arch = "wasm32"))]
            movie_layers: aprint_video::MovieLayers::default(),
            #[cfg(not(target_arch = "wasm32"))]
            pdf_open: false,
            #[cfg(not(target_arch = "wasm32"))]
            pdf_paper: aprint_print::Paper::A4,
            #[cfg(not(target_arch = "wasm32"))]
            pdf_orientation: aprint_print::Orientation::Portrait,
            new_book: None,
            pending: None,
            close_confirm: None,
            close_after_save: None,
            instrument_window: None,
            discard_instrument_edits: false,
            #[cfg(not(target_arch = "wasm32"))]
            model_tools: crate::model_tool::ModelTools::new(),
            #[cfg(not(target_arch = "wasm32"))]
            script_desk: crate::script_desk::ScriptDesk::new(),
            #[cfg(not(target_arch = "wasm32"))]
            tool_desk: crate::tool_desk::ToolDesk::new(),
            #[cfg(not(target_arch = "wasm32"))]
            lua_tool: None,
            #[cfg(not(target_arch = "wasm32"))]
            lua_tool_name: None,
            #[cfg(not(target_arch = "wasm32"))]
            lua_session: None,
            #[cfg(not(target_arch = "wasm32"))]
            lua_overlays: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            lua_dragging: false,
            #[cfg(not(target_arch = "wasm32"))]
            lua_last_pointer: None,
            #[cfg(not(target_arch = "wasm32"))]
            assistant_desk: crate::assistant_desk::AssistantDesk::new(),
            #[cfg(not(target_arch = "wasm32"))]
            agent_client,
            #[cfg(not(target_arch = "wasm32"))]
            local_mcp,
            #[cfg(not(target_arch = "wasm32"))]
            agent_wake_armed: false,
            #[cfg(not(target_arch = "wasm32"))]
            recognition: None,
            #[cfg(not(target_arch = "wasm32"))]
            capture: None,
            #[cfg(not(target_arch = "wasm32"))]
            strip: None,
            status: if cfg!(target_arch = "wasm32") {
                crate::i18n::t().welcome_web.into()
            } else {
                crate::i18n::t().welcome_native.into()
            },
            file_dialog: false,
            #[cfg(not(target_arch = "wasm32"))]
            export_progress: None,
            #[cfg(not(target_arch = "wasm32"))]
            export_cancel: None,
            #[cfg(not(target_arch = "wasm32"))]
            export_stopping: false,
            files: crate::files::Port::new(),
            display: DisplayMetrics::default(),
            frame_us: None,
            #[cfg(not(target_arch = "wasm32"))]
            agent: agent.map(agent_desk::AgentSlot::new),
            #[cfg(not(target_arch = "wasm32"))]
            mcp_server: None,
            #[cfg(not(target_arch = "wasm32"))]
            mcp_port: aprint_host::AGENT_PORT,
            #[cfg(not(target_arch = "wasm32"))]
            mcp_error: String::new(),
            #[cfg(not(target_arch = "wasm32"))]
            draft_mcp_enabled: false,
            #[cfg(not(target_arch = "wasm32"))]
            jobs: agent_files::Jobs::default(),
            guide: None,
            #[cfg(not(target_arch = "wasm32"))]
            focus_window: "studio".into(),
            splash: crate::splash::Splash::start(),
        };
        #[cfg(not(target_arch = "wasm32"))]
        let repository = crate::preferences::startup_instrument_folder(repository);
        if let Some(path) = repository {
            app.open_library(&path);
        }
        #[cfg(target_arch = "wasm32")]
        {
            app.status = crate::i18n::t().loading_instruments.into();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = book {
            app.open_book_path(path);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = book;
        app
    }

    fn refresh_title(&self, ctx: &egui::Context) {
        let marker = if self.host.is_dirty() { "*" } else { "" };
        let title = if self.host.active_book().is_some() {
            let name = self
                .host
                .active_path()
                .and_then(Path::file_name)
                .and_then(|name| name.to_str())
                .unwrap_or("untitled");
            format!("APrint Studio — {name}{marker}")
        } else {
            format!("APrint Studio{marker}")
        };
        #[cfg(target_arch = "wasm32")]
        {
            let _ = ctx;
            if let Some(document) = web_sys::window().and_then(|window| window.document()) {
                document.set_title(&title);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.model_tools.captures_keys() {
            return;
        }
        enum Press {
            Book(crate::accelerators::BookCommand),
            Punch(i32),
        }
        let action = ctx.input_mut(|input| {
            if let Some(command) = crate::accelerators::take_book_command(input) {
                return Some(Press::Book(command));
            }
            if self.tool == Tool::Punch && input.key_pressed(egui::Key::Plus) {
                Some(Press::Punch(1))
            } else if self.tool == Tool::Punch && input.key_pressed(egui::Key::Minus) {
                Some(Press::Punch(-1))
            } else {
                None
            }
        });
        #[cfg(not(target_arch = "wasm32"))]
        if action.is_none() && self.tool == Tool::Lua {
            self.lua_keys(ctx);
        }
        let Some(action) = action else {
            return;
        };
        use crate::accelerators::BookCommand;
        match action {
            Press::Book(BookCommand::New) => self.begin_new_book(),
            Press::Book(BookCommand::Open) => self.pending = Some(Pending::OpenBook),
            Press::Book(BookCommand::Save) => self.pending = Some(Pending::Save),
            Press::Book(BookCommand::Close) => {
                if let Some(index) = self.host.active_index() {
                    self.request_close_book(index);
                }
            }
            Press::Book(BookCommand::Undo) => self.undo(),
            Press::Book(BookCommand::Redo) => self.redo(),
            Press::Book(BookCommand::SelectAll) => self.select_all(),
            Press::Book(BookCommand::ClearSelection) => self.clear_selection(),
            Press::Book(BookCommand::Copy) => self.copy_selection(),
            Press::Book(BookCommand::Paste) => self.paste(),
            Press::Book(BookCommand::Delete) => self.delete_selection(),
            Press::Punch(steps) => self.nudge_punch(steps),
        }
    }

    /// A File-menu command that opens a chooser. It stays on screen, greyed,
    /// while one chooser is already open.
    fn file_chooser_command(
        &self,
        ui: &mut egui::Ui,
        icon: char,
        label: &str,
        shortcut: Option<&egui::KeyboardShortcut>,
    ) -> egui::Response {
        let response = editor_ui::menu_command(ui, !self.file_dialog, icon, label, shortcut);
        if self.file_dialog {
            response.on_disabled_hover_text(crate::i18n::t().file_window_open)
        } else {
            response
        }
    }

    /// A File-menu export. Grey while a chooser is open, or when no book is open.
    #[cfg(not(target_arch = "wasm32"))]
    fn export_command(&self, ui: &mut egui::Ui, icon: char, label: &str) -> egui::Response {
        let enabled = self.host.active_book().is_some() && !self.file_dialog;
        let response = editor_ui::menu_command(ui, enabled, icon, label, None);
        if self.file_dialog {
            response.on_disabled_hover_text(crate::i18n::t().file_window_open)
        } else if self.host.active_book().is_none() {
            response.on_disabled_hover_text(crate::i18n::t().open_book_first)
        } else {
            response
        }
    }

    fn menus(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        // Commands close the menu on click. View stays open so both color
        // checkboxes can be toggled without reopening it.
        let view_menu = egui::menu::MenuConfig::default()
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        // The right side must not borrow `self`: both `Sides` closures are
        // built together, and the left side already mutates the app.
        let open_help = std::cell::Cell::new(false);
        egui::MenuBar::new().ui(ui, |ui| {
            egui::Sides::new().show(
                ui,
                |ui| {
                    ui.menu_button(text.menu_file, |ui| {
                        if editor_ui::menu_command(
                            ui,
                            true,
                            icons::NEW_BOOK,
                            text.file_new_book,
                            Some(&crate::accelerators::NEW),
                        )
                        .clicked()
                        {
                            self.begin_new_book();
                        }
                        if editor_ui::menu_command(
                            ui,
                            true,
                            icons::IMPORT,
                            text.file_import_midi,
                            None,
                        )
                        .clicked()
                        {
                            self.begin_midi_import();
                        }
                        if self
                            .file_chooser_command(
                                ui,
                                icons::BOOK,
                                text.file_open_book,
                                Some(&crate::accelerators::OPEN),
                            )
                            .clicked()
                        {
                            self.pending = Some(Pending::OpenBook);
                        }
                        #[cfg(not(target_arch = "wasm32"))]
                        if let Some(path) = editor_ui::recent_menu(
                            ui,
                            icons::BOOK,
                            text.file_open_recent_book,
                            text.recent_empty_books,
                            &crate::preferences::recent_books(),
                        ) {
                            self.open_recent_book(ui.ctx(), path);
                        }
                        if self
                            .file_chooser_command(
                                ui,
                                icons::SAVE,
                                text.file_save,
                                Some(&crate::accelerators::SAVE),
                            )
                            .clicked()
                        {
                            self.pending = Some(Pending::Save);
                        }
                        if self
                            .file_chooser_command(ui, icons::SAVE_AS, text.file_save_as, None)
                            .on_hover_text(text.hover_save_as)
                            .clicked()
                        {
                            self.pending = Some(Pending::SaveAs);
                        }
                        if self
                            .file_chooser_command(ui, icons::SAVE_AS, text.file_save_2010, None)
                            .clicked()
                        {
                            self.pending = Some(Pending::Save2010);
                        }
                        if editor_ui::menu_command(
                            ui,
                            self.host.active_index().is_some(),
                            icons::CLOSE,
                            text.file_close,
                            Some(&crate::accelerators::CLOSE),
                        )
                        .clicked()
                        {
                            if let Some(index) = self.host.active_index() {
                                self.request_close_book(index);
                            }
                        }
                        #[cfg(not(target_arch = "wasm32"))]
                        {
                            ui.separator();
                            if self
                                .export_command(ui, icons::SAVE_AS, text.file_export_wav)
                                .clicked()
                            {
                                self.pending = Some(Pending::ExportWav);
                            }
                            if self
                                .export_command(ui, icons::SAVE_AS, text.file_export_ogg)
                                .clicked()
                            {
                                self.pending = Some(Pending::ExportOgg);
                            }
                            if self
                                .export_command(ui, icons::FILM, text.file_export_movie)
                                .on_hover_text(text.file_export_movie_hover)
                                .clicked()
                            {
                                self.movie_open = true;
                            }
                            if self
                                .export_command(ui, icons::BOOK, text.file_export_pdf)
                                .on_hover_text(text.file_export_pdf_hover)
                                .clicked()
                            {
                                self.pdf_open = true;
                            }
                        }
                        #[cfg(not(target_arch = "wasm32"))]
                        {
                            ui.separator();
                            if self
                                .file_chooser_command(
                                    ui,
                                    icons::FOLDER,
                                    text.file_open_folder,
                                    None,
                                )
                                .clicked()
                            {
                                self.pending = Some(Pending::OpenFolder);
                            }
                            if let Some(path) = editor_ui::recent_menu(
                                ui,
                                icons::FOLDER,
                                text.file_open_recent_folder,
                                text.recent_empty_folders,
                                &crate::preferences::recent_instrument_folders(),
                            ) {
                                self.open_recent_folder(path);
                            }
                            if editor_ui::command_button(
                                ui,
                                icons::RESTORE,
                                text.file_restore_scales,
                            )
                            .clicked()
                            {
                                self.restore_shipped();
                            }
                        }
                        ui.separator();
                        if editor_ui::command_button(ui, icons::PREFERENCES, text.file_preferences)
                            .clicked()
                        {
                            self.open_preferences();
                        }
                    });
                    ui.menu_button(text.menu_edit, |ui| {
                        if editor_ui::menu_command(
                            ui,
                            true,
                            icons::UNDO,
                            text.edit_undo,
                            Some(&crate::accelerators::UNDO),
                        )
                        .clicked()
                        {
                            self.undo();
                        }
                        if editor_ui::menu_command(
                            ui,
                            true,
                            icons::REDO,
                            text.edit_redo,
                            Some(&crate::accelerators::REDO),
                        )
                        .clicked()
                        {
                            self.redo();
                        }
                        ui.separator();
                        if editor_ui::menu_command(
                            ui,
                            true,
                            icons::SELECT_ALL,
                            text.edit_select_all,
                            Some(&crate::accelerators::SELECT_ALL),
                        )
                        .clicked()
                        {
                            self.select_all();
                        }
                        if editor_ui::menu_command(
                            ui,
                            true,
                            icons::CLEAR_SELECTION,
                            text.clear_selection,
                            Some(&crate::accelerators::CLEAR_SELECTION),
                        )
                        .clicked()
                        {
                            self.clear_selection();
                        }
                        if editor_ui::menu_command(
                            ui,
                            true,
                            icons::DELETE,
                            text.edit_delete,
                            Some(&crate::accelerators::DELETE),
                        )
                        .clicked()
                        {
                            self.delete_selection();
                        }
                        if editor_ui::menu_command(
                            ui,
                            true,
                            icons::COPY,
                            text.edit_copy,
                            Some(&crate::accelerators::COPY),
                        )
                        .clicked()
                        {
                            self.copy_selection();
                        }
                        if editor_ui::menu_command(
                            ui,
                            true,
                            icons::PASTE,
                            text.edit_paste,
                            Some(&crate::accelerators::PASTE),
                        )
                        .clicked()
                        {
                            self.paste();
                        }
                        ui.separator();
                        if editor_ui::command_button(ui, icons::MERGE, text.edit_merge).clicked() {
                            self.merge();
                        }
                        if editor_ui::command_button(ui, icons::TRANSPOSE, text.edit_transpose)
                            .clicked()
                        {
                            self.transpose_open = true;
                        }
                        ui.separator();
                        if self
                            .arrange_menu_command(ui, icons::OCTAVE_UP, text.score_octave_up)
                            .clicked()
                        {
                            self.octave(12);
                        }
                        if self
                            .arrange_menu_command(ui, icons::OCTAVE_DOWN, text.score_octave_down)
                            .clicked()
                        {
                            self.octave(-12);
                        }
                        if self
                            .arrange_menu_command(ui, icons::PICK, text.score_pick)
                            .clicked()
                        {
                            self.pick_selection();
                        }
                        if self
                            .arrange_menu_command(ui, icons::LIGATURE, text.score_ligature)
                            .clicked()
                        {
                            self.ligature_selection();
                        }
                    });
                    #[cfg(not(target_arch = "wasm32"))]
                    ui.menu_button(text.menu_tools, |ui| {
                        if editor_ui::command_button(ui, icons::INSTRUMENT, text.tools_instrument)
                            .clicked()
                        {
                            self.open_instrument_editor();
                        }
                        if editor_ui::command_button(ui, icons::MODEL, text.tools_model_editor)
                            .clicked()
                        {
                            self.model_tools.open_editor();
                        }
                        if editor_ui::command_button(ui, icons::SCRIPTS, text.tools_scripts)
                            .clicked()
                        {
                            self.script_desk.toggle();
                        }
                        if editor_ui::command_button(ui, icons::LUA_TOOLS, text.tools_lua_tools)
                            .clicked()
                        {
                            self.tool_desk.toggle();
                        }
                        if editor_ui::command_button(ui, icons::ASSISTANT, text.tools_assistant)
                            .on_hover_text(text.tools_assistant_hover)
                            .clicked()
                        {
                            self.assistant_desk.toggle();
                        }
                        if editor_ui::command_button(ui, icons::BOOK, text.tools_recognition)
                            .clicked()
                        {
                            self.open_recognition();
                        }
                        if editor_ui::command_button(ui, icons::FILM, text.capture_menu).clicked() {
                            self.open_capture();
                        }
                    });
                    egui::menu::MenuButton::new(text.menu_view)
                        .config(view_menu)
                        .ui(ui, |ui| {
                            if editor_ui::command_button(ui, icons::FIT, text.view_fit).clicked() {
                                self.pending_view = PendingView::FitHeight;
                                ui.close();
                            }
                            let mut show_reference = self.show_reference_edge;
                            if ui
                                .checkbox(&mut show_reference, text.view_reference_edge)
                                .on_hover_text(text.view_reference_edge_hover)
                                .changed()
                            {
                                self.show_reference_edge = show_reference;
                                crate::preferences::update(|edit| {
                                    edit.set_reference_edge(show_reference);
                                });
                            }
                            ui.checkbox(&mut self.color_by_stop, text.view_color_stop);
                            ui.checkbox(&mut self.color_by_pitch, text.view_color_pitch);
                            let mut show_score = self.show_score;
                            if ui
                                .checkbox(&mut show_score, text.view_score)
                                .on_hover_text(text.view_score_hover)
                                .changed()
                            {
                                self.show_score = show_score;
                                crate::preferences::update(|edit| {
                                    edit.set_score_shown(show_score);
                                });
                            }
                        });
                },
                |ui| {
                    ui.menu_button(text.menu_about, |ui| {
                        if editor_ui::command_button(ui, icons::HELP, text.about_help)
                            .on_hover_text(HELP_URL)
                            .clicked()
                        {
                            open_help.set(true);
                        }
                        ui.separator();
                        crate::i18n::language_menu(ui);
                    });
                },
            );
        });
        if open_help.get() {
            let ctx = ui.ctx().clone();
            self.open_help(&ctx);
        }
    }

    /// Browser menu bar: the online studio is limited, and the desktop archives are one click away.
    #[cfg(target_arch = "wasm32")]
    fn web_limited_notice(ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        ui.horizontal(|ui| {
            ui.label(text.web_online_limited);
            if ui
                .link(text.web_download_full)
                .on_hover_text(RELEASES_URL)
                .clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(RELEASES_URL));
            }
        });
    }

    fn open_help(&mut self, ctx: &egui::Context) {
        match open_help_page(ctx) {
            Ok(()) => self.status = crate::i18n::t().help_opened.into(),
            Err(err) => {
                self.status =
                    crate::i18n::fill(crate::i18n::t().help_open_failed, &[("err", &err)]);
            }
        }
    }

    fn transport(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        let labels = crate::preferences::current();
        let can_play = self.host.active_book().is_some();
        let title = self
            .host
            .active_book()
            .map(|book| book.title().to_string())
            .filter(|title| !title.is_empty());
        let shown = format_minutes_seconds(self.shown_us());
        editor_ui::toolbar(ui, "transport", |bar| {
            let preparing = self.preparing_fraction();
            bar.group(|ui| {
                let play = finish_command(
                    editor_ui::primary_command(
                        ui,
                        can_play && preparing.is_none(),
                        icons::PLAY,
                        command_text(labels, text.play),
                    ),
                    labels,
                    text.play,
                );
                let play = if preparing.is_some() {
                    play.on_disabled_hover_text(text.preparing_audio_status)
                } else {
                    play
                };
                if play.clicked() {
                    self.play();
                }
                if finish_command(
                    editor_ui::command_button(ui, icons::STOP, command_text(labels, text.stop)),
                    labels,
                    text.stop,
                )
                .clicked()
                {
                    self.halt_audio();
                    self.status = text.stopped.into();
                }
                let viewing_playback = self.viewing_playback() || preparing.is_some();
                let can_rewind = can_play && !viewing_playback;
                let rewind = finish_command(
                    editor_ui::enabled_command(
                        ui,
                        can_rewind,
                        icons::REWIND,
                        command_text(labels, text.rewind),
                    ),
                    labels,
                    text.rewind,
                );
                let rewind = if preparing.is_some() {
                    rewind.on_disabled_hover_text(text.rewind_while_playing)
                } else if viewing_playback {
                    rewind.on_hover_text(text.rewind_while_playing)
                } else if !can_play {
                    rewind.on_hover_text(text.open_book_first)
                } else {
                    rewind
                };
                if rewind.clicked() {
                    self.rewind();
                }
                if finish_tool(
                    editor_ui::tool_button(
                        ui,
                        self.tool == Tool::PlayAtTime,
                        icons::AUDITION,
                        tool_text(labels, text.play_at_time),
                    ),
                    labels,
                    text.play_at_time,
                    tool_hint(Tool::PlayAtTime),
                )
                .clicked()
                {
                    self.choose_builtin_tool(Tool::PlayAtTime);
                }
            });
            bar.group(|ui| {
                ui.monospace(&shown);
                if self.viewing_playback() {
                    ui.label(text.playing);
                } else if let Some(fraction) = self.preparing_fraction() {
                    ui.spinner();
                    ui.label(text.preparing_audio)
                        .on_hover_text(text.preparing_audio_status);
                    let percent = (fraction * 100.0).round().clamp(0.0, 100.0) as u32;
                    let label =
                        crate::i18n::fill(text.export_percent, &[("n", &percent.to_string())]);
                    editor_ui::progress_bar(ui, fraction, &label);
                    ui.label(label);
                }
                if let Some(title) = &title {
                    ui.label(title);
                }
            });
        });
    }

    fn run_pending(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        if self.file_dialog {
            self.status = crate::i18n::t().file_window_open.into();
            return;
        }
        match pending {
            Pending::OpenBook => self.open_book_dialog(ctx, frame),
            Pending::Save => self.save(ctx, frame, crate::files::BookSaveKind::Current),
            Pending::SaveAs => self.save(ctx, frame, crate::files::BookSaveKind::As),
            Pending::Save2010 => self.save(ctx, frame, crate::files::BookSaveKind::As2010),
            #[cfg(not(target_arch = "wasm32"))]
            Pending::OpenFolder => self.open_folder_dialog(ctx, frame),
            Pending::ImportMidi => self.import_midi_dialog(ctx, frame),
            #[cfg(not(target_arch = "wasm32"))]
            Pending::ExportWav => self.start_export(ctx, frame, crate::files::ExportKind::Wav),
            #[cfg(not(target_arch = "wasm32"))]
            Pending::ExportOgg => self.start_export(ctx, frame, crate::files::ExportKind::Ogg),
            #[cfg(not(target_arch = "wasm32"))]
            Pending::ExportMovie => {
                let options = aprint_video::MovieOptions {
                    width: self.movie_width,
                    height: self.movie_height,
                    layers: self.movie_layers,
                };
                self.start_export(ctx, frame, crate::files::ExportKind::Movie(options));
            }
            #[cfg(not(target_arch = "wasm32"))]
            Pending::ExportPdf => {
                let text = crate::i18n::t();
                let options = aprint_print::PrintOptions {
                    paper: self.pdf_paper,
                    orientation: self.pdf_orientation,
                    copy: aprint_print::PrintCopy {
                        page: text.pdf_page_label.into(),
                        next_page: text.pdf_next_page.into(),
                        file: text.pdf_file.into(),
                        reference: text.reference_mark.into(),
                    },
                };
                self.start_export(ctx, frame, crate::files::ExportKind::Pdf(options));
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn start_export(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        kind: crate::files::ExportKind,
    ) {
        let Some(book) = self.host.active_book().cloned() else {
            self.status = crate::i18n::t().open_book_first.into();
            return;
        };
        self.file_dialog = true;
        crate::files::begin_export(
            ctx,
            frame,
            self.files.sender(),
            book,
            self.soundfont.clone(),
            self.suggested_export_stem(),
            kind,
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn suggested_export_stem(&self) -> String {
        let raw = self
            .host
            .active_path()
            .and_then(Path::file_stem)
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty())
            .unwrap_or("untitled");
        raw.to_string()
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        let labels = crate::preferences::current();
        editor_ui::toolbar(ui, "book-tools", |bar| {
            bar.group(|ui| {
                for (tool, icon, label) in [
                    (Tool::Pan, icons::PAN, text.pan),
                    (Tool::Select, icons::SELECT, text.select),
                    (Tool::SelectTime, icons::SELECT_TIME, text.select_time),
                    (Tool::SelectTracks, icons::SELECT_TRACKS, text.select_tracks),
                ] {
                    if finish_tool(
                        editor_ui::tool_button(
                            ui,
                            self.tool == tool,
                            icon,
                            tool_text(labels, label),
                        ),
                        labels,
                        label,
                        tool_hint(tool),
                    )
                    .clicked()
                    {
                        self.choose_builtin_tool(tool);
                    }
                }
                if finish_tool(
                    editor_ui::tool_button(
                        ui,
                        self.tool == Tool::ZoomBox,
                        icons::ZOOM_BOX,
                        tool_text(labels, text.zoom),
                    ),
                    labels,
                    text.zoom,
                    tool_hint(Tool::ZoomBox),
                )
                .clicked()
                {
                    self.choose_builtin_tool(Tool::ZoomBox);
                }
                if finish_command(
                    editor_ui::command_button(
                        ui,
                        icons::ZOOM_IN,
                        command_text(labels, text.zoom_in),
                    ),
                    labels,
                    text.zoom_in,
                )
                .clicked()
                {
                    self.view.px_per_mm = (self.view.px_per_mm * 1.25).min(80.0);
                }
                if finish_command(
                    editor_ui::command_button(
                        ui,
                        icons::ZOOM_OUT,
                        command_text(labels, text.zoom_out),
                    ),
                    labels,
                    text.zoom_out,
                )
                .clicked()
                {
                    self.view.px_per_mm = (self.view.px_per_mm / 1.25).max(0.05);
                }
                if finish_command(
                    editor_ui::command_button(ui, icons::FIT, command_text(labels, text.view_fit)),
                    labels,
                    text.view_fit,
                )
                .clicked()
                {
                    self.pending_view = PendingView::FitHeight;
                }
            });
            bar.group(|ui| {
                for (tool, icon, label) in [
                    (Tool::Create, icons::CREATE, text.create),
                    (Tool::Punch, icons::PUNCH, text.punch),
                    (Tool::Space, icons::SPACE, text.space),
                    (Tool::ScaleTimes, icons::STRETCH, text.scale_tool),
                ] {
                    if finish_tool(
                        editor_ui::tool_button(
                            ui,
                            self.tool == tool,
                            icon,
                            tool_text(labels, label),
                        ),
                        labels,
                        label,
                        tool_hint(tool),
                    )
                    .clicked()
                    {
                        self.choose_builtin_tool(tool);
                    }
                }
            });
            #[cfg(not(target_arch = "wasm32"))]
            self.lua_tool_group(bar);
            bar.group(|ui| {
                if show_accelerator(
                    finish_command(
                        editor_ui::command_button(
                            ui,
                            icons::UNDO,
                            command_text(labels, text.edit_undo),
                        ),
                        labels,
                        text.edit_undo,
                    ),
                    text.edit_undo,
                    &crate::accelerators::UNDO,
                )
                .clicked()
                {
                    self.undo();
                }
                if show_accelerator(
                    finish_command(
                        editor_ui::command_button(
                            ui,
                            icons::REDO,
                            command_text(labels, text.edit_redo),
                        ),
                        labels,
                        text.edit_redo,
                    ),
                    text.edit_redo,
                    &crate::accelerators::REDO,
                )
                .clicked()
                {
                    self.redo();
                }
                let can_delete = !self.selection.is_empty();
                let delete = show_accelerator(
                    finish_command(
                        editor_ui::enabled_command(
                            ui,
                            can_delete,
                            icons::DELETE,
                            command_text(labels, text.edit_delete),
                        ),
                        labels,
                        text.edit_delete,
                    ),
                    text.edit_delete,
                    &crate::accelerators::DELETE,
                );
                let delete = if can_delete {
                    delete
                } else {
                    delete.on_disabled_hover_text(text.nothing_selected)
                };
                if delete.clicked() {
                    self.delete_selection();
                }
                if show_accelerator(
                    finish_command(
                        editor_ui::command_button(
                            ui,
                            icons::CLEAR_SELECTION,
                            command_text(labels, text.clear_selection),
                        ),
                        labels,
                        text.clear_selection,
                    ),
                    text.clear_selection,
                    &crate::accelerators::CLEAR_SELECTION,
                )
                .clicked()
                {
                    self.clear_selection();
                }
            });
            #[cfg(not(target_arch = "wasm32"))]
            bar.group(|ui| {
                if finish_command(
                    editor_ui::command_button(
                        ui,
                        icons::SCRIPTS,
                        command_text(labels, text.tools_scripts),
                    ),
                    labels,
                    text.tools_scripts,
                )
                .clicked()
                {
                    self.script_desk.toggle();
                }
                if finish_command(
                    editor_ui::tool_button(
                        ui,
                        self.assistant_desk.is_open(),
                        icons::ASSISTANT,
                        command_text(labels, text.tools_assistant),
                    ),
                    labels,
                    text.tools_assistant,
                )
                .on_hover_text(text.tools_assistant_hover)
                .clicked()
                {
                    self.assistant_desk.toggle();
                }
                if labels.toolbar_exports {
                    let can_export = self.host.active_book().is_some() && !self.file_dialog;
                    let blocked = |response: egui::Response| {
                        if self.file_dialog {
                            response.on_disabled_hover_text(text.file_window_open)
                        } else {
                            response.on_disabled_hover_text(text.open_book_first)
                        }
                    };
                    let ogg = finish_command(
                        editor_ui::enabled_command(
                            ui,
                            can_export,
                            icons::SAVE_AS,
                            command_text(labels, text.file_export_ogg),
                        ),
                        labels,
                        text.file_export_ogg,
                    );
                    let ogg = if can_export { ogg } else { blocked(ogg) };
                    if ogg.clicked() {
                        self.pending = Some(Pending::ExportOgg);
                    }
                    let movie = finish_command(
                        editor_ui::enabled_command(
                            ui,
                            can_export,
                            icons::FILM,
                            command_text(labels, text.file_export_movie),
                        ),
                        labels,
                        text.file_export_movie,
                    );
                    let movie = if can_export && labels.command_labels {
                        movie.on_hover_text(text.file_export_movie_hover)
                    } else if can_export {
                        movie
                    } else {
                        blocked(movie)
                    };
                    if movie.clicked() {
                        self.movie_open = true;
                    }
                    let pdf = finish_command(
                        editor_ui::enabled_command(
                            ui,
                            can_export,
                            icons::BOOK,
                            command_text(labels, text.file_export_pdf),
                        ),
                        labels,
                        text.file_export_pdf,
                    );
                    let pdf = if can_export && labels.command_labels {
                        pdf.on_hover_text(text.file_export_pdf_hover)
                    } else if can_export {
                        pdf
                    } else {
                        blocked(pdf)
                    };
                    if pdf.clicked() {
                        self.pdf_open = true;
                    }
                }
            });
        });
    }

    fn open_preferences(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.open_preferences_page(PreferencesPage::Labels);
        #[cfg(target_arch = "wasm32")]
        self.open_preferences_drafts();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_preferences_page(&mut self, page: PreferencesPage) {
        self.preferences_page = page;
        self.open_preferences_drafts();
    }

    fn open_preferences_drafts(&mut self) {
        let labels = crate::preferences::current();
        self.draft_command_labels = labels.command_labels;
        self.draft_tool_labels = labels.tool_labels;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.draft_toolbar_exports = labels.toolbar_exports;
            self.draft_reload_last_instrument_folder =
                crate::preferences::reload_last_instrument_folder();
            self.draft_mcp_enabled = crate::preferences::mcp_enabled();
            self.draft_ai_enabled = crate::preferences::ai_enabled();
            self.draft_ai_provider = crate::preferences::ai_provider();
            self.draft_ai_model = crate::preferences::ai_model();
            self.draft_ai_base_url = crate::preferences::ai_base_url();
            if let Some(provider) = aprint_assistant::Provider::from_code(&self.draft_ai_provider) {
                self.draft_ai_base_url = provider.resolved_base_url(&self.draft_ai_base_url);
            }
            if self.draft_ai_model.is_empty() {
                if let Some(provider) =
                    aprint_assistant::Provider::from_code(&self.draft_ai_provider)
                {
                    self.draft_ai_model = provider.default_model().to_string();
                }
            }
            self.draft_ai_key = crate::ai_secrets::api_key(&self.draft_ai_provider);
            self.draft_ai_send_book = crate::preferences::ai_send_book_summary();
            self.draft_ai_send_holes = crate::preferences::ai_send_hole_list();
            self.draft_ai_max_steps = crate::preferences::ai_max_steps() as u64;
            self.ai_test_status = None;
        }
        self.preferences_open = true;
    }

    fn preferences_window(&mut self, ctx: &egui::Context) {
        if !self.preferences_open {
            return;
        }
        let mut open = true;
        let text = crate::i18n::t();
        crate::theme::floating(text.preferences_title, ctx)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(480.0)
            .show(ctx, |ui| {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    editor_ui::tab_bar(ui, |tabs| {
                        if tabs
                            .tab(
                                self.preferences_page == PreferencesPage::Labels,
                                icons::LABELS,
                                text.preferences_labels,
                            )
                            .clicked()
                        {
                            self.preferences_page = PreferencesPage::Labels;
                        }
                        if tabs
                            .tab(
                                self.preferences_page == PreferencesPage::Toolbar,
                                icons::TOOLBAR,
                                text.preferences_toolbar,
                            )
                            .clicked()
                        {
                            self.preferences_page = PreferencesPage::Toolbar;
                        }
                        if tabs
                            .tab(
                                self.preferences_page == PreferencesPage::Startup,
                                icons::FOLDER,
                                text.preferences_startup,
                            )
                            .clicked()
                        {
                            self.preferences_page = PreferencesPage::Startup;
                        }
                        if tabs
                            .tab(
                                self.preferences_page == PreferencesPage::Assistant,
                                icons::ASSISTANT,
                                text.preferences_assistant,
                            )
                            .clicked()
                        {
                            self.preferences_page = PreferencesPage::Assistant;
                        }
                    });
                    ui.add_space(f32::from(crate::theme::SPACE_SM));
                    egui::ScrollArea::vertical()
                        .id_salt("preferences-page")
                        .auto_shrink([false, true])
                        .show(ui, |ui| match self.preferences_page {
                            PreferencesPage::Labels => self.preferences_labels(ui),
                            PreferencesPage::Toolbar => self.preferences_toolbar(ui),
                            PreferencesPage::Startup => self.preferences_startup(ui),
                            PreferencesPage::Assistant => {
                                self.preferences_assistant(ui);
                                ui.add_space(f32::from(crate::theme::SPACE_MD));
                                self.preferences_mcp(ui);
                            }
                        });
                }
                #[cfg(target_arch = "wasm32")]
                self.preferences_labels(ui);
                ui.add_space(f32::from(crate::theme::SPACE_MD));
                ui.horizontal(|ui| {
                    if editor_ui::primary_button(ui, true, text.apply).clicked() {
                        let commands = self.draft_command_labels;
                        let tools = self.draft_tool_labels;
                        #[cfg(not(target_arch = "wasm32"))]
                        let exports = self.draft_toolbar_exports;
                        let current = crate::preferences::current();
                        #[cfg(not(target_arch = "wasm32"))]
                        let mcp_was_on = crate::preferences::mcp_enabled();
                        #[cfg(not(target_arch = "wasm32"))]
                        let was_on = crate::preferences::ai_enabled()
                            && crate::preferences::ai_provider() != "off";
                        crate::preferences::update(|edit| {
                            if commands != current.command_labels {
                                edit.set_command_labels(commands);
                            }
                            if tools != current.tool_labels {
                                edit.set_tool_labels(tools);
                            }
                            #[cfg(not(target_arch = "wasm32"))]
                            if exports != current.toolbar_exports {
                                edit.set_toolbar_exports(exports);
                            }
                            #[cfg(not(target_arch = "wasm32"))]
                            edit.set_reload_last_instrument_folder(
                                self.draft_reload_last_instrument_folder,
                            );
                            #[cfg(not(target_arch = "wasm32"))]
                            {
                                edit.set_mcp_enabled(self.draft_mcp_enabled);
                                edit.set_ai_enabled(self.draft_ai_enabled);
                                edit.set_ai_provider(&self.draft_ai_provider);
                                edit.set_ai_model(&self.draft_ai_model);
                                edit.set_ai_base_url(&self.draft_ai_base_url);
                                edit.set_ai_send_book_summary(self.draft_ai_send_book);
                                edit.set_ai_send_hole_list(self.draft_ai_send_holes);
                                edit.set_ai_max_steps(self.draft_ai_max_steps);
                            }
                        });
                        #[cfg(not(target_arch = "wasm32"))]
                        {
                            crate::ai_secrets::set_api_key(
                                &self.draft_ai_provider,
                                &self.draft_ai_key,
                            );
                            self.apply_mcp(mcp_was_on, self.draft_mcp_enabled);
                            let now_on = self.draft_ai_enabled && self.draft_ai_provider != "off";
                            if now_on && !was_on {
                                self.assistant_desk.open();
                            } else if !now_on && was_on {
                                self.assistant_desk.close();
                            }
                        }
                        self.preferences_open = false;
                    }
                    if ui.button(text.cancel).clicked() {
                        self.preferences_open = false;
                    }
                });
            });
        if !open {
            self.preferences_open = false;
        }
    }

    fn preferences_labels(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        editor_ui::section(
            ui,
            text.preferences_labels,
            text.preferences_labels_hint,
            |ui| {
                ui.checkbox(
                    &mut self.draft_command_labels,
                    text.preferences_command_labels,
                );
                ui.checkbox(&mut self.draft_tool_labels, text.preferences_tool_labels);
            },
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn preferences_toolbar(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        editor_ui::section(
            ui,
            text.preferences_toolbar,
            text.preferences_toolbar_hint,
            |ui| {
                ui.checkbox(
                    &mut self.draft_toolbar_exports,
                    text.preferences_toolbar_exports,
                );
            },
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn preferences_startup(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        editor_ui::section(
            ui,
            text.preferences_startup,
            text.preferences_startup_hint,
            |ui| {
                ui.checkbox(
                    &mut self.draft_reload_last_instrument_folder,
                    text.preferences_reload_last_instrument_folder,
                );
                if let Some(path) = crate::preferences::recent_instrument_folders().first() {
                    editor_ui::hint_line(
                        ui,
                        &crate::i18n::fill(
                            text.preferences_last_instrument_folder,
                            &[("path", path)],
                        ),
                    );
                }
            },
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn preferences_assistant(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        editor_ui::section(
            ui,
            text.preferences_assistant,
            text.preferences_assistant_hint,
            |ui| {
                ui.checkbox(
                    &mut self.draft_ai_enabled,
                    text.preferences_assistant_enable,
                );
                ui.add_space(f32::from(crate::theme::SPACE_SM));
                ui.label(text.preferences_assistant_provider);
                let previous_provider = self.draft_ai_provider.clone();
                egui::ComboBox::from_id_salt("ai-provider")
                    .selected_text(provider_label(&self.draft_ai_provider))
                    .show_ui(ui, |ui| {
                        for provider in aprint_assistant::Provider::ALL {
                            ui.selectable_value(
                                &mut self.draft_ai_provider,
                                provider.code().to_string(),
                                provider_label(provider.code()),
                            );
                        }
                    });
                if self.draft_ai_provider != previous_provider {
                    let chosen = aprint_assistant::Provider::from_code(&self.draft_ai_provider)
                        .unwrap_or(aprint_assistant::Provider::Off);
                    if self.draft_ai_model.is_empty()
                        || self.draft_ai_model
                            == aprint_assistant::Provider::from_code(&previous_provider)
                                .unwrap_or(aprint_assistant::Provider::Off)
                                .default_model()
                    {
                        self.draft_ai_model = chosen.default_model().to_string();
                    }
                    if self.draft_ai_base_url.is_empty()
                        || self.draft_ai_base_url
                            == aprint_assistant::Provider::from_code(&previous_provider)
                                .unwrap_or(aprint_assistant::Provider::Off)
                                .default_base_url()
                    {
                        self.draft_ai_base_url = chosen.default_base_url().to_string();
                    }
                    self.draft_ai_key = crate::ai_secrets::api_key(chosen.code());
                    self.ai_test_status = None;
                }
                ui.label(text.preferences_assistant_model);
                ui.text_edit_singleline(&mut self.draft_ai_model);
                let provider = aprint_assistant::Provider::from_code(&self.draft_ai_provider)
                    .unwrap_or(aprint_assistant::Provider::Off);
                if provider.needs_base_url() {
                    ui.label(text.preferences_assistant_base_url);
                    ui.text_edit_singleline(&mut self.draft_ai_base_url);
                }
                if provider == aprint_assistant::Provider::Cursor {
                    editor_ui::hint_line(ui, text.preferences_assistant_cursor_hint);
                }
                if provider.needs_key() {
                    ui.label(text.preferences_assistant_key);
                    ui.add(egui::TextEdit::singleline(&mut self.draft_ai_key).password(true));
                    editor_ui::hint_line(ui, text.preferences_assistant_key_hint);
                }
                ui.checkbox(
                    &mut self.draft_ai_send_book,
                    text.preferences_assistant_book,
                );
                ui.checkbox(
                    &mut self.draft_ai_send_holes,
                    text.preferences_assistant_holes,
                );
                ui.add_space(f32::from(crate::theme::SPACE_SM));
                ui.label(text.preferences_assistant_max_steps);
                ui.add(egui::DragValue::new(&mut self.draft_ai_max_steps).range(4..=64));
                editor_ui::hint_line(ui, text.preferences_assistant_max_steps_hint);
                ui.add_space(f32::from(crate::theme::SPACE_SM));
                if ui.button(text.preferences_assistant_test).clicked() {
                    self.ai_test_status = Some(test_assistant_connection(
                        provider,
                        &self.draft_ai_model,
                        &self.draft_ai_base_url,
                        &self.draft_ai_key,
                    ));
                }
                if let Some(status) = &self.ai_test_status {
                    editor_ui::hint_line(ui, status);
                }
            },
        );
    }

    /// The MCP switch. It says the address, and the reason when it failed.
    #[cfg(not(target_arch = "wasm32"))]
    fn preferences_mcp(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        editor_ui::section(ui, text.preferences_mcp, text.preferences_mcp_hint, |ui| {
            ui.checkbox(&mut self.draft_mcp_enabled, text.preferences_mcp_enable);
            let url = format!("http://127.0.0.1:{}/mcp", self.mcp_port);
            editor_ui::hint_line(
                ui,
                &crate::i18n::fill(text.preferences_mcp_address, &[("url", &url)]),
            );
            if self.mcp_server.is_some() {
                editor_ui::hint_line(ui, text.preferences_mcp_running);
            }
            editor_ui::error_banner(ui, &self.mcp_error);
        });
    }

    /// Takes the listener `--mcp` started, or starts the one the settings ask for.
    #[cfg(not(target_arch = "wasm32"))]
    fn begin_mcp(&mut self, server: Option<aprint_app::McpServer>, port: u16) {
        self.mcp_port = port;
        self.mcp_server = server;
        self.apply_mcp(false, crate::preferences::mcp_enabled());
    }

    /// Follows the MCP switch. A listener started by `--mcp` stays while the
    /// switch does not move.
    #[cfg(not(target_arch = "wasm32"))]
    fn apply_mcp(&mut self, was_on: bool, on: bool) {
        if !on {
            self.mcp_error.clear();
            if was_on {
                self.mcp_server = None;
            }
            return;
        }
        if self.mcp_server.is_some() {
            return;
        }
        let Some(client) = self.agent_client.clone() else {
            return;
        };
        match aprint_app::start_mcp(client, self.mcp_port) {
            Ok(server) => {
                self.mcp_error.clear();
                self.mcp_server = Some(server);
            }
            Err(err) => {
                self.mcp_error =
                    crate::i18n::fill(crate::i18n::t().mcp_not_started, &[("err", &err)]);
                self.status = self.mcp_error.clone();
            }
        }
    }

    fn book_tabs(&mut self, ui: &mut egui::Ui) {
        let books = self.host.open_books();
        let several = books.len() > 1;
        let mut activate = None;
        let mut close = None;
        let close_label = crate::i18n::t().close_book;
        editor_ui::tab_bar(ui, |tabs| {
            for (index, title, active) in &books {
                let missing = self
                    .document_views
                    .get(*index)
                    .map(|view| view.unmatched.len())
                    .unwrap_or(0);
                let label = if missing > 0 {
                    crate::i18n::fill(
                        crate::i18n::t().tab_unmatched,
                        &[("name", title), ("n", &missing.to_string())],
                    )
                } else {
                    title.clone()
                };
                if tabs.tab(*active, icons::BOOK, &label).clicked() {
                    activate = Some(*index);
                }
                if several && tabs.close(close_label).clicked() {
                    close = Some(*index);
                }
            }
        });
        if let Some(index) = close {
            self.request_close_book(index);
            return;
        }
        if let Some(index) = activate {
            self.activate_document(index);
        }
    }

    /// Shows `index`. Playback stops when the book on screen changes.
    ///
    /// The rendered buffer belongs to the book that started Play. Leaving that
    /// book stops the sound, so the playhead on screen stays with what is heard.
    fn activate_document(&mut self, index: usize) {
        if self.host.active_index() == Some(index) {
            return;
        }
        if index >= self.host.document_count() {
            return;
        }
        if (self.playing && self.playing_index != Some(index))
            || self.preparing_fraction().is_some()
        {
            self.halt_audio();
        } else {
            self.capture_playhead();
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.pending_play = false;
        }
        self.remember_active_view();
        self.host.set_active(index);
        self.clear_selection();
        self.gesture = Gesture::None;
        self.restore_active_view();
        self.announce_book_instrument(String::new());
    }

    fn request_close_book(&mut self, index: usize) {
        if index >= self.host.document_count() {
            return;
        }
        if self.host.document_dirty(index) {
            self.close_confirm = Some(index);
            return;
        }
        self.close_book(index);
    }

    fn close_book(&mut self, index: usize) {
        if index >= self.host.document_count() {
            return;
        }
        let closing_active = self.host.active_index() == Some(index);
        let closing_playing = self.playing_index == Some(index)
            || (closing_active && self.preparing_fraction().is_some());
        if closing_playing {
            self.halt_audio();
        } else if closing_active {
            self.capture_playhead();
        }
        #[cfg(target_arch = "wasm32")]
        if closing_active {
            self.pending_play = false;
        }
        if closing_active {
            self.remember_active_view();
        }
        if !self.host.close_book(index) {
            return;
        }
        // The next book can take this index before the panel is drawn again.
        self.brief_index = None;
        if index < self.document_views.len() {
            self.document_views.remove(index);
        }
        if let Some(playing) = self.playing_index {
            if playing > index {
                self.playing_index = Some(playing - 1);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(preparing) = self.preparing.as_mut() {
            if preparing.index > index {
                preparing.index -= 1;
            }
        }
        self.clear_selection();
        self.gesture = Gesture::None;
        self.close_confirm = None;
        self.close_after_save = None;
        if self.host.active_index().is_some() {
            self.restore_active_view();
            self.announce_book_instrument(String::new());
        } else {
            self.status = crate::i18n::t().open_book_hint.into();
        }
    }

    fn close_book_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.close_confirm else {
            return;
        };
        let books = self.host.open_books();
        let Some((_, title, _)) = books.iter().find(|(book, _, _)| *book == index) else {
            self.close_confirm = None;
            return;
        };
        let text = crate::i18n::t();
        let mut discard = false;
        let mut save = false;
        let mut cancel = false;
        let mut open = true;
        egui::Window::new(text.file_close)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(crate::i18n::fill(
                    text.close_book_unsaved,
                    &[("name", title)],
                ));
                ui.add_space(f32::from(crate::theme::SPACE_MD));
                ui.horizontal(|ui| {
                    if ui.button(text.file_save).clicked() {
                        save = true;
                    }
                    if ui.button(text.close_discard).clicked() {
                        discard = true;
                    }
                    if ui.button(text.capture_cancel).clicked() {
                        cancel = true;
                    }
                });
            });
        if save {
            if self.host.active_index() != Some(index) {
                self.activate_document(index);
            }
            self.close_after_save = Some(index);
            self.close_confirm = None;
            self.pending = Some(Pending::Save);
        } else if discard {
            self.close_book(index);
        } else if cancel || !open {
            self.close_confirm = None;
            self.close_after_save = None;
        }
    }

    fn finish_close_after_save(&mut self) {
        let Some(index) = self.close_after_save else {
            return;
        };
        if self.host.active_index() == Some(index) && !self.host.is_dirty() {
            self.close_book(index);
        }
    }

    /// Writes the canvas offset, zoom, and position onto the active document.
    fn remember_active_view(&mut self) {
        let Some(index) = self.host.active_index() else {
            return;
        };
        if let Some(slot) = self.document_views.get_mut(index) {
            slot.transform = self.view;
            slot.score_px_per_mm = self.score_px_per_mm;
            slot.pending = self.pending_view;
            slot.instrument = self.instrument_for.clone();
            slot.selected_instrument = self.selected_instrument.clone();
            slot.soundfont = self.soundfont.clone();
            slot.playhead_us = self.playhead_us;
        }
    }

    /// Loads the active document's canvas, instrument, and rendered sound.
    /// A book that has not been shown yet still fits to its start.
    fn restore_active_view(&mut self) {
        let Some(index) = self.host.active_index() else {
            return;
        };
        let Some(slot) = self.document_views.get(index) else {
            return;
        };
        self.view = slot.transform;
        self.score_px_per_mm = slot.score_px_per_mm;
        self.pending_view = slot.pending;
        self.instrument_for = slot.instrument.clone();
        self.selected_instrument = slot.selected_instrument.clone();
        self.soundfont = slot.soundfont.clone();
        self.playhead_us = slot.playhead_us;
        self.bind_host_instrument();
    }

    /// Points the session instrument at the bank this document is playing.
    fn bind_host_instrument(&mut self) {
        let instrument = self.instrument_for.as_ref().and_then(|name| {
            self.instruments
                .iter()
                .find(|item| item.instrument.name == *name)
                .map(|item| item.instrument.clone())
        });
        self.host.set_instrument(instrument);
    }

    /// Opens `book` as its own document view, keeping the view of the book that was showing.
    fn open_document(&mut self, book: aprint_kernel::Book, path: Option<PathBuf>) {
        if self.preparing_fraction().is_some() {
            self.halt_audio();
        }
        self.brief_index = None;
        self.remember_active_view();
        self.staff_cache = None;
        self.host.open_book(book, path);
        self.document_views.push(DocumentView::at_start());
        self.restore_active_view();
    }

    fn open_book_dialog(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        self.file_dialog = true;
        #[cfg(target_arch = "wasm32")]
        {
            let _ = frame;
            crate::files::begin_open_book(ctx, self.files.sender());
        }
        #[cfg(not(target_arch = "wasm32"))]
        crate::files::begin_open_book(ctx, frame, self.files.sender());
    }

    /// Reads a book on this thread. Used while the window is being created,
    /// before its event loop can paint. A book chosen later is read on a worker.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_book_path(&mut self, path: PathBuf) {
        match std::fs::read(&path) {
            Ok(bytes) => {
                let name = path.display().to_string();
                self.open_book_bytes(&name, &bytes, Some(path));
            }
            Err(err) => {
                self.status = crate::i18n::fill(
                    crate::i18n::t().could_not_open,
                    &[
                        ("name", &path.display().to_string()),
                        ("err", &err.to_string()),
                    ],
                );
            }
        }
    }

    /// Reads a book the user already named, without blocking the event loop.
    #[cfg(not(target_arch = "wasm32"))]
    fn queue_book(&self, ctx: &egui::Context, path: PathBuf) {
        crate::files::begin_read_book(ctx, self.files.sender(), path);
    }

    /// Opens a book from the recent list. A path that is gone leaves the list.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_recent_book(&mut self, ctx: &egui::Context, path: String) {
        let file = PathBuf::from(&path);
        if !file.is_file() {
            crate::preferences::forget_book(&path);
            self.status = crate::i18n::fill(
                crate::i18n::t().could_not_open,
                &[("name", &path), ("err", crate::i18n::t().recent_missing)],
            );
            return;
        }
        self.queue_book(ctx, file);
    }

    /// Opens an instrument folder from the recent list. A path that is gone leaves the list.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_recent_folder(&mut self, path: String) {
        let folder = PathBuf::from(&path);
        if !folder.is_dir() {
            crate::preferences::forget_instrument_folder(&path);
            self.status = crate::i18n::fill(
                crate::i18n::t().could_not_open_folder,
                &[("err", crate::i18n::t().recent_missing)],
            );
            return;
        }
        self.open_library(&folder);
    }

    fn open_book_bytes(&mut self, name: &str, bytes: &[u8], path: Option<PathBuf>) {
        let text = match std::str::from_utf8(bytes) {
            Ok(text) => text,
            Err(_) => {
                self.status =
                    crate::i18n::fill(crate::i18n::t().could_not_open_utf8, &[("name", name)]);
                return;
            }
        };
        match aprint_formats::read_book(text) {
            Ok(book) => self.adopt_opened_book(name, book, path),
            Err(err) => {
                self.status = crate::i18n::fill(
                    crate::i18n::t().could_not_open,
                    &[("name", name), ("err", &err.to_string())],
                );
            }
        }
    }

    fn adopt_opened_book(&mut self, name: &str, book: aprint_kernel::Book, path: Option<PathBuf>) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = path.as_ref() {
            crate::preferences::remember_book(path);
        }
        self.halt_audio();
        self.adopt_book_scale(&book);
        self.open_document(book, path);
        self.host.mark_saved();
        self.clear_selection();
        self.gesture = Gesture::None;
        self.playhead_us = 0;
        self.audition_holes.clear();
        self.announce_book_instrument(crate::i18n::fill(
            crate::i18n::t().opened_book,
            &[("name", name)],
        ));
    }

    fn save(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        kind: crate::files::BookSaveKind,
    ) {
        if self.host.active_book().is_none() {
            self.status = crate::i18n::t().open_book_first.into();
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = frame;
            let as_2010 = kind.as_2010();
            let xml = {
                let Some(book) = self.host.active_book() else {
                    self.status = crate::i18n::t().open_book_first.into();
                    return;
                };
                let encoded = if as_2010 {
                    aprint_formats::write_book_2010(book)
                } else {
                    aprint_formats::write_book(book)
                };
                match encoded {
                    Ok(xml) => xml,
                    Err(err) => {
                        self.status = crate::i18n::fill(
                            crate::i18n::t().could_not_encode,
                            &[("err", &err.to_string())],
                        );
                        return;
                    }
                }
            };
            self.file_dialog = true;
            crate::files::begin_save(
                ctx,
                self.files.sender(),
                xml,
                self.suggested_book_name(),
                kind,
            );
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if kind == crate::files::BookSaveKind::Current {
                if let Some(path) = self.host.active_path() {
                    let _ = self.write_book_file(path.to_path_buf(), false);
                    return;
                }
            }
            self.file_dialog = true;
            crate::files::begin_save_dialog(
                ctx,
                frame,
                self.files.sender(),
                self.suggested_book_name(),
                kind,
            );
        }
    }

    /// Encodes and writes the active book, then marks that book saved.
    /// The chooser that picked `path` has already returned.
    #[cfg(not(target_arch = "wasm32"))]
    fn write_book_file(&mut self, path: PathBuf, as_2010: bool) -> Result<PathBuf, String> {
        let path = crate::files::ensure_book_extension(path);
        let xml = {
            let Some(book) = self.host.active_book() else {
                self.status = crate::i18n::t().open_book_first.into();
                return Err(self.status.clone());
            };
            let encoded = if as_2010 {
                aprint_formats::write_book_2010(book)
            } else {
                aprint_formats::write_book(book)
            };
            match encoded {
                Ok(xml) => xml,
                Err(err) => {
                    self.status = crate::i18n::fill(
                        crate::i18n::t().could_not_encode,
                        &[("err", &err.to_string())],
                    );
                    return Err(self.status.clone());
                }
            }
        };
        match std::fs::write(&path, xml) {
            Ok(()) => {
                let shown = path.display().to_string();
                crate::preferences::remember_book(&path);
                self.host.set_active_path(Some(path.clone()));
                self.host.mark_saved();
                self.status = if as_2010 {
                    crate::i18n::fill(crate::i18n::t().saved_2010, &[("path", &shown)])
                } else {
                    crate::i18n::fill(crate::i18n::t().saved_path, &[("path", &shown)])
                };
                self.finish_close_after_save();
                Ok(path)
            }
            Err(err) => {
                self.status = crate::i18n::fill(
                    crate::i18n::t().could_not_save,
                    &[("err", &err.to_string())],
                );
                Err(self.status.clone())
            }
        }
    }

    fn suggested_book_name(&self) -> String {
        let raw = self
            .host
            .active_path()
            .and_then(Path::file_name)
            .and_then(|name| name.to_str())
            .unwrap_or("untitled.book");
        if raw.to_ascii_lowercase().ends_with(".book") {
            raw.to_string()
        } else {
            format!("{raw}.book")
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_folder_dialog(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        self.file_dialog = true;
        crate::files::begin_open_folder(ctx, frame, self.files.sender());
    }

    fn open_library(&mut self, path: &Path) {
        match Library::open(path) {
            Ok(library) => {
                #[cfg(not(target_arch = "wasm32"))]
                crate::preferences::remember_instrument_folder(path);
                self.library = Some(library);
                self.reload_library();
                self.announce_book_instrument(crate::i18n::fill(
                    crate::i18n::t().opened_folder,
                    &[
                        ("path", &path.display().to_string()),
                        ("instruments", &self.instruments.len().to_string()),
                        ("scales", &self.scales.len().to_string()),
                    ],
                ));
            }
            Err(err) => {
                self.status = crate::i18n::fill(
                    crate::i18n::t().could_not_open_folder,
                    &[("err", &err.to_string())],
                );
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn restore_shipped(&mut self) {
        let Some(library) = self.library.as_ref() else {
            self.status = crate::i18n::t().open_folder_first.into();
            return;
        };
        if let Err(err) = library.restore_shipped() {
            self.status = format!("Could not restore shipped scales: {err}");
            return;
        }
        self.reload_library();
        self.status = crate::i18n::t().restored_scales.into();
    }

    fn reload_library(&mut self) {
        let (scales, instruments) = {
            let Some(library) = self.library.as_ref() else {
                return;
            };
            (library.scales(), library.instruments())
        };
        match scales {
            Ok(scales) => self.scales = scales,
            Err(err) => {
                self.status = format!("Could not list scales: {err}");
                return;
            }
        }
        match instruments {
            Ok(instruments) => {
                self.instruments = instruments;
                if let Some(name) = self.instrument_for.clone() {
                    self.refresh_loaded_font(&name);
                }
            }
            Err(err) => self.status = format!("Could not list instruments: {err}"),
        }
    }

    fn adopt_book_scale(&mut self, book: &aprint_kernel::Book) {
        self.working_scale = Some(book.scale().clone());
    }

    fn play(&mut self) {
        // Asking again keeps the render that is already under way.
        if self.preparing_fraction().is_some() {
            return;
        }
        if matches!(self.gesture, Gesture::Audition) {
            self.gesture = Gesture::None;
            self.audition_holes.clear();
        }
        if self.playing {
            self.halt_audio();
        }
        self.preview_end_us = None;
        #[cfg(target_arch = "wasm32")]
        if self.waiting_for_book_instrument() {
            self.pending_play = true;
            if let Some(name) = self.preferred_instrument_name() {
                self.status =
                    crate::i18n::fill(crate::i18n::t().waiting_for_instrument, &[("name", &name)]);
            }
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.pending_play = false;
        }
        let note = self.ensure_book_instrument();
        let from = TimeUs(playback_start_us(
            self.shown_us(),
            self.host
                .active_book()
                .map(|book| book.length_us().0)
                .unwrap_or(0),
        ));
        let (Some(book), Some(index)) = (self.host.active_book(), self.host.active_index()) else {
            self.status = crate::i18n::t().open_book_first.into();
            return;
        };
        let status = match note {
            InstrumentNote::Problem(msg) => format!("Playing. {msg}"),
            InstrumentNote::Ready(name) => format!("Playing with {name}."),
            InstrumentNote::None => "Playing".into(),
        };
        #[cfg(target_arch = "wasm32")]
        {
            let result = self.player.play(book, self.soundfont.as_deref(), from);
            self.playback_started(result, index, status);
        }
        // A long book takes seconds to render. The window keeps answering meanwhile.
        #[cfg(not(target_arch = "wasm32"))]
        match aprint_playback::Preparation::start(book.clone(), self.soundfont.clone(), from) {
            Ok(job) => {
                self.player.stop();
                self.preparing = Some(PreparingPlay { job, index, status });
                self.status = crate::i18n::t().preparing_audio_status.into();
            }
            Err(err) => self.playback_started(Err(err), index, status),
        }
    }

    /// Share of the audio rendered so far, while Play waits for it.
    fn preparing_fraction(&self) -> Option<f32> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.preparing
                .as_ref()
                .map(|preparing| preparing.job.progress())
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    }

    /// Starts the sound once the background render has ended.
    #[cfg(not(target_arch = "wasm32"))]
    fn poll_preparation(&mut self, ctx: &egui::Context) {
        let Some(preparing) = self.preparing.as_ref() else {
            return;
        };
        if self.host.active_index() != Some(preparing.index) {
            self.halt_audio();
            return;
        }
        let Some(result) = preparing.job.poll() else {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
            return;
        };
        let Some(preparing) = self.preparing.take() else {
            return;
        };
        let result = result.and_then(|audio| self.player.play_prepared(audio));
        self.playback_started(result, preparing.index, preparing.status);
        ctx.request_repaint();
    }

    fn playback_started(
        &mut self,
        result: Result<(), aprint_playback::PlayError>,
        index: usize,
        status: String,
    ) {
        match result {
            Ok(()) => {
                self.playing = true;
                self.playing_index = Some(index);
                self.status = status;
            }
            Err(err) => {
                self.playing = false;
                self.playing_index = None;
                self.status = format!("Could not play: {err}");
            }
        }
    }

    fn rewind(&mut self) {
        if self.viewing_playback()
            || self.preparing_fraction().is_some()
            || self.host.active_book().is_none()
        {
            return;
        }
        self.cancel_audition();
        self.playhead_us = 0;
        self.pending_view = PendingView::ShowStart;
        self.status = crate::i18n::t().rewound.into();
    }

    fn halt_audio(&mut self) {
        self.capture_playhead();
        #[cfg(not(target_arch = "wasm32"))]
        if self.preparing.take().is_some() && self.status == crate::i18n::t().preparing_audio_status
        {
            self.status = crate::i18n::t().stopped.into();
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.pending_play = false;
        }
        if matches!(self.gesture, Gesture::Audition) {
            self.gesture = Gesture::None;
            self.audition_holes.clear();
        }
        self.player.stop();
        self.preview_end_us = None;
        self.playing = false;
        self.playing_index = None;
    }

    /// True when the book on screen is the one whose audio is running.
    fn viewing_playback(&self) -> bool {
        self.playing && self.host.active_index() == self.playing_index
    }

    /// Stores the player clock on the book that started Play.
    fn capture_playhead(&mut self) {
        if !self.playing {
            return;
        }
        let position = self.player.position().0.max(0);
        if self.viewing_playback() {
            self.playhead_us = position;
            return;
        }
        if let Some(index) = self.playing_index {
            if let Some(slot) = self.document_views.get_mut(index) {
                slot.playhead_us = position;
            }
        }
    }

    fn shown_us(&self) -> i64 {
        if self.viewing_playback() {
            self.player.position().0
        } else {
            self.playhead_us
        }
    }

    fn cancel_audition(&mut self) {
        if matches!(self.gesture, Gesture::Audition) {
            self.end_audition();
        }
    }

    fn sync_playback(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        self.poll_preparation(ctx);
        if let Some(end) = self.preview_end_us {
            if self.player.position().0 >= end {
                self.halt_audio();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
        if !self.playing {
            return;
        }
        let end = self
            .playing_index
            .and_then(|index| self.host.book(index))
            .map(|book| aprint_playback::performance_end(book).0)
            .unwrap_or(0);
        if end <= 0 || self.player.position().0 >= end {
            self.halt_audio();
            ctx.request_repaint();
            return;
        }
        ctx.request_repaint();
    }

    fn undo(&mut self) {
        self.gesture = Gesture::None;
        self.staff_cache = None;
        match self.host.undo() {
            Ok(()) => self.status = crate::i18n::t().undid.into(),
            Err(err) => self.status = err.to_string(),
        }
    }

    fn redo(&mut self) {
        self.gesture = Gesture::None;
        self.staff_cache = None;
        match self.host.redo() {
            Ok(()) => self.status = crate::i18n::t().redid.into(),
            Err(err) => self.status = err.to_string(),
        }
    }

    fn select_all(&mut self) {
        let Some(book) = self.host.active_book() else {
            self.status = crate::i18n::t().open_book_first.into();
            return;
        };
        self.selection = book.holes().into_iter().map(|(id, _)| id).collect();
        self.status = format!("Selected {} holes", self.selection.len());
    }

    fn selected_holes(&self) -> Vec<(HoleId, Hole)> {
        let Some(book) = self.host.active_book() else {
            return Vec::new();
        };
        book.holes()
            .into_iter()
            .filter(|(id, _)| self.selection.contains(id))
            .collect()
    }

    fn delete_selection(&mut self) {
        let holes = self.selected_holes();
        if holes.is_empty() {
            self.status = crate::i18n::t().nothing_selected.into();
            return;
        }
        if self.apply_edit(Edit::RemoveHoles { holes }, "Deleted the selection.") {
            self.clear_selection();
        }
    }

    fn copy_selection(&mut self) {
        let holes = self.selected_holes();
        if holes.is_empty() {
            self.status = crate::i18n::t().nothing_selected.into();
            return;
        }
        self.clipboard = holes.into_iter().map(|(_, hole)| hole).collect();
        self.status = format!("Copied {} holes.", self.clipboard.len());
    }

    fn paste(&mut self) {
        if self.clipboard.is_empty() {
            self.status = crate::i18n::t().clipboard_empty.into();
            return;
        }
        let delta = paste_delta_us(&self.clipboard, self.player.position());
        let shifted: Vec<Hole> = self
            .clipboard
            .iter()
            .map(|hole| shifted_paste(hole, delta))
            .collect();
        let ids = {
            let Some(book) = self.host.active_book() else {
                self.status = crate::i18n::t().open_book_first.into();
                return;
            };
            fresh_hole_ids(book.holes().into_iter().map(|(id, _)| id), shifted.len())
        };
        let holes: Vec<_> = ids.iter().copied().zip(shifted).collect();
        if self.apply_edit(Edit::AddHoles { holes }, "Pasted holes.") {
            self.selection = ids.into_iter().collect();
        }
    }

    /// `merge_overlaps` mutates the book and returns the [`Edit`] it applied.
    /// Revert that edit, then [`Host::apply`] so the undo stack records it once.
    fn merge(&mut self) {
        let staged = {
            let Some(book) = self.host.active_book_mut() else {
                self.status = crate::i18n::t().open_book_first.into();
                return;
            };
            match merge_overlaps(book) {
                Ok(edit) => match edit.revert(book) {
                    Ok(()) if edit_changes_holes(&edit) => Ok(Some(edit)),
                    Ok(()) => Ok(None),
                    Err(err) => Err(err.to_string()),
                },
                Err(err) => Err(err.to_string()),
            }
        };
        match staged {
            Ok(Some(edit)) => {
                self.apply_edit(edit, "Merged overlapping holes.");
            }
            Ok(None) => self.status = crate::i18n::t().no_overlaps.into(),
            Err(err) => self.status = format!("Could not merge overlaps: {err}"),
        }
    }

    /// `transpose_semitones` mutates the book. The holes that moved are written
    /// back, then one [`Edit::ReplaceHoles`] is applied so [`Host::undo`] restores them.
    fn transpose(&mut self, semitones: i32) {
        if semitones == 0 {
            self.status = crate::i18n::t().transpose_zero.into();
            return;
        }
        let staged = {
            let Some(book) = self.host.active_book_mut() else {
                self.status = crate::i18n::t().open_book_first.into();
                return;
            };
            let before = book.holes();
            let stuck = transpose_semitones(book, semitones);
            let after: Vec<(HoleId, Hole)> = book.holes();
            let mut replaced = Vec::new();
            for (id, old) in before {
                if let Some((_, new_hole)) = after.iter().find(|(after_id, _)| *after_id == id) {
                    if *new_hole != old {
                        replaced.push((id, old, *new_hole));
                    }
                }
            }
            let mut restore_error = None;
            for (id, old, _) in &replaced {
                if let Err(err) = book.replace_hole(*id, *old) {
                    restore_error = Some(err.to_string());
                    break;
                }
            }
            match restore_error {
                Some(err) => Err(err),
                None => Ok((replaced, stuck.len())),
            }
        };
        match staged {
            Ok((replaced, stuck)) => {
                if replaced.is_empty() {
                    self.status = format!("{stuck} holes had no destination track.");
                    return;
                }
                let count = replaced.len();
                if self.apply_edit(
                    Edit::ReplaceHoles { holes: replaced },
                    &format!("Transposed {count} holes by {semitones} semitones."),
                ) && stuck > 0
                {
                    self.status = format!(
                        "Transposed {count} holes by {semitones} semitones. {stuck} stayed."
                    );
                }
            }
            Err(err) => self.status = format!("Could not transpose: {err}"),
        }
    }

    fn arrange_ids(&self) -> Vec<HoleId> {
        self.selection.iter().copied().collect()
    }

    fn arrange_ready(&mut self) -> bool {
        if self.host.active_book().is_none() {
            self.status = crate::i18n::t().score_need_book.into();
            return false;
        }
        if self.selection.is_empty() {
            self.status = crate::i18n::t().nothing_selected.into();
            return false;
        }
        true
    }

    fn arrange_blocked_reason(&self) -> Option<&'static str> {
        if self.host.active_book().is_none() {
            Some(crate::i18n::t().open_book_first)
        } else if self.selection.is_empty() {
            Some(crate::i18n::t().nothing_selected)
        } else {
            None
        }
    }

    fn arrange_menu_command(&self, ui: &mut egui::Ui, icon: char, label: &str) -> egui::Response {
        let enabled = self.arrange_blocked_reason().is_none();
        let response = editor_ui::menu_command(ui, enabled, icon, label, None);
        if let Some(reason) = self.arrange_blocked_reason() {
            response.on_disabled_hover_text(reason)
        } else {
            response
        }
    }

    fn octave(&mut self, semitones: i32) {
        if !self.arrange_ready() {
            return;
        }
        let ids = self.arrange_ids();
        let staged = {
            let Some(book) = self.host.active_book_mut() else {
                self.status = crate::i18n::t().score_need_book.into();
                return;
            };
            match add_octaves(book, &ids, semitones) {
                Ok(result) => match result.edit.revert(book) {
                    Ok(()) if edit_changes_holes(&result.edit) => {
                        Ok((result.edit, result.missing.len()))
                    }
                    Ok(()) => Ok((result.edit, result.missing.len())),
                    Err(err) => Err(err.to_string()),
                },
                Err(err) => Err(err.to_string()),
            }
        };
        match staged {
            Ok((edit, missing)) => {
                if !edit_changes_holes(&edit) {
                    self.status = crate::i18n::t().score_nothing.into();
                    return;
                }
                let added = match &edit {
                    Edit::AddHoles { holes } => holes.len(),
                    _ => 0,
                };
                let text = crate::i18n::t();
                let status = if missing > 0 {
                    crate::i18n::fill(
                        text.score_octave_missing,
                        &[("n", &added.to_string()), ("missing", &missing.to_string())],
                    )
                } else {
                    crate::i18n::fill(text.score_octave_done, &[("n", &added.to_string())])
                };
                self.apply_edit(edit, &status);
            }
            Err(err) => self.status = format!("Could not add octaves: {err}"),
        }
    }

    fn pick_selection(&mut self) {
        if !self.arrange_ready() {
            return;
        }
        let ids = self.arrange_ids();
        let staged = {
            let Some(book) = self.host.active_book_mut() else {
                self.status = crate::i18n::t().score_need_book.into();
                return;
            };
            let pick_mm = default_pick_mm(book);
            match pick_notes(book, &ids, pick_mm) {
                Ok(edit) => match edit.revert(book) {
                    Ok(()) => Ok(edit),
                    Err(err) => Err(err.to_string()),
                },
                Err(ArrangeError::PickTooShort { min_mm, .. }) => {
                    self.status = crate::i18n::fill(
                        crate::i18n::t().score_pick_short,
                        &[("min", &format!("{min_mm:.1}"))],
                    );
                    return;
                }
                Err(err) => Err(err.to_string()),
            }
        };
        match staged {
            Ok(edit) if edit_changes_holes(&edit) => {
                let n = match &edit {
                    Edit::ReplaceHoles { holes } => holes.len(),
                    _ => 0,
                };
                let status =
                    crate::i18n::fill(crate::i18n::t().score_pick_done, &[("n", &n.to_string())]);
                self.apply_edit(edit, &status);
            }
            Ok(_) => self.status = crate::i18n::t().score_nothing.into(),
            Err(err) => self.status = format!("Could not pick notes: {err}"),
        }
    }

    fn ligature_selection(&mut self) {
        if !self.arrange_ready() {
            return;
        }
        let ids = self.arrange_ids();
        let staged = {
            let Some(book) = self.host.active_book_mut() else {
                self.status = crate::i18n::t().score_need_book.into();
                return;
            };
            let join_mm = default_ligature_mm(book);
            match ligature_notes(book, &ids, join_mm) {
                Ok(edit) => match edit.revert(book) {
                    Ok(()) => Ok(edit),
                    Err(err) => Err(err.to_string()),
                },
                Err(err) => Err(err.to_string()),
            }
        };
        match staged {
            Ok(edit) if edit_changes_holes(&edit) => {
                let status = crate::i18n::fill(
                    crate::i18n::t().score_ligature_done,
                    &[("n", &ids.len().to_string())],
                );
                self.apply_edit(edit, &status);
            }
            Ok(_) => self.status = crate::i18n::t().score_nothing.into(),
            Err(err) => self.status = format!("Could not ligature notes: {err}"),
        }
    }

    fn score_toolbar(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        let labels = crate::preferences::current();
        editor_ui::toolbar(ui, "score", |bar| {
            bar.group(|ui| {
                ui.label(text.view_score);
                if self.score_folded {
                    if editor_ui::command_button(ui, icons::UNFOLD, text.score_unfold)
                        .on_hover_text(text.score_unfold_hover)
                        .clicked()
                    {
                        self.set_score_folded(false);
                    }
                } else {
                    if editor_ui::command_button(ui, icons::FOLD, text.score_fold)
                        .on_hover_text(text.score_fold_hover)
                        .clicked()
                    {
                        self.set_score_folded(true);
                    }
                    editor_ui::hint_line(ui, text.score_hint);
                    if let Some(line) = self.selected_note_explain() {
                        ui.label(line);
                    } else {
                        editor_ui::hint_line(ui, text.score_select_note);
                    }
                }
            });
            if !self.score_folded {
                bar.group(|ui| {
                    if finish_command(
                        editor_ui::command_button(
                            ui,
                            icons::ZOOM_IN,
                            command_text(labels, text.zoom_in),
                        ),
                        labels,
                        text.zoom_in,
                    )
                    .clicked()
                    {
                        self.score_px_per_mm = (self.score_px_per_mm * 1.25).min(80.0);
                        self.mark_score_zoom_ready();
                    }
                    if finish_command(
                        editor_ui::command_button(
                            ui,
                            icons::ZOOM_OUT,
                            command_text(labels, text.zoom_out),
                        ),
                        labels,
                        text.zoom_out,
                    )
                    .clicked()
                    {
                        self.score_px_per_mm = (self.score_px_per_mm / 1.25).max(0.05);
                        self.mark_score_zoom_ready();
                    }
                });
            }
        });
    }

    fn score_view(&self) -> ViewTransform {
        ViewTransform {
            origin_x_mm: self.view.origin_x_mm,
            origin_y_mm: self.view.origin_y_mm,
            px_per_mm: self.score_px_per_mm,
        }
    }

    fn mark_score_zoom_ready(&mut self) {
        if let Some(index) = self.host.active_index() {
            if let Some(slot) = self.document_views.get_mut(index) {
                slot.score_px_per_mm = self.score_px_per_mm;
                slot.score_zoom_ready = true;
            }
        }
    }

    fn ensure_score_zoom(&mut self) {
        let Some(index) = self.host.active_index() else {
            return;
        };
        let ready = self
            .document_views
            .get(index)
            .is_some_and(|slot| slot.score_zoom_ready);
        if ready {
            return;
        }
        let Some((_, _, score)) = self.staff_cache.as_ref() else {
            return;
        };
        let Some(book) = self.host.active_book() else {
            return;
        };
        self.score_px_per_mm =
            crate::score_view::readable_px_per_mm(book.scale(), score.crotchet_us)
                .clamp(0.05, 80.0);
        if let Some(slot) = self.document_views.get_mut(index) {
            slot.score_px_per_mm = self.score_px_per_mm;
            slot.score_zoom_ready = true;
        }
    }

    fn follow_playhead(&mut self, carton_w_px: f64, score_w_px: Option<f64>) {
        let (x_mm, length_mm) = {
            let Some(book) = self.host.active_book() else {
                return;
            };
            let scale = book.scale();
            (
                scale.time_to_mm(TimeUs(self.shown_us())).0,
                scale.time_to_mm(book.length_us()).0,
            )
        };
        let score = score_w_px.map(|width| (width, self.score_px_per_mm));
        let (width_px, px_per_mm) =
            crate::view::tighter_follow_view(carton_w_px, self.view.px_per_mm, score);
        self.view.origin_x_mm = follow_origin_x_mm(x_mm, length_mm, width_px, px_per_mm);
    }

    fn set_score_folded(&mut self, folded: bool) {
        self.score_folded = folded;
        crate::preferences::update(|edit| edit.set_score_folded(folded));
    }

    fn cached_staff(&mut self) -> Option<&aprint_kernel::StaffScore> {
        let index = self.host.active_index()?;
        let holes = self.host.active_book()?.hole_count();
        let stale = self
            .staff_cache
            .as_ref()
            .is_none_or(|(cached_index, cached_holes, _)| {
                *cached_index != index || *cached_holes != holes
            });
        if stale {
            let score = aprint_kernel::staff_score(self.host.active_book()?);
            self.staff_cache = Some((index, holes, score));
        }
        self.staff_cache.as_ref().map(|(_, _, score)| score)
    }

    fn score_canvas(&mut self, ui: &mut egui::Ui) -> crate::score_view::ScorePaint {
        let _ = self.cached_staff();
        self.ensure_score_zoom();
        let content_h = match (self.host.active_book(), self.staff_cache.as_ref()) {
            (Some(book), Some((_, _, score))) => {
                crate::score_view::content_height(book, score, self.score_view())
            }
            _ => crate::score_view::MIN_HEIGHT,
        }
        .max(ui.available_height());
        let mut paint = crate::score_view::ScorePaint::default();
        egui::ScrollArea::vertical()
            .id_salt("score-lanes")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                paint = self.paint_score_body(ui, content_h);
            });
        paint
    }

    fn paint_score_body(
        &mut self,
        ui: &mut egui::Ui,
        content_h: f32,
    ) -> crate::score_view::ScorePaint {
        let (response, painter) = ui.allocate_painter(
            egui::vec2(ui.available_width(), content_h),
            egui::Sense::click_and_drag(),
        );
        let rect = response.rect;
        self.score_width_px = (rect.width() - crate::score_view::GUTTER_W).max(1.0);
        let playhead = self.shown_us();
        let score_view = self.score_view();
        let paint = {
            let Some(book) = self.host.active_book() else {
                return crate::score_view::ScorePaint::default();
            };
            if let Some((_, _, score)) = self.staff_cache.as_ref() {
                crate::score_view::paint_score(
                    &painter,
                    rect,
                    crate::score_view::ScoreDraw {
                        book,
                        score,
                        view: score_view,
                        playhead_us: playhead,
                        selection: &self.selection,
                        color_by_stop: self.color_by_stop,
                    },
                )
            } else {
                let score = aprint_kernel::staff_score(book);
                crate::score_view::paint_score(
                    &painter,
                    rect,
                    crate::score_view::ScoreDraw {
                        book,
                        score: &score,
                        view: score_view,
                        playhead_us: playhead,
                        selection: &self.selection,
                        color_by_stop: self.color_by_stop,
                    },
                )
            }
        };
        if response.hovered() {
            let scroll = wheel_points(ui);
            if scroll.abs() > 0.0 {
                if let Some(pos) = response.hover_pos() {
                    let factor = (f64::from(scroll) * 0.001).exp();
                    let mut view = self.score_view();
                    zoom_about(
                        &mut view,
                        f64::from(pos.x - rect.left() - crate::score_view::GUTTER_W),
                        0.0,
                        factor,
                    );
                    self.view.origin_x_mm = view.origin_x_mm;
                    self.score_px_per_mm = view.px_per_mm;
                    self.mark_score_zoom_ready();
                }
            }
        }
        let middle = ui.input(|input| input.pointer.button_down(egui::PointerButton::Middle));
        if middle && response.dragged() {
            let dx = f64::from(response.drag_delta().x) / self.score_px_per_mm.max(1e-6);
            self.view.origin_x_mm -= dx;
        }
        if self.tool == Tool::PlayAtTime && !middle {
            if let Some(pos) = response.interact_pointer_pos() {
                if response.dragged() || response.clicked() {
                    if let Some(book) = self.host.active_book() {
                        let time =
                            crate::score_view::score_time(book, rect, self.score_view(), pos.x);
                        self.playhead_us = time.0.max(0);
                    }
                    if let Some(book) = self.host.active_book() {
                        self.audition_holes = holes_at_time(book, TimeUs(self.playhead_us))
                            .into_iter()
                            .collect();
                    }
                }
            }
            if response.drag_stopped() {
                self.audition_holes.clear();
            }
            return paint;
        }
        if response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                let hit = self.host.active_book().and_then(|book| {
                    if let Some((_, _, score)) = self.staff_cache.as_ref() {
                        crate::score_view::hit_score(book, score, rect, self.score_view(), pos)
                    } else {
                        let score = aprint_kernel::staff_score(book);
                        crate::score_view::hit_score(book, &score, rect, self.score_view(), pos)
                    }
                });
                if let Some(id) = hit {
                    let shift = ui.input(|input| input.modifiers.shift);
                    if shift {
                        if !self.selection.insert(id) {
                            self.selection.remove(&id);
                        }
                    } else {
                        self.clear_selection();
                        self.selection.insert(id);
                    }
                    if let Some(start) = self
                        .host
                        .active_book()
                        .and_then(|book| book.hole(id).map(|hole| hole.start.0))
                    {
                        self.playhead_us = start;
                    }
                } else if pos.x >= rect.left() + crate::score_view::GUTTER_W {
                    if let Some(book) = self.host.active_book() {
                        let time =
                            crate::score_view::score_time(book, rect, self.score_view(), pos.x);
                        self.playhead_us = time.0.max(0);
                    }
                    if !ui.input(|input| input.modifiers.shift) {
                        self.clear_selection();
                    }
                }
            }
        }
        if response.hovered() {
            if let Some(pos) = response.hover_pos() {
                if let Some(book) = self.host.active_book() {
                    if let Some((_, _, score)) = self.staff_cache.as_ref() {
                        if let Some(note) =
                            crate::score_view::note_at(book, score, rect, self.score_view(), pos)
                        {
                            response
                                .on_hover_text(crate::score_view::note_explain(book, score, note));
                        }
                    } else {
                        let score = aprint_kernel::staff_score(book);
                        if let Some(note) =
                            crate::score_view::note_at(book, &score, rect, self.score_view(), pos)
                        {
                            response
                                .on_hover_text(crate::score_view::note_explain(book, &score, note));
                        }
                    }
                }
            }
        }
        paint
    }

    fn selected_note_explain(&mut self) -> Option<String> {
        let id = self.selection.iter().copied().next()?;
        if self.selection.len() != 1 {
            return None;
        }
        let score = self.cached_staff()?.clone();
        let book = self.host.active_book()?;
        if let Some(note) = score.notes.iter().find(|note| note.hole == id) {
            return Some(crate::score_view::note_explain(book, &score, note));
        }
        let mark = score.marks.iter().find(|mark| mark.hole == id)?;
        Some(crate::i18n::fill(
            crate::i18n::t().score_register_explain,
            &[("name", &mark.label)],
        ))
    }

    fn apply_edit(&mut self, edit: Edit, success: &str) -> bool {
        self.gesture = Gesture::None;
        self.staff_cache = None;
        match self.host.apply(edit) {
            Ok(()) => {
                self.status = success.to_string();
                true
            }
            Err(err) => {
                self.status = format!("Edit failed: {err}");
                false
            }
        }
    }

    fn announce_book_instrument(&mut self, prefix: String) {
        match self.ensure_book_instrument() {
            InstrumentNote::Ready(name) => {
                self.status = if prefix.is_empty() {
                    format!("Instrument {name}.")
                } else {
                    format!("{prefix} Instrument {name}.")
                };
            }
            InstrumentNote::Problem(msg) => {
                self.status = if prefix.is_empty() {
                    msg
                } else {
                    format!("{prefix} {msg}")
                };
            }
            InstrumentNote::None => {
                if !prefix.is_empty() {
                    self.status = prefix;
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        self.prepare_heard_book();
    }

    /// Renders the open book once so the next Play does not stall the page.
    #[cfg(target_arch = "wasm32")]
    fn prepare_heard_book(&mut self) {
        if self.waiting_for_book_instrument() || self.playing {
            return;
        }
        let Some(book) = self.host.active_book() else {
            return;
        };
        let _ = self.player.prepare(book, self.soundfont.as_deref());
    }

    /// Loads this document's instrument.
    ///
    /// A bank already chosen for this book stays. Otherwise the book's
    /// `DesignedInstrumentName` is the definition. An empty name leaves this
    /// book silent. A missing name says so and does not borrow another book's bank.
    fn ensure_book_instrument(&mut self) -> InstrumentNote {
        if let Some(name) = self.instrument_for.clone() {
            return InstrumentNote::Ready(name);
        }
        let Some(name) = self.preferred_instrument_name() else {
            return InstrumentNote::None;
        };
        let Some(installed) = self
            .instruments
            .iter()
            .find(|item| item.instrument.name == name)
            .cloned()
        else {
            return if !self.library_ready() {
                InstrumentNote::Problem(crate::i18n::t().open_folder_to_hear.into())
            } else {
                InstrumentNote::Problem(crate::i18n::fill(
                    crate::i18n::t().no_instrument_named,
                    &[("name", &name)],
                ))
            };
        };
        match self.load_instrument_font(&installed) {
            Ok(font) => {
                let label = installed.instrument.name.clone();
                let note = if font.is_some() {
                    InstrumentNote::Ready(label.clone())
                } else {
                    InstrumentNote::Problem(format!("{label} has no playable samples."))
                };
                self.soundfont = font;
                self.instrument_for = Some(label.clone());
                self.selected_instrument = Some(label);
                note
            }
            Err(err) => InstrumentNote::Problem(err),
        }
    }

    fn preferred_instrument_name(&self) -> Option<String> {
        let name = self.host.active_book()?.meta().instrument_name.trim();
        if name.is_empty() {
            None
        } else {
            Some(name.to_string())
        }
    }

    /// Rebuilds the bank for an instrument this document already uses.
    fn refresh_loaded_font(&mut self, name: &str) {
        let Some(installed) = self
            .instruments
            .iter()
            .find(|item| item.instrument.name == name)
            .cloned()
        else {
            self.soundfont = None;
            self.instrument_for = None;
            self.bind_host_instrument();
            return;
        };
        match self.load_instrument_font(&installed) {
            Ok(font) => {
                self.soundfont = font;
                self.bind_host_instrument();
            }
            Err(_) => {
                self.soundfont = None;
                self.instrument_for = None;
                self.bind_host_instrument();
            }
        }
    }

    fn library_ready(&self) -> bool {
        #[cfg(target_arch = "wasm32")]
        {
            !self.web_library.instruments().is_empty()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.library.is_some()
        }
    }

    fn read_soundfont(
        &self,
        installed: &InstalledInstrument,
    ) -> Result<Option<Vec<u8>>, aprint_repository::RepoError> {
        #[cfg(target_arch = "wasm32")]
        {
            self.web_library.read_soundfont(installed)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(library) = self.library.as_ref() else {
                return Ok(None);
            };
            library.read_soundfont(installed)
        }
    }

    fn read_samples(
        &self,
        installed: &InstalledInstrument,
    ) -> Result<Vec<InstrumentSample>, aprint_repository::RepoError> {
        #[cfg(target_arch = "wasm32")]
        {
            self.web_library.read_samples(installed)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(library) = self.library.as_ref() else {
                return Ok(Vec::new());
            };
            library.read_samples(installed)
        }
    }

    fn instrument_picture(&self, installed: &InstalledInstrument) -> Option<Vec<u8>> {
        #[cfg(target_arch = "wasm32")]
        {
            self.web_library.read_picture(installed).ok().flatten()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.library
                .as_ref()
                .and_then(|library| library.read_picture(installed).ok().flatten())
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn begin_web_library(&mut self, ctx: &egui::Context) {
        self.web_library_port = Some(crate::web_library::Port::start(ctx));
    }

    #[cfg(target_arch = "wasm32")]
    fn begin_web_book(&mut self, ctx: &egui::Context) {
        self.web_book_port = crate::web_book::Port::start(ctx);
    }

    #[cfg(target_arch = "wasm32")]
    fn poll_web_book(&mut self) {
        let Some(msg) = self
            .web_book_port
            .as_ref()
            .and_then(crate::web_book::Port::try_recv)
        else {
            return;
        };
        self.web_book_port = None;
        match msg {
            crate::web_book::Msg::Book { name, bytes } => {
                self.open_book_bytes(&name, &bytes, None);
            }
            crate::web_book::Msg::Failed { name, err } => {
                let status = crate::i18n::fill(
                    crate::i18n::t().could_not_open,
                    &[("name", &name), ("err", &err)],
                );
                self.web_book_error = Some(status.clone());
                self.status = status;
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn poll_web_library(&mut self) {
        // Parsing a bundle on this thread stalls the playhead while the
        // already rendered sound keeps going. Hold the rest until Play stops.
        if self.playing {
            return;
        }
        let mut finished = false;
        loop {
            let Some(msg) = self
                .web_library_port
                .as_ref()
                .and_then(crate::web_library::Port::try_recv)
            else {
                break;
            };
            match msg {
                crate::web_library::Msg::Bundle { name, bytes } => {
                    if let Err(err) =
                        crate::web_library::apply_bundle(&mut self.web_library, &name, bytes)
                    {
                        self.status = crate::i18n::fill(
                            crate::i18n::t().could_not_load_instruments,
                            &[("err", &err)],
                        );
                    } else {
                        self.instruments = self.web_library.instruments().to_vec();
                        self.scales = self.web_library.scales();
                        self.attach_arrived_book_instrument();
                    }
                }
                crate::web_library::Msg::Done => {
                    finished = true;
                    self.web_library_port = None;
                    self.instruments = self.web_library.instruments().to_vec();
                    self.scales = self.web_library.scales();
                    self.status = self.web_book_error.take().unwrap_or_else(|| {
                        crate::i18n::fill(
                            crate::i18n::t().loaded_instruments,
                            &[("instruments", &self.instruments.len().to_string())],
                        )
                    });
                    if let Some(name) = self.instrument_for.clone() {
                        if self.soundfont.is_none() {
                            self.refresh_loaded_font(&name);
                        }
                    } else if self.host.active_book().is_some() {
                        let _ = self.ensure_book_instrument();
                    }
                    self.prepare_heard_book();
                    self.start_pending_play();
                }
                crate::web_library::Msg::Failed { err } => {
                    finished = true;
                    self.web_library_port = None;
                    self.status = crate::i18n::fill(
                        crate::i18n::t().could_not_load_instruments,
                        &[("err", &err)],
                    );
                    self.start_pending_play();
                }
            }
        }
        if finished {
            self.web_library_port = None;
        }
    }

    /// True while the shipped library is still arriving and this book's
    /// named instrument is not in memory yet.
    #[cfg(target_arch = "wasm32")]
    fn waiting_for_book_instrument(&self) -> bool {
        let wanted = self.preferred_instrument_name();
        let listed = wanted.as_ref().is_some_and(|name| {
            self.instruments
                .iter()
                .any(|item| item.instrument.name == *name)
        });
        play_waits_for_shipped_instrument(
            self.web_library_port.is_some(),
            wanted.as_deref(),
            self.instrument_for.is_some(),
            listed,
        )
    }

    /// Builds the book's bank as soon as its bundle is in the repository.
    #[cfg(target_arch = "wasm32")]
    fn attach_arrived_book_instrument(&mut self) {
        if self.instrument_for.is_some() {
            self.prepare_heard_book();
            self.start_pending_play();
            return;
        }
        let Some(name) = self.preferred_instrument_name() else {
            return;
        };
        if self
            .instruments
            .iter()
            .any(|item| item.instrument.name == name)
        {
            let _ = self.ensure_book_instrument();
            self.prepare_heard_book();
            self.start_pending_play();
        }
    }

    /// Starts a Play that waited for the book's instrument.
    #[cfg(target_arch = "wasm32")]
    fn start_pending_play(&mut self) {
        if !self.pending_play || self.waiting_for_book_instrument() {
            return;
        }
        self.pending_play = false;
        self.play();
    }

    fn load_instrument_font(
        &self,
        installed: &InstalledInstrument,
    ) -> Result<Option<Vec<u8>>, String> {
        if !self.library_ready() {
            return Err(crate::i18n::t().open_folder_first.into());
        }
        match self.read_soundfont(installed) {
            Ok(Some(bytes)) => return Ok(Some(bytes)),
            Ok(None) => {}
            Err(err) => return Err(format!("Could not read the soundfont: {err}")),
        }
        let samples = self
            .read_samples(installed)
            .map_err(|err| format!("Could not read samples: {err}"))?;
        Ok(bank_of(installed, &samples))
    }

    fn choose_instrument(&mut self, name: &str) {
        let Some(installed) = self
            .instruments
            .iter()
            .find(|item| item.instrument.name == name)
            .cloned()
        else {
            return;
        };
        let font_note = match self.load_instrument_font(&installed) {
            Ok(font) => {
                let note = if font.is_some() {
                    String::new()
                } else {
                    " (no playable samples)".into()
                };
                self.soundfont = font;
                self.instrument_for = Some(installed.instrument.name.clone());
                note
            }
            Err(err) => {
                self.soundfont = None;
                self.instrument_for = None;
                format!(" ({err})")
            }
        };
        let label = installed.instrument.name.clone();
        self.working_scale = Some(installed.instrument.scale.clone());
        self.selected_instrument = Some(label.clone());
        self.host.set_instrument(Some(installed.instrument));
        self.status = format!("Instrument {label}{font_note}");
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_instrument_editor(&mut self) {
        self.discard_instrument_edits = false;
        if let Some(path) = self.selected_bundle_path() {
            match InstrumentEditor::open(&path) {
                Ok(editor) => {
                    self.status = format!("Editing {}", path.display());
                    self.instrument_window = Some(editor);
                }
                Err(err) => self.status = format!("Could not open the instrument: {err}"),
            }
            return;
        }
        let mut editor = InstrumentEditor::blank();
        if let Some(name) = self.selected_instrument.clone() {
            editor.set_name(name);
        } else if let Some(scale) = self.working_scale.as_ref() {
            editor.set_name(scale.name());
        }
        if let Some(scale) = self.working_scale.clone() {
            editor.set_scale(scale);
            self.status = crate::i18n::t().opened_new_bundle.into();
        } else {
            self.status = crate::i18n::t().opened_new_instrument.into();
        }
        self.instrument_window = Some(editor);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn selected_bundle_path(&self) -> Option<PathBuf> {
        let name = self.selected_instrument.as_ref()?;
        self.instruments
            .iter()
            .find(|item| item.instrument.name == *name)?
            .bundle_path
            .clone()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn script_window(&mut self, ctx: &egui::Context) {
        if !self.script_desk.is_open() {
            return;
        }
        let mut open = true;
        let size = if self.script_desk.shows_source() {
            [760.0, 680.0]
        } else {
            [680.0, 400.0]
        };
        crate::tool_window::show(
            ctx,
            "aprint-book-scripts",
            crate::i18n::t().tools_scripts,
            size,
            &mut open,
            true,
            |ui| self.script_dock(ui),
        );
        if !open {
            self.script_desk.close();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn script_dock(&mut self, ui: &mut egui::Ui) {
        let book = self.host.active_book().cloned();
        let mut selected: Vec<(HoleId, Hole)> = book
            .as_ref()
            .map(|book| {
                self.selection
                    .iter()
                    .filter_map(|id| book.hole(*id).copied().map(|hole| (*id, hole)))
                    .collect()
            })
            .unwrap_or_default();
        selected.sort_by_key(|(id, hole)| (hole.track.0, hole.start.0, id.0));
        let ids: Vec<HoleId> = selected.iter().map(|(id, _)| *id).collect();
        let holes: Vec<Hole> = selected.into_iter().map(|(_, hole)| hole).collect();
        let instruments: Vec<(String, Scale)> = self
            .instruments
            .iter()
            .map(|item| (item.instrument.name.clone(), item.instrument.scale.clone()))
            .collect();
        let outcome = self.script_desk.show(
            ui,
            &crate::script_desk::ScriptInput {
                library: self.library.as_ref(),
                book: book.as_ref(),
                selection: &holes,
                selected_ids: &ids,
                instrument: self.selected_instrument.as_deref(),
                scales: &self.scales,
                instruments: &instruments,
                document: self.host.active_index(),
            },
        );
        self.finish_script(outcome);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn finish_script(&mut self, outcome: crate::script_desk::ScriptOutcome) {
        if !outcome.apply {
            if !outcome.status.is_empty() {
                self.status = outcome.status;
            }
            return;
        }
        let same = outcome.document == self.host.active_index();
        let mut applied = true;
        if !same && !matches!(outcome.effect, aprint_pipeline::BookEffect::None) {
            self.status = crate::i18n::t().script_book_changed.into();
            applied = false;
        } else if same {
            applied = match &outcome.effect {
                aprint_pipeline::BookEffect::None => {
                    if !outcome.status.is_empty() {
                        self.status = outcome.status.clone();
                    }
                    true
                }
                aprint_pipeline::BookEffect::ReplaceHoles(holes) => self.apply_script_holes(holes),
                aprint_pipeline::BookEffect::ReplaceSelection(holes) => {
                    self.apply_script_selection(&outcome.selection, holes)
                }
            };
        }
        if !applied {
            return;
        }
        for (book, instrument) in outcome.opened {
            let prefix = crate::i18n::fill(crate::i18n::t().opened_book, &[("name", &instrument)]);
            self.open_generated_book(book, instrument, prefix);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn apply_script_holes(&mut self, holes: &[Hole]) -> bool {
        let edit = {
            let Some(book) = self.host.active_book() else {
                self.status = crate::i18n::t().open_book_first.into();
                return false;
            };
            match replace_all_holes(book, holes) {
                Ok(edit) => edit,
                Err(err) => {
                    self.status = crate::i18n::fill(
                        crate::i18n::t().script_run_failed,
                        &[("err", &err.to_string())],
                    );
                    return false;
                }
            }
        };
        let count = holes.len().to_string();
        let message = crate::i18n::fill(crate::i18n::t().script_replaced, &[("count", &count)]);
        if self.apply_edit(edit, &message) {
            self.clear_selection();
            self.audition_holes.clear();
            true
        } else {
            false
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn apply_script_selection(&mut self, selected: &[HoleId], holes: &[Hole]) -> bool {
        let staged = {
            let Some(book) = self.host.active_book() else {
                self.status = crate::i18n::t().open_book_first.into();
                return false;
            };
            selection_edit(book, selected, holes)
        };
        match staged {
            Ok((edit, ids)) => {
                let count = ids.len().to_string();
                let message =
                    crate::i18n::fill(crate::i18n::t().script_replaced, &[("count", &count)]);
                if self.apply_edit(edit, &message) {
                    self.selection = ids.into_iter().collect();
                    self.audition_holes.clear();
                    true
                } else {
                    false
                }
            }
            Err(err) => {
                self.status =
                    crate::i18n::fill(crate::i18n::t().script_run_failed, &[("err", &err)]);
                false
            }
        }
    }

    fn choose_builtin_tool(&mut self, tool: Tool) {
        #[cfg(not(target_arch = "wasm32"))]
        self.deactivate_lua_tool();
        self.tool = tool;
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lua_tool_group(&mut self, bar: &mut editor_ui::Toolbar<'_>) {
        let names = self
            .library
            .as_ref()
            .and_then(|library| library.book_tools().ok())
            .unwrap_or_default();
        if names.is_empty() {
            return;
        }
        let labels = crate::preferences::current();
        let hint = crate::i18n::t().tool_lua_hint;
        bar.group(|ui| {
            for name in names {
                let active =
                    self.tool == Tool::Lua && self.lua_tool_name.as_deref() == Some(name.as_str());
                if finish_tool(
                    editor_ui::tool_button(ui, active, icons::LUA_TOOLS, &name),
                    labels,
                    &name,
                    hint,
                )
                .clicked()
                {
                    if active {
                        self.choose_builtin_tool(Tool::Create);
                    } else {
                        self.activate_lua_tool_from_library(&name);
                    }
                }
            }
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lua_tools_window(&mut self, ctx: &egui::Context) {
        if !self.tool_desk.is_open() {
            return;
        }
        let mut open = true;
        crate::tool_window::show(
            ctx,
            "aprint-lua-tools",
            crate::i18n::t().tools_lua_tools,
            [1040.0, 880.0],
            &mut open,
            true,
            |ui| {
                let outcome = self.tool_desk.show(
                    ui,
                    &crate::tool_desk::ToolDeskInput {
                        library: self.library.as_ref(),
                        book_open: self.host.active_book().is_some(),
                    },
                );
                if let Some((name, source)) = outcome.activate {
                    self.activate_lua_tool(&name, &source);
                } else if !outcome.status.is_empty() {
                    self.status = outcome.status;
                }
            },
        );
        if !open {
            self.tool_desk.close();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn activate_lua_tool_from_library(&mut self, name: &str) {
        let Some(library) = self.library.as_ref() else {
            self.status = crate::i18n::t().script_open_folder.into();
            return;
        };
        match library.read_book_tool(name) {
            Ok(source) => self.activate_lua_tool(name, &source),
            Err(err) => {
                self.status = crate::i18n::fill(
                    crate::i18n::t().tool_read_failed,
                    &[("err", &err.to_string())],
                );
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn activate_lua_tool(&mut self, name: &str, source: &str) {
        self.deactivate_lua_tool();
        let session = std::sync::Arc::new(std::sync::Mutex::new(
            aprint_pipeline::SessionBinding::default(),
        ));
        self.lua_session = Some(std::sync::Arc::clone(&session));
        self.sync_lua_session();
        let host = aprint_pipeline::share(LuaToolHost(session));
        match aprint_pipeline::BookTool::load(source, &host) {
            Ok(tool) => {
                self.lua_tool = Some(tool);
                self.lua_tool_name = Some(name.to_string());
                self.tool = Tool::Lua;
                self.lua_overlays.clear();
                self.lua_dragging = false;
                self.lua_last_pointer = None;
                if let Err(err) = self.lua_call(|tool, scale| tool.activated(scale)) {
                    self.status = crate::i18n::fill(crate::i18n::t().tool_failed, &[("err", &err)]);
                    self.deactivate_lua_tool();
                    self.tool = Tool::Create;
                    return;
                }
                self.status = crate::i18n::fill(crate::i18n::t().tool_loaded, &[("name", name)]);
                self.refresh_lua_paint();
            }
            Err(err) => {
                self.status = crate::i18n::fill(crate::i18n::t().tool_failed, &[("err", &err)]);
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn deactivate_lua_tool(&mut self) {
        if self.lua_tool.is_none() {
            self.lua_overlays.clear();
            self.lua_dragging = false;
            self.lua_last_pointer = None;
            return;
        }
        let _ = self.lua_call(|tool, scale| tool.unactivated(scale));
        self.lua_tool = None;
        self.lua_tool_name = None;
        self.lua_session = None;
        self.lua_overlays.clear();
        self.lua_dragging = false;
        self.lua_last_pointer = None;
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn sync_lua_session(&self) {
        let Some(session) = self.lua_session.as_ref() else {
            return;
        };
        let mut binding = session.lock().unwrap_or_else(|err| err.into_inner());
        binding.sync(
            self.scales.clone(),
            self.instruments
                .iter()
                .map(|item| (item.instrument.name.clone(), item.instrument.scale.clone()))
                .collect(),
            self.host.active_book().cloned(),
        );
        if let Some(library) = self.library.as_ref() {
            binding.remember_repository(Some(library.root().to_path_buf()));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lua_selection(&self) -> Vec<Hole> {
        let Some(book) = self.host.active_book() else {
            return Vec::new();
        };
        let mut holes: Vec<Hole> = self
            .selection
            .iter()
            .filter_map(|id| book.hole(*id).copied())
            .collect();
        holes.sort_by_key(|hole| (hole.track.0, hole.start.0, hole.length.0));
        holes
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lua_bind_book(&mut self) -> Result<(), String> {
        self.sync_lua_session();
        let Some(tool) = self.lua_tool.as_ref() else {
            return Err("no Lua tool is loaded".into());
        };
        let Some(book) = self.host.active_book() else {
            return Err(crate::i18n::t().open_book_first.into());
        };
        let selection = self.lua_selection();
        tool.bind(book, &selection, self.selected_instrument.as_deref())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lua_call(
        &mut self,
        body: impl FnOnce(
            &aprint_pipeline::BookTool,
            &Scale,
        ) -> Result<aprint_pipeline::ToolTurn, String>,
    ) -> Result<(), String> {
        self.lua_bind_book()?;
        let scale = self
            .host
            .active_book()
            .map(|book| book.scale().clone())
            .ok_or_else(|| crate::i18n::t().open_book_first.to_string())?;
        let turn = {
            let tool = self
                .lua_tool
                .as_ref()
                .ok_or_else(|| "no Lua tool is loaded".to_string())?;
            body(tool, &scale)?
        };
        self.apply_lua_turn(turn);
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn apply_lua_turn(&mut self, turn: aprint_pipeline::ToolTurn) {
        if let Some(status) = turn.status {
            self.status = status;
        } else if !turn.printed.is_empty() {
            self.status = turn.printed.join(" ");
        }
        match turn.effect {
            aprint_pipeline::ToolEffect::None => {}
            aprint_pipeline::ToolEffect::AddAndMerge(holes) => {
                let text = crate::i18n::t();
                self.commit_book_edit(text.punched_hole, text.no_hole_added, |book| {
                    let mut edits = Vec::new();
                    for hole in holes {
                        edits.push(add_merged(book, hole).map_err(|err| err.to_string())?);
                    }
                    Ok(Edit::Batch { edits })
                });
            }
            aprint_pipeline::ToolEffect::Cut(holes) => {
                let text = crate::i18n::t();
                self.commit_book_edit(text.fulfilled_craft, text.nothing_to_close, |book| {
                    let mut edits = Vec::new();
                    for hole in holes {
                        edits.push(
                            cut_span(book, hole.track, hole.start, hole.length)
                                .map_err(|err| err.to_string())?,
                        );
                    }
                    Ok(Edit::Batch { edits })
                });
            }
            aprint_pipeline::ToolEffect::ReplaceHoles(holes) => {
                self.apply_script_holes(&holes);
            }
            aprint_pipeline::ToolEffect::ReplaceSelection(holes) => {
                let ids: Vec<HoleId> = self.selection.iter().copied().collect();
                self.apply_script_selection(&ids, &holes);
            }
            aprint_pipeline::ToolEffect::Select(holes) => {
                self.selection.clear();
                if let Some(book) = self.host.active_book() {
                    for (id, hole) in book.holes() {
                        if holes.iter().any(|want| {
                            want.track == hole.track
                                && want.start == hole.start
                                && want.length == hole.length
                        }) {
                            self.selection.insert(id);
                        }
                    }
                }
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn refresh_lua_paint(&mut self) {
        if self.lua_bind_book().is_err() {
            self.lua_overlays.clear();
            return;
        }
        let painted = self
            .lua_tool
            .as_ref()
            .map(|tool| tool.paint())
            .unwrap_or_else(|| Ok(Vec::new()));
        match painted {
            Ok(overlays) => self.lua_overlays = overlays,
            Err(err) => {
                self.lua_overlays.clear();
                self.status = crate::i18n::fill(crate::i18n::t().tool_failed, &[("err", &err)]);
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lua_pointer(
        &self,
        pos: Option<egui::Pos2>,
        origin: egui::Pos2,
        button: Option<aprint_pipeline::ToolButton>,
        modifiers: egui::Modifiers,
    ) -> Option<aprint_pipeline::ToolPointer> {
        let (x_mm, y_mm) = self.book_mm(pos, origin)?;
        let book = self.host.active_book()?;
        let scale = book.scale();
        let track = track_at(scale, y_mm).map(|track| track.0);
        let start_us = Some(scale.mm_to_time(Mm(x_mm)).0);
        Some(aprint_pipeline::ToolPointer {
            x_mm,
            y_mm,
            track,
            start_us,
            button,
            shift: modifiers.shift,
            ctrl: modifiers.ctrl,
            alt: modifiers.alt,
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn handle_lua_pointer(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        book_origin: egui::Pos2,
    ) {
        let modifiers = ui.input(|input| input.modifiers);
        let pos = response.hover_pos().or(response.interact_pointer_pos());
        if let Some(event) = self.lua_pointer(pos, book_origin, None, modifiers) {
            if self.lua_last_pointer.as_ref() != Some(&event) {
                if let Err(err) = self.lua_call(|tool, scale| tool.mouse_moved(&event, scale)) {
                    self.status = crate::i18n::fill(crate::i18n::t().tool_failed, &[("err", &err)]);
                }
                self.lua_last_pointer = Some(event);
            }
        }
        if response.drag_started() {
            self.lua_dragging = true;
            let button =
                if ui.input(|input| input.pointer.button_down(egui::PointerButton::Secondary)) {
                    aprint_pipeline::ToolButton::Right
                } else {
                    aprint_pipeline::ToolButton::Left
                };
            if let Some(event) = self.lua_pointer(
                response.interact_pointer_pos(),
                book_origin,
                Some(button),
                modifiers,
            ) {
                if let Err(err) = self.lua_call(|tool, scale| tool.mouse_pressed(&event, scale)) {
                    self.status = crate::i18n::fill(crate::i18n::t().tool_failed, &[("err", &err)]);
                }
            }
        }
        if response.dragged() && self.lua_dragging {
            if let Some(event) = self.lua_pointer(
                response.interact_pointer_pos(),
                book_origin,
                None,
                modifiers,
            ) {
                if let Err(err) = self.lua_call(|tool, scale| tool.mouse_dragged(&event, scale)) {
                    self.status = crate::i18n::fill(crate::i18n::t().tool_failed, &[("err", &err)]);
                }
            }
        }
        if response.drag_stopped() && self.lua_dragging {
            self.lua_dragging = false;
            let button = if response.drag_stopped_by(egui::PointerButton::Secondary) {
                aprint_pipeline::ToolButton::Right
            } else {
                aprint_pipeline::ToolButton::Left
            };
            if let Some(event) = self.lua_pointer(
                response.interact_pointer_pos(),
                book_origin,
                Some(button),
                modifiers,
            ) {
                if let Err(err) = self.lua_call(|tool, scale| tool.mouse_released(&event, scale)) {
                    self.status = crate::i18n::fill(crate::i18n::t().tool_failed, &[("err", &err)]);
                }
            }
        } else if response.clicked() || response.secondary_clicked() {
            let button = if response.secondary_clicked() {
                aprint_pipeline::ToolButton::Right
            } else {
                aprint_pipeline::ToolButton::Left
            };
            if let Some(event) = self.lua_pointer(
                response.interact_pointer_pos(),
                book_origin,
                Some(button),
                modifiers,
            ) {
                if let Err(err) = self.lua_call(|tool, scale| tool.mouse_pressed(&event, scale)) {
                    self.status = crate::i18n::fill(crate::i18n::t().tool_failed, &[("err", &err)]);
                }
                if let Err(err) = self.lua_call(|tool, scale| tool.mouse_released(&event, scale)) {
                    self.status = crate::i18n::fill(crate::i18n::t().tool_failed, &[("err", &err)]);
                }
            }
        }
        self.refresh_lua_paint();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lua_keys(&mut self, ctx: &egui::Context) {
        let mut keys = Vec::new();
        ctx.input(|input| {
            if input.key_pressed(egui::Key::Plus) || input.key_pressed(egui::Key::Equals) {
                keys.push("+".to_string());
            }
            if input.key_pressed(egui::Key::Minus) {
                keys.push("-".to_string());
            }
            for event in &input.events {
                if let egui::Event::Text(text) = event {
                    for ch in text.chars() {
                        if ch != '+' && ch != '-' && !ch.is_control() {
                            keys.push(ch.to_string());
                        }
                    }
                }
            }
        });
        if keys.is_empty() {
            return;
        }
        for key in keys {
            if let Err(err) = self.lua_call(|tool, scale| tool.key_typed(&key, scale)) {
                self.status = crate::i18n::fill(crate::i18n::t().tool_failed, &[("err", &err)]);
                break;
            }
        }
        if self.tool == Tool::Lua {
            self.refresh_lua_paint();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn paint_lua_overlays(
        &self,
        painter: &egui::Painter,
        origin: egui::Pos2,
        scale: &Scale,
        pixels_per_point: f32,
    ) -> u32 {
        let mut shapes = 0u32;
        for overlay in &self.lua_overlays {
            match overlay {
                aprint_pipeline::ToolOverlay::Hole {
                    track,
                    start_us,
                    length_us,
                    label,
                } => {
                    let hole = Hole::new(TrackIndex(*track), TimeUs(*start_us), TimeUs(*length_us));
                    let rect = hole_rect_mm(scale, &hole);
                    let screen = screen_rect(
                        &self.view, origin, rect.x_mm, rect.y_mm, rect.w_mm, rect.h_mm,
                    );
                    painter.rect_stroke(
                        screen,
                        0.0,
                        egui::Stroke::new(1.5_f32, RUBBER),
                        egui::StrokeKind::Inside,
                    );
                    shapes = shapes.saturating_add(1);
                    if let Some(label) = label {
                        painter.text(
                            screen.left_top() + egui::vec2(2.0, -12.0),
                            egui::Align2::LEFT_BOTTOM,
                            label,
                            egui::FontId::proportional(12.0),
                            RUBBER,
                        );
                        shapes = shapes.saturating_add(1);
                    }
                    let _ = pixels_per_point;
                }
                aprint_pipeline::ToolOverlay::Label { x_mm, y_mm, text } => {
                    painter.text(
                        lua_overlay_pos(&self.view, origin, *x_mm, *y_mm),
                        egui::Align2::LEFT_BOTTOM,
                        text,
                        egui::FontId::proportional(12.0),
                        RUBBER,
                    );
                    shapes = shapes.saturating_add(1);
                }
                aprint_pipeline::ToolOverlay::Line {
                    x1_mm,
                    y1_mm,
                    x2_mm,
                    y2_mm,
                } => {
                    painter.line_segment(
                        [
                            lua_overlay_pos(&self.view, origin, *x1_mm, *y1_mm),
                            lua_overlay_pos(&self.view, origin, *x2_mm, *y2_mm),
                        ],
                        lua_overlay_stroke(),
                    );
                    shapes = shapes.saturating_add(1);
                }
                aprint_pipeline::ToolOverlay::Rect {
                    x_mm,
                    y_mm,
                    w_mm,
                    h_mm,
                } => {
                    painter.rect_stroke(
                        screen_rect(&self.view, origin, *x_mm, *y_mm, *w_mm, *h_mm),
                        0.0,
                        lua_overlay_stroke(),
                        egui::StrokeKind::Inside,
                    );
                    shapes = shapes.saturating_add(1);
                }
                aprint_pipeline::ToolOverlay::Circle { x_mm, y_mm, r_mm } => {
                    let radius = (*r_mm * self.view.px_per_mm.max(1e-6)) as f32;
                    painter.circle_stroke(
                        lua_overlay_pos(&self.view, origin, *x_mm, *y_mm),
                        radius,
                        lua_overlay_stroke(),
                    );
                    shapes = shapes.saturating_add(1);
                }
            }
        }
        shapes
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn model_editor_windows(&mut self, ctx: &egui::Context) {
        let instruments = self
            .instruments
            .iter()
            .map(|item| (item.instrument.name.clone(), item.instrument.scale.clone()))
            .collect();
        let active = self.host.active_book().cloned();
        self.model_tools
            .sync(self.scales.clone(), instruments, active);
        self.model_tools.show(ctx, crate::i18n::language().code());

        let opened = self.model_tools.take_opened();
        self.open_script_books(opened);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_recognition(&mut self) {
        if self.recognition.is_some() {
            return;
        }
        let opened = crate::recognition::TrainerApp::open(crate::recognition::Launch::default());
        match opened {
            Ok(mut app) => {
                app.host_in_studio();
                self.recognition = Some(app);
            }
            Err(err) => self.status = format!("{err:#}"),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn recognition_window(&mut self, ctx: &egui::Context) {
        if self.recognition.is_none() {
            return;
        }
        let mut open = true;
        let title = self
            .recognition
            .as_ref()
            .map(|app| app.title())
            .unwrap_or_default();
        crate::tool_window::show(
            ctx,
            "aprint-recognition",
            title,
            [1520.0, 980.0],
            &mut open,
            true,
            |ui| {
                if let Some(app) = &mut self.recognition {
                    app.show(ui);
                }
            },
        );
        let handed = self.recognition.as_mut().and_then(|app| app.take_handoff());
        if !open {
            self.recognition = None;
        }
        if let Some(book) = handed {
            let title = book.title().to_string();
            let instrument = book.meta().instrument_name.clone();
            let prefix = crate::i18n::fill(crate::i18n::t().recog_in_studio, &[("name", &title)]);
            self.open_generated_book(book, instrument, prefix);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_capture(&mut self) {
        if self.capture.is_some() {
            return;
        }
        self.capture = Some(crate::capture::CaptureApp::open(self.capture_instruments()));
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn capture_instruments(&self) -> Vec<(String, aprint_kernel::Scale)> {
        self.instruments
            .iter()
            .map(|item| (item.instrument.name.clone(), item.instrument.scale.clone()))
            .collect()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn capture_window(&mut self, ctx: &egui::Context) {
        if self.capture.is_none() {
            return;
        }
        let instruments = self.capture_instruments();
        if let Some(app) = &mut self.capture {
            app.set_instruments(instruments);
        }
        let mut open = true;
        let title = self
            .capture
            .as_ref()
            .map(|app| app.title())
            .unwrap_or_default();
        let screen = ctx.viewport_rect().size();
        let size = [
            (screen.x - 24.0).clamp(960.0, 1680.0),
            (screen.y - 48.0).clamp(720.0, 1200.0),
        ];
        crate::tool_window::show(
            ctx,
            "aprint-book-image",
            title,
            size,
            &mut open,
            true,
            |ui| {
                if let Some(app) = &mut self.capture {
                    app.show(ui);
                }
            },
        );
        let written = self.capture.as_mut().and_then(|app| app.take_result());
        if !open {
            self.capture = None;
        }
        if let Some(result) = written {
            let name = result.bookimage.display().to_string();
            self.strip = Some(crate::capture::StripBackground::new(
                result.book_path.clone(),
                result.bookimage,
                result.tile_px,
                result.tile_count,
            ));
            self.queue_book(ctx, result.book_path);
            self.pending_view = PendingView::FitHeight;
            self.status = crate::i18n::fill(crate::i18n::t().capture_wrote, &[("name", &name)]);
        }
    }

    /// Decodes at most one book-image tile that meets the view, outside the paint timer.
    #[cfg(not(target_arch = "wasm32"))]
    fn prepare_strip(&mut self, ctx: &egui::Context, size: egui::Vec2) {
        let matches = self
            .strip
            .as_ref()
            .is_some_and(|strip| self.host.active_path() == Some(strip.book_path.as_path()));
        if !matches {
            return;
        }
        let width_mm = self
            .host
            .active_book()
            .map(|book| book.scale().width().0)
            .unwrap_or(0.0);
        if let Some(strip) = &mut self.strip {
            strip.prepare(ctx, self.view, size, width_mm);
        }
    }

    fn begin_new_book(&mut self) {
        if self.new_book.is_some() {
            return;
        }
        let mut draft = crate::new_book::NewBook::new();
        if let Some(name) = self.selected_instrument.clone() {
            if let Some(scale) = self
                .instruments
                .iter()
                .find(|item| item.instrument.name == name)
                .map(|item| item.instrument.scale.clone())
            {
                draft.choose(&name, scale);
            }
        }
        self.new_book = Some(draft);
    }

    fn new_book_window(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.new_book.take() else {
            return;
        };
        let mut open = true;
        let mut outcome = None;
        let folder_open = self.library_ready();
        crate::theme::floating(crate::i18n::t().new_book_title, ctx)
            .id(egui::Id::unique("aprint-new-book"))
            .open(&mut open)
            .default_size([960.0, 720.0])
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                outcome = draft.ui(ui, &self.instruments, folder_open, |item| {
                    self.instrument_picture(item)
                });
            });
        match outcome {
            Some(crate::new_book::NewBookOutcome::Create(book)) => {
                let book = *book;
                let title = book.title().to_string();
                let instrument = book.meta().instrument_name.clone();
                let prefix = crate::i18n::fill(crate::i18n::t().created_book, &[("name", &title)]);
                self.open_generated_book(book, instrument, prefix);
            }
            Some(crate::new_book::NewBookOutcome::Cancel) => {}
            None if !open => {}
            None => self.new_book = Some(draft),
        }
    }

    fn open_generated_book(
        &mut self,
        mut book: aprint_kernel::Book,
        instrument: String,
        prefix: String,
    ) {
        book.meta_mut().instrument_name = instrument.clone();
        self.halt_audio();
        self.adopt_book_scale(&book);
        self.open_document(book, None);
        self.clear_selection();
        self.gesture = Gesture::None;
        self.playhead_us = 0;
        self.audition_holes.clear();
        self.choose_instrument(&instrument);
        if let Some(scale) = self.host.active_book().map(|book| book.scale().clone()) {
            self.working_scale = Some(scale);
        }
        self.announce_book_instrument(prefix);
    }

    fn instrument_editor_window(&mut self, ctx: &egui::Context) {
        if self.instrument_window.is_none() {
            return;
        }
        let dirty = self
            .instrument_window
            .as_ref()
            .is_some_and(|editor| editor.is_dirty());
        let close_allowed = !dirty || self.discard_instrument_edits;
        let mut open = true;
        let title = self
            .instrument_window
            .as_ref()
            .map(|editor| editor.title())
            .unwrap_or_default();
        let close_cancelled = crate::tool_window::show(
            ctx,
            "aprint-instrument-editor",
            title,
            [980.0, 680.0],
            &mut open,
            close_allowed,
            |ui| {
                if let Some(editor) = self.instrument_window.as_mut() {
                    editor.ui(ui, crate::instrument_editor::InstrumentWindow::Included);
                }
            },
        );
        let saved = self
            .instrument_window
            .as_mut()
            .and_then(|editor| editor.take_saved());
        if let Some(path) = saved {
            self.discard_instrument_edits = false;
            self.reload_library();
            self.status = format!("Saved {}", path.display());
        }
        if close_cancelled || !open {
            let dirty = self
                .instrument_window
                .as_ref()
                .is_some_and(|editor| editor.is_dirty());
            if dirty && !self.discard_instrument_edits {
                self.discard_instrument_edits = true;
                self.status =
                    "The instrument has unsaved edits. Close the window again to discard them."
                        .into();
            } else if !open {
                self.instrument_window = None;
                self.discard_instrument_edits = false;
            }
        }
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                let gap = f32::from(crate::theme::SPACE_LG);
                if self.active_unmatched_count() > 0 {
                    self.leftover_ui(ui);
                    ui.add_space(gap);
                }
                self.issues_ui(ui);
                ui.add_space(gap);
                self.book_facts_ui(ui);
                if !self.selection.is_empty() {
                    ui.add_space(gap);
                    self.selection_ui(ui);
                }
                if self.color_by_pitch {
                    ui.add_space(gap);
                    self.pitch_legend(ui);
                }
            });
    }

    fn refresh_issue_cache(&mut self) {
        let Some(index) = self.host.active_index() else {
            self.issue_cache = None;
            return;
        };
        let Some(stamp) = self.host.document_stamp(index) else {
            self.issue_cache = None;
            return;
        };
        let holes = self.host.active_book().map(Book::hole_count).unwrap_or(0);
        let fresh = self.issue_cache.as_ref().is_some_and(|cache| {
            cache.index == index && cache.stamp == stamp && cache.holes == holes
        });
        if fresh {
            return;
        }
        let issues = self.host.active_book().map(check).unwrap_or_default();
        let overlaps = issues
            .iter()
            .filter(|issue| issue.kind == IssueKind::OverlappingHole)
            .count();
        self.issue_cache = Some(IssueCache {
            index,
            stamp,
            holes,
            issues,
            overlaps,
        });
    }

    fn issues_ui(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        self.refresh_issue_cache();
        let (count, overlap_count) = self
            .issue_cache
            .as_ref()
            .map(|cache| (cache.issues.len(), cache.overlaps))
            .unwrap_or((0, 0));
        let title = crate::i18n::fill(text.issues_header, &[("n", &count.to_string())]);
        if count == 0 {
            ui.label(crate::theme::sidebar_heading(&title));
            return;
        }
        let mut look = None;
        let mut fix = None;
        let mut reduce_all = false;
        let mut merge_all = false;
        folding_section(ui, "book-issues", &title, text.issues_hint, |ui| {
            if overlap_count > 1 {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(text.issue_reduce_all).clicked() {
                        reduce_all = true;
                    }
                    if ui.button(text.edit_merge).clicked() {
                        merge_all = true;
                    }
                });
                ui.add_space(f32::from(crate::theme::SPACE_SM));
            }
            // The side panel already scrolls. A bounded list keeps only the
            // rows in view, so a few thousand findings do not build a widget each.
            let row_h = issue_row_height(ui);
            egui::ScrollArea::vertical()
                .id_salt("book-issue-rows")
                .max_height(ISSUE_LIST_HEIGHT)
                .auto_shrink([false, true])
                .show_rows(ui, row_h, count, |ui, range| {
                    for index in range {
                        let Some(issue) = self
                            .issue_cache
                            .as_ref()
                            .and_then(|cache| cache.issues.get(index))
                            .cloned()
                        else {
                            continue;
                        };
                        ui.push_id(index, |ui| {
                            ui.set_min_height(row_h);
                            if ui.button(issue_name(&issue)).clicked() {
                                look = Some(issue.clone());
                            }
                            editor_ui::hint_line(ui, issue_help(&issue));
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(text.issue_look).clicked() {
                                    look = Some(issue.clone());
                                }
                                if let Some(label) = issue_fix_label(&issue) {
                                    let can = self.issue_fix_edit(&issue).is_some();
                                    let button = ui.add_enabled(can, egui::Button::new(label));
                                    let button = if can {
                                        button
                                    } else {
                                        button.on_disabled_hover_text(text.issue_cannot_fix)
                                    };
                                    if button.clicked() {
                                        fix = Some(issue.clone());
                                    }
                                }
                            });
                        });
                    }
                });
        });
        if let Some(issue) = look {
            self.look_at_issue(&issue);
        }
        if reduce_all {
            self.reduce_all_overlaps();
        } else if merge_all {
            self.merge();
        } else if let Some(issue) = fix {
            self.apply_issue_fix(&issue);
        }
    }

    fn leftover_ui(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        let notes = self.active_unmatched();
        if notes.is_empty() {
            return;
        }
        let title = crate::i18n::fill(text.leftover_header, &[("n", &notes.len().to_string())]);
        let scale = self.host.active_book().map(|book| book.scale().clone());
        let mut look = None;
        let mut place = None;
        let mut fold_all = false;
        folding_section(ui, "book-leftover", &title, text.leftover_hint, |ui| {
            let can_fold_all = scale.as_ref().is_some_and(|scale| {
                notes.iter().any(|note| {
                    aprint_formats::recover_place(scale, note.midi, note.channel)
                        .is_some_and(|place| place.how == aprint_formats::RecoverHow::FoldOctave)
                })
            });
            let fold = ui.add_enabled(can_fold_all, egui::Button::new(text.leftover_fold_all));
            let fold = if can_fold_all {
                fold
            } else {
                fold.on_disabled_hover_text(text.leftover_none_fit)
            };
            if fold.clicked() {
                fold_all = true;
            }
            ui.add_space(f32::from(crate::theme::SPACE_SM));
            for (index, note) in notes.iter().enumerate() {
                ui.push_id(index, |ui| {
                    let line = leftover_line(note);
                    if ui.button(&line).clicked() {
                        look = Some(index);
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(text.issue_look).clicked() {
                            look = Some(index);
                        }
                        let recover = scale.as_ref().and_then(|scale| {
                            aprint_formats::recover_place(scale, note.midi, note.channel)
                        });
                        if recover.is_some_and(|place| {
                            place.how == aprint_formats::RecoverHow::FoldOctave
                        }) && ui.button(text.leftover_fold).clicked()
                        {
                            place = Some((index, aprint_formats::RecoverHow::FoldOctave));
                        }
                        if recover.is_some() && ui.button(text.leftover_nearest).clicked() {
                            place = Some((index, aprint_formats::RecoverHow::Nearest));
                        }
                    });
                    ui.add_space(f32::from(crate::theme::SPACE_SM));
                });
            }
        });
        if let Some(index) = look {
            self.look_at_unmatched(index);
        }
        if fold_all {
            self.fold_all_unmatched();
        } else if let Some((index, how)) = place {
            self.place_unmatched(index, how);
        }
    }

    fn active_unmatched_count(&self) -> usize {
        self.host
            .active_index()
            .and_then(|index| self.document_views.get(index))
            .map(|view| view.unmatched.len())
            .unwrap_or(0)
    }

    fn active_unmatched(&self) -> Vec<aprint_formats::UnmatchedNote> {
        self.host
            .active_index()
            .and_then(|index| self.document_views.get(index))
            .map(|view| view.unmatched.clone())
            .unwrap_or_default()
    }

    fn remember_unmatched(&mut self, notes: Vec<aprint_formats::UnmatchedNote>) {
        let Some(index) = self.host.active_index() else {
            return;
        };
        if let Some(slot) = self.document_views.get_mut(index) {
            slot.unmatched = notes;
        }
    }

    fn look_at_issue(&mut self, issue: &Issue) {
        self.scroll_to = issue.holes.first().copied();
        self.selection = issue.holes.iter().copied().collect();
        if let Some(id) = issue.holes.first().copied() {
            if let Some(book) = self.host.active_book() {
                if let Some(hole) = book.hole(id) {
                    let ids = book.holes_intersecting(hole.track, hole.start, hole.length);
                    if issue.kind == IssueKind::OverlappingHole {
                        self.selection = ids.into_iter().collect();
                    }
                }
            }
        }
    }

    fn look_at_unmatched(&mut self, index: usize) {
        let Some(note) = self.active_unmatched().get(index).cloned() else {
            return;
        };
        self.clear_selection();
        self.playhead_us = note.start.0.max(0);
        self.scroll_us = Some(note.start.0);
        self.status = leftover_line(&note);
    }

    fn issue_fix_edit(&self, issue: &Issue) -> Option<Edit> {
        let book = self.host.active_book()?;
        match issue.kind {
            IssueKind::OverlappingHole => {
                crate::issue_fix::trim_overlap(book, *issue.holes.first()?)
            }
            IssueKind::HoleTooSmall => crate::issue_fix::lengthen_hole(book, *issue.holes.first()?),
            IssueKind::InterleaveTooShort => crate::issue_fix::widen_gap(book, issue),
        }
    }

    fn apply_issue_fix(&mut self, issue: &Issue) {
        let Some(edit) = self.issue_fix_edit(issue) else {
            self.status = crate::i18n::t().issue_cannot_fix.into();
            return;
        };
        let success = match issue.kind {
            IssueKind::OverlappingHole => crate::i18n::t().issue_reduced,
            IssueKind::HoleTooSmall => crate::i18n::t().issue_lengthened,
            IssueKind::InterleaveTooShort => crate::i18n::t().issue_widened,
        };
        if self.apply_edit(edit, success) {
            self.look_at_issue(issue);
        }
    }

    fn reduce_all_overlaps(&mut self) {
        let Some(edit) = self
            .host
            .active_book()
            .and_then(crate::issue_fix::trim_all_overlaps)
        else {
            self.status = crate::i18n::t().no_overlaps.into();
            return;
        };
        self.apply_edit(edit, crate::i18n::t().issue_reduced_all);
    }

    fn place_unmatched(&mut self, index: usize, how: aprint_formats::RecoverHow) {
        let Some(note) = self.active_unmatched().get(index).cloned() else {
            return;
        };
        let Some(book) = self.host.active_book() else {
            return;
        };
        let Some(place) = aprint_formats::recover_place(book.scale(), note.midi, note.channel)
        else {
            self.status = crate::i18n::t().leftover_none_fit.into();
            return;
        };
        if how == aprint_formats::RecoverHow::FoldOctave
            && place.how != aprint_formats::RecoverHow::FoldOctave
        {
            self.status = crate::i18n::t().leftover_none_fit.into();
            return;
        }
        let ids = crate::view::fresh_hole_ids(book.holes().into_iter().map(|(id, _)| id), 1);
        let Some(id) = ids.first().copied() else {
            return;
        };
        let hole = aprint_formats::punched_hole(book.scale(), place.track, note.start, note.length);
        let track_name = editor_ui::note_text(place.midi);
        if self.apply_edit(
            Edit::AddHoles {
                holes: vec![(id, hole)],
            },
            &crate::i18n::fill(
                crate::i18n::t().leftover_placed,
                &[
                    ("note", &editor_ui::note_text(note.midi)),
                    ("track", &track_name),
                ],
            ),
        ) {
            self.drop_unmatched(index);
            self.selection = std::iter::once(id).collect();
            self.scroll_to = Some(id);
        }
    }

    fn fold_all_unmatched(&mut self) {
        let notes = self.active_unmatched();
        let Some(book) = self.host.active_book() else {
            return;
        };
        let scale = book.scale().clone();
        let existing: Vec<HoleId> = book.holes().into_iter().map(|(id, _)| id).collect();
        let mut planned = Vec::new();
        let mut kept = Vec::new();
        for note in notes {
            match aprint_formats::recover_place(&scale, note.midi, note.channel) {
                Some(place) if place.how == aprint_formats::RecoverHow::FoldOctave => {
                    planned.push((note, place));
                }
                _ => kept.push(note),
            }
        }
        if planned.is_empty() {
            self.status = crate::i18n::t().leftover_none_fit.into();
            return;
        }
        let ids = crate::view::fresh_hole_ids(existing, planned.len());
        let holes: Vec<_> = ids
            .iter()
            .copied()
            .zip(planned.iter().map(|(note, place)| {
                aprint_formats::punched_hole(&scale, place.track, note.start, note.length)
            }))
            .collect();
        let count = holes.len();
        if self.apply_edit(
            Edit::AddHoles { holes },
            &crate::i18n::fill(
                crate::i18n::t().leftover_placed_all,
                &[("n", &count.to_string())],
            ),
        ) {
            self.remember_unmatched(kept);
            self.selection = ids.into_iter().collect();
        }
    }

    fn drop_unmatched(&mut self, index: usize) {
        let Some(doc) = self.host.active_index() else {
            return;
        };
        if let Some(slot) = self.document_views.get_mut(doc) {
            if index < slot.unmatched.len() {
                slot.unmatched.remove(index);
            }
        }
    }

    fn sync_brief(&mut self) {
        let index = self.host.active_index();
        if self.brief_index == index {
            return;
        }
        self.brief_index = index;
        let Some(book) = self.host.active_book() else {
            self.brief_title.clear();
            self.brief_author.clear();
            self.brief_arranger.clear();
            self.brief_genre.clear();
            self.brief_instrument.clear();
            self.brief_description.clear();
            return;
        };
        self.brief_title = book.title().to_string();
        self.brief_author = book.meta().author.clone();
        self.brief_arranger = book.meta().arranger.clone();
        self.brief_genre = book.meta().genre.clone();
        self.brief_instrument = book.meta().instrument_name.clone();
        self.brief_description = book.meta().description.clone();
    }

    fn apply_brief(&mut self) {
        let Some(book) = self.host.active_book_mut() else {
            return;
        };
        let title = self.brief_title.trim().to_string();
        let author = self.brief_author.trim().to_string();
        let arranger = self.brief_arranger.trim().to_string();
        let genre = self.brief_genre.trim().to_string();
        let instrument = self.brief_instrument.trim().to_string();
        let description = self.brief_description.trim().to_string();
        let changed = book.title() != title
            || book.meta().author != author
            || book.meta().arranger != arranger
            || book.meta().genre != genre
            || book.meta().instrument_name != instrument
            || book.meta().description != description;
        if !changed {
            return;
        }
        book.set_title(title);
        let meta = book.meta_mut();
        meta.author = author;
        meta.arranger = arranger;
        meta.genre = genre;
        meta.instrument_name = instrument;
        meta.description = description;
        self.host.touch();
        self.status = crate::i18n::t().brief_saved.into();
    }

    fn book_facts_ui(&mut self, ui: &mut egui::Ui) {
        self.sync_brief();
        let text = crate::i18n::t();
        let Some(summary) = self.book_summary() else {
            folding_section(
                ui,
                "book-facts",
                text.this_book,
                text.open_book_first,
                |_| {},
            );
            return;
        };
        let hearing = self.hearing_line();
        folding_section(ui, "book-facts", text.this_book, text.brief_hint, |ui| {
            fact_line(ui, text.scale_section, &summary.scale);
            fact_line(ui, text.speed, &summary.speed);
            fact_line(ui, text.length, &summary.length);
            fact_line(ui, text.book_holes, &summary.holes);
            fact_line(ui, text.hearing, &hearing);
            ui.add_space(f32::from(crate::theme::SPACE_SM));
            brief_line(ui, text.field_title, &mut self.brief_title);
            brief_line(ui, text.field_author, &mut self.brief_author);
            brief_line(ui, text.field_arranger, &mut self.brief_arranger);
            brief_line(ui, text.field_genre, &mut self.brief_genre);
            brief_line(ui, text.book_instrument, &mut self.brief_instrument);
            ui.label(text.field_description);
            ui.add(
                egui::TextEdit::multiline(&mut self.brief_description)
                    .desired_rows(4)
                    .desired_width(ui.available_width()),
            );
        });
        self.apply_brief();
    }

    fn book_summary(&self) -> Option<BookSummary> {
        let book = self.host.active_book()?;
        let scale = book.scale();
        let metres = scale.time_to_mm(book.length_us()).0 / 1000.0;
        Some(BookSummary {
            scale: scale.name().to_string(),
            speed: format!("{:.1} mm/s", scale.speed_mm_s()),
            length: format!("{metres:.2} m"),
            holes: book.hole_count().to_string(),
        })
    }

    /// What Play will use. A loaded bank that differs from the file, or a book
    /// that cannot be heard, is written out on this line.
    fn hearing_line(&self) -> String {
        let text = crate::i18n::t();
        let file_name = self.preferred_instrument_name();
        if let Some(hearing) = &self.instrument_for {
            if self.soundfont.is_none() {
                return crate::i18n::fill(text.no_playable_samples, &[("label", hearing)]);
            }
            if let Some(file) = &file_name {
                if file != hearing {
                    return crate::i18n::fill(
                        text.hearing_other,
                        &[("hearing", hearing), ("file", file)],
                    );
                }
            }
            return hearing.clone();
        }
        let Some(file) = file_name else {
            return text.book_stays_silent.to_string();
        };
        if !self.library_ready() {
            return text.open_folder_to_hear.to_string();
        }
        let present = self
            .instruments
            .iter()
            .any(|item| item.instrument.name == file);
        if !present {
            return crate::i18n::fill(text.no_instrument_named, &[("name", &file)]);
        }
        file
    }

    fn selection_ui(&self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        let count = self.selection.len();
        folding_section(
            ui,
            "book-selection",
            text.selection_section,
            text.selection_hint,
            |ui| {
                if count == 1 {
                    if let Some(detail) = self.selected_hole_detail() {
                        ui.label(crate::i18n::fill(
                            text.create_track,
                            &[
                                ("index", detail.index.as_str()),
                                ("definition", detail.definition.as_str()),
                            ],
                        ));
                        fact_line(ui, text.length, &format!("{} mm", detail.length_mm));
                        return;
                    }
                    ui.label(text.selection_one);
                    return;
                }
                ui.label(crate::i18n::fill(
                    text.selected_holes_sentence,
                    &[("n", &count.to_string())],
                ));
            },
        );
    }

    fn selected_hole_detail(&self) -> Option<SelectedHole> {
        let id = self.selection.iter().next().copied()?;
        let book = self.host.active_book()?;
        let hole = book.hole(id).copied()?;
        let scale = book.scale();
        let definition = scale
            .tracks()
            .get(hole.track.0 as usize)
            .map(track_definition)
            .unwrap_or_default();
        Some(SelectedHole {
            index: hole.track.0.to_string(),
            definition,
            length_mm: format_mm(scale.time_to_mm(hole.length).0),
        })
    }

    fn pitch_legend(&self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        folding_section(
            ui,
            "book-pitch",
            text.color_by_pitch_title,
            text.colors_are_overlay,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = f32::from(crate::theme::SPACE_SM);
                    for pitch in 0..12u8 {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = f32::from(crate::theme::SPACE_XS);
                            let (red, green, blue) = pitch_rgb(pitch);
                            let (rect, _) = ui
                                .allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                            ui.painter().rect_filled(
                                rect,
                                2.0,
                                egui::Color32::from_rgb(red, green, blue),
                            );
                            ui.label(pitch_class_name(pitch));
                        });
                    }
                });
            },
        );
    }

    fn transpose_window(&mut self, ctx: &egui::Context) {
        if !self.transpose_open {
            return;
        }
        let mut open = true;
        let text = crate::i18n::t();
        crate::theme::floating(text.transpose_title, ctx)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(text.semitones);
                ui.add(egui::DragValue::new(&mut self.semitones).range(-96..=96));
                ui.horizontal(|ui| {
                    if ui.button(text.apply).clicked() {
                        let semitones = self.semitones;
                        self.transpose(semitones);
                        self.transpose_open = false;
                    }
                    if ui.button(text.cancel).clicked() {
                        self.transpose_open = false;
                    }
                });
            });
        if !open {
            self.transpose_open = false;
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn movie_window(&mut self, ctx: &egui::Context) {
        if !self.movie_open {
            return;
        }
        let mut open = true;
        let text = crate::i18n::t();
        let can_export = self.host.active_book().is_some() && !self.file_dialog;
        crate::theme::floating(text.movie_title, ctx)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                editor_ui::section(ui, text.movie_picture, text.movie_picture_hint, |ui| {
                    size_field(ui, text.movie_width, &mut self.movie_width);
                    size_field(ui, text.movie_height, &mut self.movie_height);
                });
                ui.add_space(f32::from(crate::theme::SPACE_LG));
                editor_ui::section(ui, text.movie_layers, text.movie_layers_hint, |ui| {
                    ui.checkbox(&mut self.movie_layers.ruler, text.layer_ruler);
                    ui.checkbox(&mut self.movie_layers.track_lines, text.layer_tracks);
                    ui.checkbox(&mut self.movie_layers.pipe_stops, text.layer_stops);
                    ui.checkbox(&mut self.movie_layers.markers, text.layer_markers);
                    ui.checkbox(&mut self.movie_layers.barlines, text.layer_barlines);
                    ui.checkbox(&mut self.movie_layers.tempo, text.layer_tempo);
                    ui.checkbox(&mut self.movie_layers.registration, text.layer_registration);
                    ui.checkbox(&mut self.movie_layers.errors, text.layer_errors);
                });
                ui.add_space(f32::from(crate::theme::SPACE_MD));
                ui.horizontal(|ui| {
                    let export = editor_ui::primary_button(ui, can_export, text.export_button);
                    let export = if can_export {
                        export
                    } else if self.file_dialog {
                        export.on_disabled_hover_text(text.file_window_open)
                    } else {
                        export.on_disabled_hover_text(text.open_book_first)
                    };
                    if export.clicked() {
                        self.movie_open = false;
                        self.pending = Some(Pending::ExportMovie);
                    }
                    if ui.button(text.cancel).clicked() {
                        self.movie_open = false;
                    }
                });
            });
        if !open {
            self.movie_open = false;
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn pdf_window(&mut self, ctx: &egui::Context) {
        if !self.pdf_open {
            return;
        }
        let mut open = true;
        let text = crate::i18n::t();
        let paper = self.pdf_paper;
        let orientation = self.pdf_orientation;
        let notice = self.host.active_book().map(|book| {
            match aprint_print::plan(book, paper, orientation) {
                Ok(plan) => {
                    let pages = crate::i18n::fill(
                        text.pdf_pages,
                        &[
                            ("count", &plan.pages.to_string()),
                            ("span", &format!("{:.1}", plan.span_mm)),
                        ],
                    );
                    PdfNotice::Ready(format!("{pages} {}", text.pdf_real))
                }
                Err(aprint_print::PrintError::TooWide(wide)) => {
                    PdfNotice::Blocked(pdf_too_wide(&wide))
                }
                Err(err) => PdfNotice::Blocked(crate::i18n::fill(
                    text.pdf_unusable,
                    &[("err", &err.to_string())],
                )),
            }
        });
        let can_export = matches!(notice, Some(PdfNotice::Ready(_))) && !self.file_dialog;
        crate::theme::floating(text.pdf_title, ctx)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                if let Some(PdfNotice::Blocked(message)) = &notice {
                    editor_ui::error_banner(ui, message);
                }
                editor_ui::section(ui, text.pdf_page, text.pdf_page_hint, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = f32::from(crate::theme::SPACE_XS);
                        ui.label(text.pdf_paper);
                        egui::ComboBox::from_id_salt("pdf-paper")
                            .selected_text(self.pdf_paper.label())
                            .show_ui(ui, |ui| {
                                for paper in aprint_print::Paper::ALL {
                                    ui.selectable_value(&mut self.pdf_paper, paper, paper.label());
                                }
                            });
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = f32::from(crate::theme::SPACE_XS);
                        ui.label(text.pdf_orientation);
                        let orientation =
                            if self.pdf_orientation == aprint_print::Orientation::Portrait {
                                text.pdf_portrait
                            } else {
                                text.pdf_landscape
                            };
                        egui::ComboBox::from_id_salt("pdf-orientation")
                            .selected_text(orientation)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.pdf_orientation,
                                    aprint_print::Orientation::Portrait,
                                    text.pdf_portrait,
                                );
                                ui.selectable_value(
                                    &mut self.pdf_orientation,
                                    aprint_print::Orientation::Landscape,
                                    text.pdf_landscape,
                                );
                            });
                    });
                    if let Some(PdfNotice::Ready(message)) = &notice {
                        ui.label(message);
                    }
                });
                ui.add_space(f32::from(crate::theme::SPACE_MD));
                ui.horizontal(|ui| {
                    let export = editor_ui::primary_button(ui, can_export, text.export_button);
                    let export = if can_export {
                        export
                    } else if self.file_dialog {
                        export.on_disabled_hover_text(text.file_window_open)
                    } else if let Some(PdfNotice::Blocked(message)) = &notice {
                        export.on_disabled_hover_text(message)
                    } else {
                        export.on_disabled_hover_text(text.open_book_first)
                    };
                    if export.clicked() {
                        self.pdf_open = false;
                        self.pending = Some(Pending::ExportPdf);
                    }
                    if ui.button(text.cancel).clicked() {
                        self.pdf_open = false;
                    }
                });
            });
        if !open {
            self.pdf_open = false;
        }
    }

    fn begin_midi_import(&mut self) {
        if self.midi_import.is_none() {
            let mut draft = crate::midi_import::MidiImportDraft::new();
            if let Some(name) = self
                .preferred_instrument_name()
                .or_else(|| self.selected_instrument.clone())
            {
                if let Some(scale) = self
                    .instruments
                    .iter()
                    .find(|item| item.instrument.name == name)
                    .map(|item| item.instrument.scale.clone())
                {
                    draft.choose(&name, scale);
                }
            }
            if let Some(book) = self.host.active_book() {
                draft.set_fallback(book.scale().name().to_string(), book.scale().clone());
            } else if let Some(scale) = self.working_scale.clone() {
                draft.set_fallback(scale.name().to_string(), scale);
            } else if let Some(scale) = self.scales.first().cloned() {
                draft.set_fallback(scale.name().to_string(), scale);
            }
            self.midi_import = Some(draft);
        }
        if self
            .midi_import
            .as_ref()
            .is_some_and(|draft| draft.needs_file())
            && !self.file_dialog
        {
            self.pending = Some(Pending::ImportMidi);
        }
    }

    fn accept_midi_file(&mut self, name: String, bytes: Vec<u8>) {
        if self.midi_import.is_none() {
            self.begin_midi_import();
            self.pending = None;
        }
        if let Some(draft) = self.midi_import.as_mut() {
            draft.load_file(name, bytes);
        }
    }

    fn midi_import_window(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.midi_import.take() else {
            return;
        };
        let mut open = true;
        let mut outcome = None;
        let folder_open = self.library_ready();
        let file_dialog = self.file_dialog;
        crate::theme::floating(crate::i18n::t().dialog_import_midi, ctx)
            .id(egui::Id::unique("aprint-midi-import"))
            .open(&mut open)
            .default_size([1100.0, 800.0])
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                outcome = draft.ui(
                    ui,
                    &self.instruments,
                    folder_open,
                    file_dialog,
                    cfg!(not(target_arch = "wasm32")),
                );
            });
        match outcome {
            Some(crate::midi_import::MidiImportOutcome::ChooseFile) => {
                self.midi_import = Some(draft);
                if !self.file_dialog {
                    self.pending = Some(Pending::ImportMidi);
                }
            }
            Some(crate::midi_import::MidiImportOutcome::Import {
                name,
                bytes,
                scale,
                instrument,
                options,
            }) => self.run_midi_import(&name, &bytes, *scale, instrument, options),
            Some(crate::midi_import::MidiImportOutcome::OpenModel {
                name,
                bytes,
                scale,
                instrument,
                options,
            }) => {
                self.midi_import = Some(draft);
                self.open_midi_import_model(&name, &bytes, *scale, instrument, options);
            }
            Some(crate::midi_import::MidiImportOutcome::Cancel) => {}
            None if !open => {}
            None => self.midi_import = Some(draft),
        }
    }

    fn open_midi_import_model(
        &mut self,
        name: &str,
        data: &[u8],
        scale: aprint_kernel::Scale,
        instrument: Option<String>,
        options: aprint_formats::MidiImportOptions,
    ) {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (name, data, scale, instrument, options);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if !Path::new(name).is_file() {
                self.status = crate::i18n::t().midi_import_need_path.into();
                return;
            }
            let Ok(scan) = aprint_formats::scan_midi(data) else {
                self.status =
                    crate::i18n::fill(crate::i18n::t().could_not_import_midi, &[("err", "scan")]);
                return;
            };
            let instruments = self
                .instruments
                .iter()
                .map(|item| (item.instrument.name.clone(), item.instrument.scale.clone()))
                .collect();
            self.model_tools.sync(
                self.scales.clone(),
                instruments,
                self.host.active_book().cloned(),
            );
            let mut binding = aprint_pipeline::SessionBinding::default();
            binding.sync(
                self.scales.clone(),
                self.instruments
                    .iter()
                    .map(|item| (item.instrument.name.clone(), item.instrument.scale.clone()))
                    .collect(),
                self.host.active_book().cloned(),
            );
            let host = aprint_pipeline::share(binding);
            let instrument_name = instrument
                .clone()
                .or_else(|| self.selected_instrument.clone())
                .unwrap_or_else(|| scale.name().to_string());
            match aprint_pipeline::midi_import_graph(
                name,
                &scale,
                &instrument_name,
                &options,
                &scan.notes,
                &host,
            ) {
                Ok(graph) => {
                    self.model_tools.open_graph(graph);
                    self.status = crate::i18n::t().midi_import_model_opened.into();
                }
                Err(err) => {
                    self.status =
                        crate::i18n::fill(crate::i18n::t().could_not_import_midi, &[("err", &err)]);
                }
            }
        }
    }

    fn run_midi_import(
        &mut self,
        name: &str,
        data: &[u8],
        scale: aprint_kernel::Scale,
        instrument: Option<String>,
        options: aprint_formats::MidiImportOptions,
    ) {
        match aprint_formats::import_midi_with(data, &scale, options) {
            Ok(imported) => {
                let unmatched = imported.unmatched.len();
                let leftover = imported.unmatched;
                let mut book = imported.book;
                book.set_title(crate::midi_import::book_title(name));
                if let Some(instrument) = instrument.clone() {
                    book.meta_mut().instrument_name = instrument;
                }
                let prefix = crate::i18n::fill(
                    crate::i18n::t().imported_midi,
                    &[("name", name), ("unmatched", &unmatched.to_string())],
                );
                if let Some(instrument) = instrument {
                    self.open_generated_book(book, instrument, prefix);
                } else {
                    self.halt_audio();
                    self.adopt_book_scale(&book);
                    self.open_document(book, None);
                    self.clear_selection();
                    self.playhead_us = 0;
                    self.audition_holes.clear();
                    self.announce_book_instrument(prefix);
                }
                self.remember_unmatched(leftover);
            }
            Err(err) => {
                self.status = crate::i18n::fill(
                    crate::i18n::t().could_not_import_midi,
                    &[("err", &err.to_string())],
                );
            }
        }
    }

    fn book_and_score(&mut self, ui: &mut egui::Ui) {
        if !self.show_score || self.host.active_book().is_none() {
            self.canvas(ui, false);
            return;
        }
        if self.score_folded {
            let toolbar_h = ui.spacing().interact_size.y + f32::from(crate::theme::SPACE_SM);
            let carton_h = (ui.available_height() - toolbar_h).max(crate::score_view::MIN_CARTON);
            ui.allocate_ui(egui::vec2(ui.available_width(), carton_h), |ui| {
                self.canvas(ui, false);
            });
            self.score_toolbar(ui);
            return;
        }
        let total = ui.available_height();
        let toolbar_h = ui.spacing().interact_size.y + f32::from(crate::theme::SPACE_SM);
        let splitter = 6.0;
        let score_h = self.score_height.clamp(
            crate::score_view::MIN_HEIGHT,
            (total - crate::score_view::MIN_CARTON - toolbar_h - splitter)
                .max(crate::score_view::MIN_HEIGHT),
        );
        let carton_h = (total - score_h - toolbar_h - splitter).max(crate::score_view::MIN_CARTON);
        ui.allocate_ui(egui::vec2(ui.available_width(), carton_h), |ui| {
            self.canvas(ui, true);
        });
        let split = ui.allocate_response(
            egui::vec2(ui.available_width(), splitter),
            egui::Sense::drag(),
        );
        ui.painter()
            .rect_filled(split.rect, 0.0, crate::theme::STROKE);
        if split.dragged() {
            self.score_height = (self.score_height - split.drag_delta().y)
                .clamp(crate::score_view::MIN_HEIGHT, crate::score_view::MAX_HEIGHT);
        }
        if split.drag_stopped() {
            let height = self.score_height;
            crate::preferences::update(|edit| edit.set_score_height(height));
        }
        self.score_toolbar(ui);
        let score = self.score_canvas(ui);
        if let Some((mut load, started, rect)) = self.pending_paint.take() {
            load.holes_drawn = load.holes_drawn.saturating_add(score.holes_drawn);
            load.shapes = load.shapes.saturating_add(score.shapes);
            self.finish_display(load.holes_in_book, load.holes_drawn, load.shapes, started);
            if let Some(painter_rect) = ui.ctx().input(|_| Some(rect)) {
                let painter = ui.painter().with_clip_rect(painter_rect);
                self.paint_hud(&painter, painter_rect);
            }
        }
    }

    fn canvas(&mut self, ui: &mut egui::Ui, score_visible: bool) {
        let (response, painter) =
            ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
        let rect = response.rect;
        painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(214, 210, 202));
        if self.host.active_book().is_none() {
            let started = Instant::now();
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Open a book from the File menu.",
                egui::FontId::proportional(16.0),
                egui::Color32::DARK_GRAY,
            );
            self.finish_display(0, 0, 1, started);
            self.paint_hud(&painter, rect);
            return;
        }
        let book_origin = rect.min + egui::vec2(0.0, RULER_H);
        let book_size = egui::vec2(rect.width(), (rect.height() - RULER_H).max(1.0));
        self.carton_width_px = book_size.x;
        match self.pending_view {
            PendingView::None => {}
            PendingView::FitHeight => {
                self.apply_fit(f64::from(book_size.y));
                self.pending_view = PendingView::None;
            }
            PendingView::ShowStart => {
                self.apply_fit(f64::from(book_size.y));
                self.view.origin_x_mm = -FIT_MARGIN_MM;
                self.pending_view = PendingView::None;
            }
        }
        if self.viewing_playback() {
            let score_w = if score_visible {
                let _ = self.cached_staff();
                self.ensure_score_zoom();
                Some((f64::from(book_size.x) - f64::from(crate::score_view::GUTTER_W)).max(1.0))
            } else {
                None
            };
            self.follow_playhead(f64::from(book_size.x), score_w);
        }
        if let Some(id) = self.scroll_to.take() {
            self.scroll_hole_into_view(id, f64::from(book_size.y));
        }
        if let Some(time) = self.scroll_us.take() {
            self.scroll_time_into_view(time, f64::from(book_size.y));
        }
        self.handle_pointer(ui, &response, book_origin, book_size);
        #[cfg(not(target_arch = "wasm32"))]
        self.prepare_strip(ui.ctx(), book_size);
        let started = Instant::now();
        let mut load = self.paint_book(&painter, book_origin, book_size);
        load.shapes = load.shapes.saturating_add(self.draw_ruler(&painter, rect));
        load.shapes =
            load.shapes
                .saturating_add(self.draw_playhead(&painter, book_origin, book_size));
        if self.show_score && !self.score_folded {
            self.pending_paint = Some((load, started, rect));
        } else {
            self.finish_display(load.holes_in_book, load.holes_drawn, load.shapes, started);
            self.paint_hud(&painter, rect);
        }
    }

    fn finish_display(
        &mut self,
        holes_in_book: u32,
        holes_drawn: u32,
        shapes: u32,
        started: Instant,
    ) {
        let paint_us = u32::try_from(started.elapsed().as_micros()).unwrap_or(u32::MAX);
        self.display.record(DisplaySample {
            holes_in_book,
            holes_drawn,
            shapes,
            paint_us,
            frame_us: self.frame_us,
        });
    }

    fn paint_hud(&self, painter: &egui::Painter, rect: egui::Rect) {
        let line = self.display.line();
        if line.is_empty() {
            return;
        }
        let color = if self.display.over_budget() {
            egui::Color32::from_rgb(255, 196, 120)
        } else {
            egui::Color32::from_rgb(236, 236, 232)
        };
        let galley = painter.layout_no_wrap(line.to_owned(), egui::FontId::monospace(12.0), color);
        let pad = 6.0;
        let size = galley.size() + egui::vec2(pad * 2.0, pad * 2.0);
        let hud = egui::Rect::from_min_size(
            egui::pos2(rect.max.x - size.x - 8.0, rect.max.y - size.y - 8.0),
            size,
        );
        painter.rect_filled(
            hud,
            4.0,
            egui::Color32::from_rgba_unmultiplied(28, 28, 28, 220),
        );
        painter.galley(hud.min + egui::vec2(pad, pad), galley, color);
    }

    fn apply_fit(&mut self, height_px: f64) {
        let width_mm = {
            let Some(book) = self.host.active_book() else {
                return;
            };
            book.scale().width().0
        };
        self.view.px_per_mm = fit_height_px_per_mm(height_px, width_mm, FIT_MARGIN_MM);
        self.view.origin_y_mm = -FIT_MARGIN_MM;
    }

    fn scroll_hole_into_view(&mut self, id: HoleId, book_h: f64) {
        let Some(book) = self.host.active_book() else {
            return;
        };
        let Some(hole) = book.hole(id).copied() else {
            return;
        };
        let rect = hole_rect_mm(book.scale(), &hole);
        self.view.origin_x_mm = rect.x_mm - 48.0 / self.view.px_per_mm;
        self.view.origin_y_mm = rect.y_mm + rect.h_mm * 0.5 - (book_h * 0.5) / self.view.px_per_mm;
    }

    fn scroll_time_into_view(&mut self, time_us: i64, book_h: f64) {
        let Some(book) = self.host.active_book() else {
            return;
        };
        let x_mm = book.scale().time_to_mm(TimeUs(time_us.max(0))).0;
        self.view.origin_x_mm = x_mm - 48.0 / self.view.px_per_mm;
        let mid_y = book.scale().width().0 * 0.5;
        self.view.origin_y_mm = mid_y - (book_h * 0.5) / self.view.px_per_mm;
    }

    fn handle_pointer(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        book_origin: egui::Pos2,
        book_size: egui::Vec2,
    ) {
        let view_w = f64::from(book_size.x);
        let view_h = f64::from(book_size.y);
        if (response.hovered() || response.dragged())
            && !ui.input(|input| input.pointer.button_down(egui::PointerButton::Middle))
        {
            if let Some(cursor) = tool_cursor(self.tool) {
                ui.ctx().set_cursor_icon(cursor);
            }
        }
        if response.hovered() {
            let scroll = wheel_points(ui);
            if scroll.abs() > 0.0 {
                if let Some(pos) = response.hover_pos() {
                    let local = pos - book_origin;
                    let factor = (f64::from(scroll) * 0.001).exp();
                    zoom_about(
                        &mut self.view,
                        f64::from(local.x),
                        f64::from(local.y),
                        factor,
                    );
                }
            }
        }
        let middle = ui.input(|input| input.pointer.button_down(egui::PointerButton::Middle));
        if tool_middle_pans(self.tool) && middle {
            self.gesture = Gesture::None;
            if response.dragged_by(egui::PointerButton::Middle) {
                let delta = response.drag_delta();
                let px = self.view.px_per_mm.max(1e-6);
                self.view.origin_x_mm -= f64::from(delta.x) / px;
                self.view.origin_y_mm -= f64::from(delta.y) / px;
            }
            if self.tool == Tool::Punch {
                let pos = response.hover_pos().or(response.interact_pointer_pos());
                self.punch_hover = self.book_mm(pos, book_origin);
            }
            return;
        }
        if self.tool == Tool::PlayAtTime && !middle {
            self.pointer_audition(ui, response, book_origin);
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.tool == Tool::Lua && !middle {
            self.handle_lua_pointer(ui, response, book_origin);
            return;
        }
        if response.drag_started() {
            let shift = ui.input(|input| input.modifiers.shift);
            let ctrl = ui.input(|input| input.modifiers.ctrl);
            let secondary =
                ui.input(|input| input.pointer.button_down(egui::PointerButton::Secondary));
            self.begin_drag(
                response.interact_pointer_pos(),
                book_origin,
                shift,
                ctrl,
                secondary,
            );
        }
        if response.dragged() {
            let delta = response.drag_delta();
            if let Some(pos) = response.interact_pointer_pos() {
                if let Some((x_mm, y_mm)) = self.book_mm(Some(pos), book_origin) {
                    if let Gesture::Rubber { x1, y1, .. } = &mut self.gesture {
                        *x1 = x_mm;
                        *y1 = y_mm;
                    }
                }
            }
            match &mut self.gesture {
                Gesture::Pan => {
                    let px = self.view.px_per_mm.max(1e-6);
                    self.view.origin_x_mm -= f64::from(delta.x) / px;
                    self.view.origin_y_mm -= f64::from(delta.y) / px;
                }
                Gesture::Audition => {
                    if let Some(x_mm) = self.x_mm_at(response.interact_pointer_pos(), book_origin) {
                        self.update_audition(x_mm);
                    }
                }
                Gesture::Rubber { .. } | Gesture::None => {}
            }
        }
        if response.drag_stopped() && matches!(self.gesture, Gesture::Rubber { .. }) {
            if self.tool == Tool::ZoomBox {
                let shift = ui.input(|input| input.modifiers.shift);
                if let Gesture::Rubber { shift: stored, .. } = &mut self.gesture {
                    *stored = shift;
                }
            }
            if matches!(
                self.tool,
                Tool::Select | Tool::SelectTime | Tool::SelectTracks
            ) {
                let (shift, ctrl) = ui.input(|input| (input.modifiers.shift, input.modifiers.ctrl));
                if let Gesture::Rubber {
                    shift: stored_shift,
                    ctrl: stored_ctrl,
                    ..
                } = &mut self.gesture
                {
                    *stored_shift = shift;
                    *stored_ctrl = ctrl;
                }
            }
            self.commit_rubber(view_w, view_h);
        } else if response.drag_stopped() && matches!(self.gesture, Gesture::Audition) {
            self.end_audition();
        } else if response.drag_stopped() {
            self.gesture = Gesture::None;
        }
        if self.tool == Tool::Punch {
            let pos = response.hover_pos().or(response.interact_pointer_pos());
            self.punch_hover = self.book_mm(pos, book_origin);
            if response.clicked() {
                self.apply_punch(false);
            } else if response.secondary_clicked() {
                self.apply_punch(true);
            } else if response.hovered() {
                self.refresh_punch_status();
            }
        } else {
            self.punch_hover = None;
            if response.clicked() {
                let shift = ui.input(|input| input.modifiers.shift);
                let ctrl = ui.input(|input| input.modifiers.ctrl);
                if self.tool == Tool::ZoomBox {
                    self.zoom_at_pointer(
                        response.interact_pointer_pos(),
                        book_origin,
                        shift,
                        view_w,
                        view_h,
                    );
                } else {
                    self.handle_click(response.interact_pointer_pos(), book_origin, shift, ctrl);
                }
            }
        }
        if self.tool == Tool::Create && !response.drag_stopped() {
            self.refresh_create_feedback(response, book_origin);
        }
    }

    fn begin_drag(
        &mut self,
        pos: Option<egui::Pos2>,
        origin: egui::Pos2,
        shift: bool,
        ctrl: bool,
        secondary: bool,
    ) {
        if self.tool == Tool::Punch {
            self.gesture = Gesture::None;
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.tool == Tool::Lua {
            self.gesture = Gesture::None;
            return;
        }
        let Some((x_mm, y_mm)) = self.book_mm(pos, origin) else {
            self.gesture = Gesture::Pan;
            return;
        };
        if matches!(
            self.tool,
            Tool::Create
                | Tool::Select
                | Tool::SelectTime
                | Tool::SelectTracks
                | Tool::Space
                | Tool::ScaleTimes
                | Tool::ZoomBox
        ) {
            self.gesture = Gesture::Rubber {
                x0: x_mm,
                y0: y_mm,
                x1: x_mm,
                y1: y_mm,
                secondary,
                shift,
                ctrl,
            };
            return;
        }
        self.gesture = Gesture::Pan;
    }

    fn handle_click(
        &mut self,
        pos: Option<egui::Pos2>,
        origin: egui::Pos2,
        shift: bool,
        ctrl: bool,
    ) {
        let Some((x_mm, y_mm)) = self.book_mm(pos, origin) else {
            return;
        };
        match self.hit(x_mm, y_mm) {
            Some(id) if ctrl => {
                self.selection.remove(&id);
            }
            Some(id) if shift => {
                if !self.selection.insert(id) {
                    self.selection.remove(&id);
                }
            }
            Some(id) => {
                self.clear_selection();
                self.selection.insert(id);
            }
            None if !shift && !ctrl => self.clear_selection(),
            None => {}
        }
    }

    fn book_mm(&self, pos: Option<egui::Pos2>, origin: egui::Pos2) -> Option<(f64, f64)> {
        let pos = pos?;
        let local = pos - origin;
        if local.y < 0.0 {
            return None;
        }
        Some(
            self.view
                .screen_to_mm(f64::from(local.x), f64::from(local.y)),
        )
    }

    fn hit(&self, x_mm: f64, y_mm: f64) -> Option<HoleId> {
        let book = self.host.active_book()?;
        let holes = book.holes();
        hit_hole(book.scale(), &holes, x_mm, y_mm)
    }

    fn commit_rubber(&mut self, view_w_px: f64, view_h_px: f64) {
        let Gesture::Rubber {
            x0,
            y0,
            x1,
            y1,
            secondary,
            shift,
            ctrl,
        } = std::mem::replace(&mut self.gesture, Gesture::None)
        else {
            return;
        };
        match self.tool {
            Tool::Create => self.commit_create(x0, y0, x1, secondary),
            Tool::Select => self.commit_select(x0, y0, x1, y1, shift, ctrl),
            Tool::SelectTime => self.commit_select_time(x0, x1, shift, ctrl),
            Tool::SelectTracks => self.commit_select_tracks(y0, y1, shift, ctrl),
            Tool::Space => self.commit_space(x0, x1),
            Tool::ScaleTimes => self.commit_scale(x0, x1),
            Tool::ZoomBox => self.apply_zoom_box((x0, y0, x1, y1), shift, (view_w_px, view_h_px)),
            Tool::Pan | Tool::Punch | Tool::PlayAtTime => {}
            #[cfg(not(target_arch = "wasm32"))]
            Tool::Lua => {}
        }
    }

    fn zoom_at_pointer(
        &mut self,
        pos: Option<egui::Pos2>,
        origin: egui::Pos2,
        shift: bool,
        view_w_px: f64,
        view_h_px: f64,
    ) {
        let Some((x_mm, y_mm)) = self.book_mm(pos, origin) else {
            return;
        };
        self.apply_zoom_box((x_mm, y_mm, x_mm, y_mm), shift, (view_w_px, view_h_px));
    }

    fn apply_zoom_box(
        &mut self,
        corners_mm: (f64, f64, f64, f64),
        zoom_out: bool,
        view_px: (f64, f64),
    ) {
        zoom_box(&mut self.view, corners_mm, view_px, zoom_out);
        self.status = if zoom_out {
            crate::i18n::t().zoomed_out.into()
        } else {
            crate::i18n::t().zoomed_in.into()
        };
    }

    fn pointer_audition(&mut self, ui: &egui::Ui, response: &egui::Response, origin: egui::Pos2) {
        let (pressed, down) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
            )
        });
        if pressed && response.hovered() {
            self.try_begin_audition(Self::pointer_pos(ui, response), origin);
        }
        if matches!(self.gesture, Gesture::Audition) && down {
            if let Some(x_mm) = self.x_mm_at(Self::pointer_pos(ui, response), origin) {
                self.update_audition(x_mm);
            }
        }
        if matches!(self.gesture, Gesture::Audition) && !down {
            if let Some(x_mm) = self.x_mm_at(Self::pointer_pos(ui, response), origin) {
                self.update_audition(x_mm);
            }
            self.end_audition();
        }
    }

    fn try_begin_audition(&mut self, pos: Option<egui::Pos2>, origin: egui::Pos2) {
        if self.playing || self.preparing_fraction().is_some() {
            self.status = crate::i18n::t().stop_playback.into();
            return;
        }
        let Some((x_mm, y_mm)) = self.book_mm(pos, origin) else {
            return;
        };
        let on_track = self
            .host
            .active_book()
            .and_then(|book| track_at(book.scale(), y_mm))
            .is_some();
        if !on_track {
            return;
        }
        if let InstrumentNote::Problem(msg) = self.ensure_book_instrument() {
            self.status = msg;
        }
        self.preview_end_us = None;
        self.gesture = Gesture::Audition;
        self.update_audition(x_mm);
    }

    fn update_audition(&mut self, x_mm: f64) {
        let prepared = {
            let Some(book) = self.host.active_book() else {
                return;
            };
            let time = TimeUs(book.scale().mm_to_time(Mm(x_mm)).0.max(0));
            let holes = holes_at_time(book, time);
            let notes = notes_at(book, time);
            (time, holes, notes)
        };
        self.playhead_us = prepared.0 .0;
        self.audition_holes.clear();
        self.audition_holes.extend(prepared.1);
        if let Err(err) = self.player.audition(&prepared.2, self.soundfont.as_deref()) {
            self.status = format!("Could not play at time: {err}");
            self.gesture = Gesture::None;
            self.audition_holes.clear();
        }
    }

    fn end_audition(&mut self) {
        if !matches!(self.gesture, Gesture::Audition) {
            return;
        }
        self.gesture = Gesture::None;
        self.audition_holes.clear();
        if !self.playing {
            self.player.stop();
        }
    }

    fn pointer_pos(ui: &egui::Ui, response: &egui::Response) -> Option<egui::Pos2> {
        ui.input(|input| input.pointer.interact_pos())
            .or(response.hover_pos())
    }

    fn x_mm_at(&self, pos: Option<egui::Pos2>, origin: egui::Pos2) -> Option<f64> {
        let pos = pos?;
        let local = pos - origin;
        let (x_mm, _) = self
            .view
            .screen_to_mm(f64::from(local.x), f64::from(local.y.max(0.0)));
        Some(x_mm)
    }

    fn commit_create(&mut self, x0: f64, y0: f64, x1: f64, cut: bool) {
        let horizontal = (x1 - x0).abs() * self.view.px_per_mm;
        if horizontal < 2.0 {
            self.status = crate::i18n::t().drag_two_pixels.into();
            return;
        }
        let planned = {
            let Some(book) = self.host.active_book() else {
                self.status = crate::i18n::t().open_book_first.into();
                return;
            };
            let scale = book.scale();
            let Some(span) = track_span(scale, x0, y0, x1, !cut) else {
                self.status = crate::i18n::t().drag_on_track.into();
                return;
            };
            if span.w_mm <= 0.0 {
                self.status = crate::i18n::t().drag_two_pixels.into();
                return;
            }
            let start = scale.mm_to_time(Mm(span.x_mm));
            let length = TimeUs(scale.mm_to_time(Mm(span.w_mm)).0.max(1));
            (span.track, start, length)
        };
        let text = crate::i18n::t();
        if cut {
            self.commit_book_edit(text.cut_span, text.nothing_to_cut, |book| {
                cut_span(book, planned.0, planned.1, planned.2).map_err(|err| err.to_string())
            });
        } else {
            self.commit_book_edit(text.added_hole, text.no_hole_added, |book| {
                add_merged(book, Hole::new(planned.0, planned.1, planned.2))
                    .map_err(|err| err.to_string())
            });
        }
    }

    fn nudge_punch(&mut self, steps: i32) {
        self.punch_mm = nudge_punch_mm(self.punch_mm, steps);
        self.status = crate::i18n::fill(
            crate::i18n::t().punch_width,
            &[("length", &format_mm(self.punch_mm))],
        );
    }

    fn apply_punch(&mut self, fill: bool) {
        let Some((x_mm, y_mm)) = self.punch_hover else {
            self.status = crate::i18n::t().drag_on_track.into();
            return;
        };
        let planned = {
            let Some(book) = self.host.active_book() else {
                self.status = crate::i18n::t().open_book_first.into();
                return;
            };
            let scale = book.scale();
            let Some(ghost) = punch_ghost(scale, x_mm, y_mm, self.punch_mm) else {
                self.status = crate::i18n::t().drag_on_track.into();
                return;
            };
            let start = scale.mm_to_time(Mm(ghost.x_mm));
            let length = TimeUs(scale.mm_to_time(Mm(ghost.w_mm)).0.max(1));
            (ghost.track, start, length)
        };
        let text = crate::i18n::t();
        if fill {
            self.commit_book_edit(text.fulfilled_craft, text.nothing_to_close, |book| {
                cut_span(book, planned.0, planned.1, planned.2).map_err(|err| err.to_string())
            });
        } else {
            self.commit_book_edit(text.punched_hole, text.no_hole_added, |book| {
                add_merged(book, Hole::new(planned.0, planned.1, planned.2))
                    .map_err(|err| err.to_string())
            });
        }
    }

    fn refresh_punch_status(&mut self) {
        let Some((x_mm, y_mm)) = self.punch_hover else {
            return;
        };
        let next = {
            let Some(book) = self.host.active_book() else {
                return;
            };
            let scale = book.scale();
            match punch_ghost(scale, x_mm, y_mm, self.punch_mm) {
                None => Some(crate::i18n::t().drag_on_track.to_string()),
                Some(ghost) => scale.tracks().get(ghost.track.0 as usize).map(|def| {
                    crate::i18n::fill(
                        crate::i18n::t().punch_hover,
                        &[
                            ("index", &ghost.track.0.to_string()),
                            ("definition", &track_definition(def)),
                            ("length", &format_mm(ghost.w_mm)),
                        ],
                    )
                }),
            }
        };
        if let Some(next) = next {
            self.status = next;
        }
    }

    fn refresh_create_feedback(&mut self, response: &egui::Response, origin: egui::Pos2) {
        let Some(next) = self.create_status(response, origin) else {
            return;
        };
        self.status = next;
    }

    fn create_status(&self, response: &egui::Response, origin: egui::Pos2) -> Option<String> {
        let book = self.host.active_book()?;
        let scale = book.scale();
        let text = crate::i18n::t();
        if let Gesture::Rubber {
            x0,
            y0,
            x1,
            secondary,
            ..
        } = self.gesture
        {
            let Some(span) = track_span(scale, x0, y0, x1, !secondary) else {
                return Some(text.drag_on_track.into());
            };
            return Some(create_feedback(scale, &span, secondary));
        }
        if !response.hovered() {
            return None;
        }
        let (_, y_mm) = self.book_mm(response.hover_pos(), origin)?;
        let Some(index) = track_at(scale, y_mm) else {
            return Some(text.drag_on_track.into());
        };
        let def = scale.tracks().get(index.0 as usize)?;
        Some(crate::i18n::fill(
            text.create_track,
            &[
                ("index", &index.0.to_string()),
                ("definition", &track_definition(def)),
            ],
        ))
    }

    fn commit_select(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, shift: bool, ctrl: bool) {
        let Some(book) = self.host.active_book() else {
            return;
        };
        let scale = book.scale();
        let left = x0.min(x1);
        let right = x0.max(x1);
        let top = y0.min(y1);
        let bottom = y0.max(y1);
        let mut picked = Vec::new();
        for (id, hole) in book.holes() {
            let rect = hole_rect_mm(scale, &hole);
            let hx1 = rect.x_mm;
            let hx2 = rect.x_mm + rect.w_mm;
            let hy1 = rect.y_mm;
            let hy2 = rect.y_mm + rect.h_mm;
            let overlaps = hx1 <= right && hx2 >= left && hy1 <= bottom && hy2 >= top;
            if overlaps {
                picked.push(id);
            }
        }
        let drag = agent_selection::Drag::new(scale, Some((x0, x1)), Some((y0, y1)));
        self.apply_drag(drag, picked, shift, ctrl);
    }

    fn commit_select_time(&mut self, x0: f64, x1: f64, shift: bool, ctrl: bool) {
        let Some(book) = self.host.active_book() else {
            return;
        };
        let picked = holes_in_time_span(book, x0, x1);
        let drag = agent_selection::Drag::new(book.scale(), Some((x0, x1)), None);
        self.apply_drag(drag, picked, shift, ctrl);
    }

    fn commit_select_tracks(&mut self, y0: f64, y1: f64, shift: bool, ctrl: bool) {
        let Some(book) = self.host.active_book() else {
            return;
        };
        let picked = holes_on_track_span(book, y0, y1);
        let drag = agent_selection::Drag::new(book.scale(), None, Some((y0, y1)));
        self.apply_drag(drag, picked, shift, ctrl);
    }

    fn apply_picked(&mut self, picked: Vec<HoleId>, shift: bool, ctrl: bool) {
        if ctrl {
            for id in picked {
                self.selection.remove(&id);
            }
        } else {
            if !shift {
                self.clear_selection();
            }
            self.selection.extend(picked);
        }
        self.status = crate::i18n::fill(
            crate::i18n::t().selected_holes_sentence,
            &[("n", &self.selection.len().to_string())],
        );
    }

    fn commit_space(&mut self, x0: f64, x1: f64) {
        let Some(book) = self.host.active_book() else {
            self.status = crate::i18n::t().open_book_first.into();
            return;
        };
        let from = book.scale().mm_to_time(Mm(x0));
        let delta_us = book.scale().mm_to_time(Mm(x1)).0 - from.0;
        let _ = book;
        self.commit_book_edit("Shifted the book.", "No hole moved.", |book| {
            shift_holes_from(book, from, delta_us).map_err(|err| err.to_string())
        });
    }

    fn commit_scale(&mut self, x0: f64, x1: f64) {
        let factor = if x0.abs() < 1e-6 {
            1.0
        } else {
            (x1 / x0).abs()
        };
        self.commit_book_edit("Scaled hole times.", "Times were unchanged.", |book| {
            scale_hole_times(book, factor).map_err(|err| err.to_string())
        });
    }

    fn commit_book_edit(
        &mut self,
        success: &str,
        empty: &str,
        op: impl FnOnce(&mut aprint_kernel::Book) -> Result<Edit, String>,
    ) {
        let staged = {
            let Some(book) = self.host.active_book_mut() else {
                self.status = crate::i18n::t().open_book_first.into();
                return;
            };
            match op(book) {
                Ok(edit) => match edit.revert(book) {
                    Ok(()) if edit_changes_holes(&edit) => Ok(Some(edit)),
                    Ok(()) => Ok(None),
                    Err(err) => Err(err.to_string()),
                },
                Err(err) => Err(err),
            }
        };
        match staged {
            Ok(Some(edit)) => {
                self.apply_edit(edit, success);
            }
            Ok(None) => self.status = empty.into(),
            Err(err) => self.status = err,
        }
    }

    fn import_midi_dialog(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        self.file_dialog = true;
        #[cfg(target_arch = "wasm32")]
        {
            let _ = frame;
            crate::files::begin_import_midi(ctx, self.files.sender());
        }
        #[cfg(not(target_arch = "wasm32"))]
        crate::files::begin_import_midi(ctx, frame, self.files.sender());
    }

    fn paint_book(
        &self,
        painter: &egui::Painter,
        origin: egui::Pos2,
        size: egui::Vec2,
    ) -> PaintLoad {
        let book_rect = egui::Rect::from_min_size(origin, size);
        let painter = painter.with_clip_rect(book_rect);
        #[cfg(not(target_arch = "wasm32"))]
        let strip_tiles = self
            .strip
            .as_ref()
            .filter(|strip| self.host.active_path() == Some(strip.book_path.as_path()))
            .map(|strip| strip.tile_count);
        #[cfg(target_arch = "wasm32")]
        let strip_tiles: Option<u32> = None;
        let Some(book) = self.host.active_book() else {
            return PaintLoad::default();
        };
        let scale = book.scale();
        let mut shapes = 0u32;
        let mut length_mm = scale.time_to_mm(book.length_us()).0;
        if length_mm < 1.0 {
            length_mm = 100.0;
        }
        let width_mm = scale.width().0;
        if let Some(tiles) = strip_tiles {
            let strip_mm = f64::from(tiles) * width_mm;
            if strip_mm > length_mm {
                length_mm = strip_mm;
            }
        }
        let ppp = painter.pixels_per_point();
        stroke_rect(
            &painter,
            snap_rect(
                screen_rect(&self.view, origin, 0.0, 0.0, length_mm, width_mm),
                ppp,
            ),
            PAPER,
            egui::Stroke::new(1.0_f32, PAPER_EDGE),
        );
        shapes = shapes.saturating_add(2);
        let (x0, y0) = self.view.screen_to_mm(0.0, 0.0);
        let (x1, y1) = self.view.screen_to_mm(f64::from(size.x), f64::from(size.y));
        #[cfg(not(target_arch = "wasm32"))]
        if strip_tiles.is_some() {
            if let Some(strip) = &self.strip {
                shapes = shapes
                    .saturating_add(strip.paint(&painter, self.view, origin, width_mm, x0, x1));
            }
        }
        // The lane is the perforation, not the pitch. Card stays visible between
        // lanes, so tracks in one pipe stop do not merge into a single field.
        for (index, track) in scale.tracks().iter().enumerate() {
            if !track_overlaps_view(scale, index, y0, y1) {
                continue;
            }
            let Ok(index_u16) = u16::try_from(index) else {
                continue;
            };
            let axis = scale.track_axis(TrackIndex(index_u16)).0;
            let track_w = scale.track_width().0;
            let lane = punch_rect(
                &self.view,
                origin,
                (0.0, axis - track_w / 2.0, length_mm, track_w),
                scale.intertrack().0,
                ppp,
            );
            painter.rect_filled(lane, 0.0, track_lane_color(track));
            shapes = shapes.saturating_add(1);
            if lane.height() >= LANE_RULE_MIN_PX {
                painter.rect_filled(axis_rule(lane, ppp), 0.0, LANE_RULE);
                shapes = shapes.saturating_add(1);
            }
            if index > 0
                && pipe_stop_name(&scale.tracks()[index - 1]) != pipe_stop_name(track)
                && track_overlaps_view(scale, index - 1, y0, y1)
            {
                let prev_axis = scale.track_axis(TrackIndex(index_u16 - 1)).0;
                let mid = (prev_axis + axis) * 0.5;
                painter.rect_filled(
                    section_rule(&self.view, origin, mid, length_mm, ppp),
                    0.0,
                    GROUP_RULE,
                );
                shapes = shapes.saturating_add(1);
            }
        }
        let ids = visible_ids(book, x0, x1, y0, y1);
        let holes_drawn = as_count(ids.len());
        let mut mesh = egui::Mesh::default();
        // A selected hole may add a rim rect in the same mesh. That stays one shape.
        let rects = if self.selection.is_empty() && self.audition_holes.is_empty() {
            1
        } else {
            2
        };
        mesh.vertices
            .reserve(ids.len().saturating_mul(rects).saturating_mul(4));
        mesh.indices
            .reserve(ids.len().saturating_mul(rects).saturating_mul(6));
        let mut stroked = 0u32;
        for id in ids {
            let Some(hole) = book.hole(id).copied() else {
                continue;
            };
            let rect_mm = hole_rect_mm(scale, &hole);
            let (_, _, w, h) = hole_screen_rect(scale, &hole, self.view);
            let selected = if matches!(self.gesture, Gesture::Audition) {
                self.audition_holes.contains(&id)
            } else {
                self.selection.contains(&id)
            };
            let screen = punch_rect(
                &self.view,
                origin,
                (rect_mm.x_mm, rect_mm.y_mm, rect_mm.w_mm, rect_mm.h_mm),
                scale.intertrack().0,
                ppp,
            );
            let base = hole_fill(self.color_by_pitch, self.color_by_stop, scale, &hole);
            add_hole_fill(&mut mesh, screen, selected, base);
            // The fill mesh is submitted after this loop and covers a stroke
            // drawn here. Selection lives in the mesh. Unselected holes keep
            // their edge stroke.
            if !selected && hole_stroke_visible(w, h) {
                painter.rect_stroke(
                    screen,
                    0.0,
                    egui::Stroke::new(1.0_f32, HOLE_EDGE),
                    egui::StrokeKind::Inside,
                );
                stroked = stroked.saturating_add(1);
            }
        }
        if !mesh.is_empty() {
            painter.add(egui::Shape::mesh(mesh));
            shapes = shapes.saturating_add(1);
        }
        shapes = shapes.saturating_add(stroked);
        shapes = shapes.saturating_add(self.draw_reference_edge(
            &painter,
            origin,
            scale,
            (x0, x1, y0, y1),
            ppp,
        ));
        if self.tool == Tool::Punch {
            if let Some((x_mm, y_mm)) = self.punch_hover {
                shapes = shapes.saturating_add(
                    self.paint_punch_ghost(&painter, origin, scale, x_mm, y_mm, ppp),
                );
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.tool == Tool::Lua {
            shapes = shapes.saturating_add(self.paint_lua_overlays(&painter, origin, scale, ppp));
        }
        if let Gesture::Rubber {
            x0,
            y0,
            x1,
            y1,
            secondary,
            ..
        } = self.gesture
        {
            if self.tool == Tool::Create {
                shapes = shapes.saturating_add(self.paint_create_preview(
                    &painter,
                    origin,
                    scale,
                    (x0, y0, x1),
                    secondary,
                    ppp,
                ));
            } else {
                let (rx, ry, rw, rh) = match self.tool {
                    Tool::SelectTime => (x0.min(x1), 0.0, (x1 - x0).abs(), width_mm),
                    Tool::SelectTracks => (0.0, y0.min(y1), length_mm, (y1 - y0).abs()),
                    _ => (x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs()),
                };
                let rect = screen_rect(&self.view, origin, rx, ry, rw, rh);
                painter.rect_stroke(
                    rect,
                    0.0,
                    egui::Stroke::new(1.0_f32, RUBBER),
                    egui::StrokeKind::Inside,
                );
                shapes = shapes.saturating_add(1);
            }
        }
        PaintLoad {
            holes_in_book: as_count(book.hole_count()),
            holes_drawn,
            shapes,
        }
    }

    /// Arrow and word on the reference edge, at the start of the strip.
    ///
    /// Five shapes when the start is on screen: the edge, the shaft, the two
    /// sides of the head, and the word. Nothing when the preference is off or
    /// the start is outside the view.
    fn draw_reference_edge(
        &self,
        painter: &egui::Painter,
        origin: egui::Pos2,
        scale: &Scale,
        bounds_mm: (f64, f64, f64, f64),
        pixels_per_point: f32,
    ) -> u32 {
        let (x0, x1, y0, y1) = bounds_mm;
        if !self.show_reference_edge {
            return 0;
        }
        let mark = reference_mark(scale);
        if !mark.overlaps(x0, x1, y0, y1) {
            return 0;
        }
        let point = |x_mm: f64, y_mm: f64| {
            let (x, y) = self.view.mm_to_screen(x_mm, y_mm);
            egui::pos2(
                snap_px(origin.x + x as f32, pixels_per_point),
                snap_px(origin.y + y as f32, pixels_per_point),
            )
        };
        let tip = point(mark.x_mm, mark.edge_y_mm);
        let inner = point(mark.x_mm, mark.inner_y_mm);
        let left = point(mark.x_mm - mark.head_mm, mark.inner_y_mm);
        let right = point(mark.x_mm + mark.head_mm, mark.inner_y_mm);
        let edge_end = point(mark.x_mm + mark.head_mm, mark.edge_y_mm);
        let stroke = egui::Stroke::new(1.5, REFERENCE_INK);
        painter.line_segment(
            [point(0.0, mark.edge_y_mm), edge_end],
            egui::Stroke::new(2.0, REFERENCE_INK),
        );
        painter.line_segment([tip, inner], stroke);
        painter.line_segment([tip, left], stroke);
        painter.line_segment([tip, right], stroke);
        let align = if mark.at_bottom {
            egui::Align2::LEFT_BOTTOM
        } else {
            egui::Align2::LEFT_TOP
        };
        painter.text(
            point(mark.x_mm + mark.head_mm + 1.5, mark.inner_y_mm),
            align,
            crate::i18n::t().reference_mark,
            egui::FontId::proportional(12.0),
            REFERENCE_INK,
        );
        5
    }

    fn paint_create_preview(
        &self,
        painter: &egui::Painter,
        origin: egui::Pos2,
        scale: &Scale,
        stroke_mm: (f64, f64, f64),
        cut: bool,
        pixels_per_point: f32,
    ) -> u32 {
        let (x0, y0, x1) = stroke_mm;
        let Some(span) = track_span(scale, x0, y0, x1, !cut) else {
            return 0;
        };
        let rect = punch_rect(
            &self.view,
            origin,
            (span.x_mm, span.y_mm, span.w_mm, span.h_mm),
            scale.intertrack().0,
            pixels_per_point,
        );
        painter.rect_filled(rect, 0.0, create_fill());
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0_f32, RUBBER),
            egui::StrokeKind::Inside,
        );
        if self.status.is_empty() {
            return 2;
        }
        let (pos, align) = if rect.min.y > origin.y + 16.0 {
            (
                rect.left_top() + egui::vec2(2.0, -2.0),
                egui::Align2::LEFT_BOTTOM,
            )
        } else {
            (
                rect.left_bottom() + egui::vec2(2.0, 2.0),
                egui::Align2::LEFT_TOP,
            )
        };
        painter.text(
            pos,
            align,
            &self.status,
            egui::FontId::proportional(12.0),
            RULER_INK,
        );
        3
    }

    fn paint_punch_ghost(
        &self,
        painter: &egui::Painter,
        origin: egui::Pos2,
        scale: &Scale,
        x_mm: f64,
        y_mm: f64,
        pixels_per_point: f32,
    ) -> u32 {
        let Some(ghost) = punch_ghost(scale, x_mm, y_mm, self.punch_mm) else {
            return 0;
        };
        let rect = punch_rect(
            &self.view,
            origin,
            (ghost.x_mm, ghost.y_mm, ghost.w_mm, ghost.h_mm),
            scale.intertrack().0,
            pixels_per_point,
        );
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.5_f32, RUBBER),
            egui::StrokeKind::Inside,
        );
        1
    }

    fn draw_ruler(&self, painter: &egui::Painter, rect: egui::Rect) -> u32 {
        let Some(book) = self.host.active_book() else {
            return 0;
        };
        let scale = book.scale();
        let ruler =
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.min.y + RULER_H));
        painter.rect_filled(ruler, 0.0, RULER_FILL);
        let baseline =
            egui::Rect::from_min_max(egui::pos2(ruler.min.x, ruler.max.y - 1.0), ruler.max);
        painter.rect_filled(baseline, 0.0, RULER_EDGE);
        let mut shapes = 2u32;
        let book_origin = rect.min + egui::vec2(0.0, RULER_H);
        let (left_mm, _) = self.view.screen_to_mm(0.0, 0.0);
        let (right_mm, _) = self.view.screen_to_mm(f64::from(rect.width()), 0.0);
        let step = ruler_step_us(self.view.px_per_mm, scale.speed_mm_s()).max(1);
        let t_left = scale.mm_to_time(Mm(left_mm.min(right_mm))).0;
        let t_right = scale.mm_to_time(Mm(left_mm.max(right_mm))).0;
        let mut t = t_left.div_euclid(step) * step;
        let font = egui::FontId::proportional(11.0);
        let color = RULER_INK;
        while t <= t_right {
            let mm = scale.time_to_mm(TimeUs(t)).0;
            let (x, _) = self.view.mm_to_screen(mm, 0.0);
            let x = book_origin.x + x as f32;
            if x >= ruler.min.x - 40.0 && x <= ruler.max.x {
                painter.line_segment(
                    [egui::pos2(x, ruler.max.y - 8.0), egui::pos2(x, ruler.max.y)],
                    egui::Stroke::new(1.0_f32, color),
                );
                painter.text(
                    egui::pos2(x + 2.0, ruler.min.y + 2.0),
                    egui::Align2::LEFT_TOP,
                    format_minutes_seconds(t),
                    font.clone(),
                    color,
                );
                shapes = shapes.saturating_add(2);
            }
            let next = t.saturating_add(step);
            if next <= t {
                break;
            }
            t = next;
        }
        shapes
    }

    fn draw_playhead(&self, painter: &egui::Painter, origin: egui::Pos2, size: egui::Vec2) -> u32 {
        let Some(book) = self.host.active_book() else {
            return 0;
        };
        let book_rect = egui::Rect::from_min_size(origin, size);
        let painter = painter.with_clip_rect(book_rect);
        let x_mm = book.scale().time_to_mm(TimeUs(self.shown_us())).0;
        let (x, _) = self.view.mm_to_screen(x_mm, 0.0);
        let x = snap_px(origin.x + x as f32, painter.pixels_per_point());
        painter.line_segment(
            [egui::pos2(x, origin.y), egui::pos2(x, origin.y + size.y)],
            egui::Stroke::new(1.5_f32, PLAYHEAD),
        );
        1
    }
}

impl eframe::App for StudioApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.frame_us = frame_us_from_cpu(frame.info().cpu_usage);
        let ctx = ui.ctx().clone();
        self.poll_files();
        #[cfg(not(target_arch = "wasm32"))]
        self.arm_agent_wake(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.poll_agent(&ctx);
        self.accept_drops(&ctx);
        self.refresh_title(&ctx);
        egui::Panel::top("menu")
            .frame(chrome_frame(ui))
            .show(ui, |ui| self.menus(ui));
        #[cfg(target_arch = "wasm32")]
        egui::Panel::top("web-limited")
            .frame(chrome_frame(ui))
            .show(ui, |ui| Self::web_limited_notice(ui));
        if let Some(guide) = self.guide.clone() {
            egui::Panel::top("guide").show(ui, |ui| {
                ui.label(crate::i18n::fill(
                    crate::i18n::t().guide_banner,
                    &[("name", &guide)],
                ));
            });
        }
        egui::Panel::top("tools")
            .frame(chrome_frame(ui))
            .show(ui, |ui| self.toolbar(ui));
        egui::Panel::top("transport")
            .frame(chrome_frame(ui))
            .show(ui, |ui| self.transport(ui));
        if self.host.document_count() > 0 {
            let mut panel_frame = egui::Frame::side_top_panel(ui.style());
            panel_frame.inner_margin.bottom = 0;
            egui::Panel::top("books")
                .show_separator_line(false)
                .frame(panel_frame)
                .show(ui, |ui| self.book_tabs(ui));
        }
        egui::Panel::bottom("status")
            .frame(chrome_frame(ui))
            .show(ui, |ui| {
                #[cfg(not(target_arch = "wasm32"))]
                let fraction = self.export_fraction();
                #[cfg(target_arch = "wasm32")]
                let fraction: Option<f32> = None;
                let Some(fraction) = fraction else {
                    ui.label(crate::theme::status_text(&self.status));
                    return;
                };
                let text = crate::i18n::t();
                let status = self.status.clone();
                ui.horizontal(|ui| {
                    ui.label(crate::theme::status_text(&status));
                    let percent = (fraction * 100.0).round().clamp(0.0, 100.0) as u32;
                    let label =
                        crate::i18n::fill(text.export_percent, &[("n", &percent.to_string())]);
                    editor_ui::progress_bar(ui, fraction, &label);
                    ui.label(label);
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        let cancel = ui.add_enabled(
                            !self.export_stopping,
                            egui::Button::new(text.export_cancel),
                        );
                        let cancel = if self.export_stopping {
                            cancel.on_disabled_hover_text(text.export_cancel_pending)
                        } else {
                            cancel.on_hover_text(text.export_cancel_hover)
                        };
                        if cancel.clicked() {
                            if let Some(flag) = &self.export_cancel {
                                flag.store(true, Ordering::Relaxed);
                            }
                            self.export_stopping = true;
                            self.status = text.export_cancelling.into();
                        }
                    }
                });
            });
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.assistant_desk.poll();
            let selection = if self.assistant_desk.is_open() {
                self.selection_line()
            } else {
                None
            };
            self.assistant_desk.set_selection(selection);
            if self.assistant_desk.docked_visible() {
                egui::Panel::bottom("assistant")
                    .resizable(true)
                    .default_size(280.0)
                    .min_size(220.0)
                    .frame(chrome_frame(ui))
                    .show(ui, |ui| {
                        self.assistant_desk.show_docked(ui, self.local_mcp.clone());
                    });
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.script_window(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.lua_tools_window(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.assistant_desk
                .show_window(&ctx, self.local_mcp.clone());
            if self.assistant_desk.take_open_preferences() {
                self.open_preferences_page(PreferencesPage::Assistant);
            }
        }
        egui::Panel::right("side")
            .resizable(true)
            .min_size(260.0)
            .default_size(320.0)
            .frame(chrome_frame(ui))
            .show(ui, |ui| self.side_panel(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).fill(crate::theme::WORKSPACE))
            .show(ui, |ui| self.book_and_score(ui));
        self.transpose_window(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.movie_window(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.pdf_window(&ctx);
        self.new_book_window(&ctx);
        self.midi_import_window(&ctx);
        self.preferences_window(&ctx);
        self.close_book_window(&ctx);
        self.instrument_editor_window(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.model_editor_windows(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.recognition_window(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.capture_window(&ctx);
        self.shortcuts(&ctx);
        self.run_pending(&ctx, frame);
        self.poll_files();
        self.sync_playback(&ctx);
        #[cfg(target_arch = "wasm32")]
        self.poll_web_library();
        #[cfg(target_arch = "wasm32")]
        self.poll_web_book();
        #[cfg(not(target_arch = "wasm32"))]
        if self.export_progress.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if self.splash.show(ui) {
            ctx.request_repaint();
        }
    }
}

impl StudioApp {
    /// Fraction of the current WAV, Ogg, or movie export, from 0 to 1.
    #[cfg(not(target_arch = "wasm32"))]
    fn export_fraction(&self) -> Option<f32> {
        self.export_progress
            .as_ref()
            .map(|slot| (slot.load(Ordering::Relaxed) as f32 / 1000.0).clamp(0.0, 1.0))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn clear_export(&mut self) {
        self.export_progress = None;
        self.export_cancel = None;
        self.export_stopping = false;
    }

    fn poll_files(&mut self) {
        while let Some(msg) = self.files.try_recv() {
            if msg.closes_chooser() {
                self.file_dialog = false;
            }
            match msg {
                crate::files::Msg::BookBytes {
                    name, bytes, path, ..
                } => {
                    let label = if name.is_empty() {
                        "book".to_string()
                    } else {
                        name.clone()
                    };
                    let path = path.or_else(|| {
                        if name.is_empty() {
                            None
                        } else {
                            Some(PathBuf::from(name))
                        }
                    });
                    self.open_book_bytes(&label, &bytes, path);
                }
                #[cfg(not(target_arch = "wasm32"))]
                crate::files::Msg::BookReady {
                    name, book, path, ..
                } => self.adopt_opened_book(&name, *book, path),
                crate::files::Msg::Midi { name, bytes, .. } => {
                    self.accept_midi_file(name, bytes);
                }
                crate::files::Msg::Saved {
                    name,
                    path,
                    as_2010,
                    ..
                } => {
                    if let Some(path) = path {
                        self.host.set_active_path(Some(path));
                    } else if !name.is_empty() {
                        self.host.set_active_path(Some(PathBuf::from(&name)));
                    }
                    self.host.mark_saved();
                    self.status = if as_2010 {
                        crate::i18n::fill(crate::i18n::t().saved_2010, &[("path", &name)])
                    } else {
                        crate::i18n::fill(crate::i18n::t().saved_path, &[("path", &name)])
                    };
                    self.finish_close_after_save();
                }
                #[cfg(not(target_arch = "wasm32"))]
                crate::files::Msg::SaveTo { path, as_2010 } => {
                    let _ = self.write_book_file(path, as_2010);
                }
                #[cfg(not(target_arch = "wasm32"))]
                crate::files::Msg::Exporting { progress, cancel } => {
                    self.export_progress = progress;
                    self.export_cancel = cancel;
                    self.export_stopping = false;
                    self.status = crate::i18n::t().exporting.into();
                }
                #[cfg(not(target_arch = "wasm32"))]
                crate::files::Msg::Exported { name } => {
                    self.clear_export();
                    self.status =
                        crate::i18n::fill(crate::i18n::t().exported_path, &[("path", &name)]);
                }
                #[cfg(not(target_arch = "wasm32"))]
                crate::files::Msg::Cancelled => {
                    self.clear_export();
                    self.status = crate::i18n::t().export_cancelled.into();
                }
                #[cfg(not(target_arch = "wasm32"))]
                crate::files::Msg::Folder(path) => self.open_library(&path),
                crate::files::Msg::Failed { message, .. } => {
                    #[cfg(not(target_arch = "wasm32"))]
                    self.clear_export();
                    self.status = message;
                }
                crate::files::Msg::Dismissed => {}
            }
        }
    }

    fn accept_drops(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|input| input.raw.dropped_files.clone());
        for file in dropped {
            #[cfg(not(target_arch = "wasm32"))]
            self.queue_book(ctx, file.path().to_path_buf());
            #[cfg(target_arch = "wasm32")]
            {
                let name = file
                    .path()
                    .file_name()
                    .and_then(|part| part.to_str())
                    .filter(|name| !name.is_empty())
                    .unwrap_or("book")
                    .to_owned();
                let Some(web_file) = file.web_file().cloned() else {
                    continue;
                };
                crate::files::begin_dropped_book(ctx, self.files.sender(), name, web_file);
            }
        }
    }
}

/// Wheel movement this frame, in points, before egui smooths it across later frames.
fn wheel_points(ui: &egui::Ui) -> f32 {
    let line_scroll = ui.ctx().options(|opt| opt.input_options.line_scroll_speed);
    ui.input(|input| {
        let page = input.content_rect().height();
        input.raw.events.iter().fold(0.0, |sum, event| {
            let egui::Event::MouseWheel {
                unit, delta, phase, ..
            } = event
            else {
                return sum;
            };
            if !matches!(phase, egui::TouchPhase::Move) {
                return sum;
            }
            let points = match unit {
                egui::MouseWheelUnit::Point => delta.y,
                egui::MouseWheelUnit::Line => line_scroll * delta.y,
                egui::MouseWheelUnit::Page => page * delta.y,
            };
            sum + points
        })
    })
}

struct BookSummary {
    scale: String,
    speed: String,
    length: String,
    holes: String,
}

struct SelectedHole {
    index: String,
    definition: String,
    length_mm: String,
}

/// Findings kept until the open book or its edit stamp changes.
struct IssueCache {
    index: usize,
    stamp: u64,
    holes: usize,
    issues: Vec<Issue>,
    overlaps: usize,
}

/// Height of the issue list. The side panel scrolls past it to the book facts.
const ISSUE_LIST_HEIGHT: f32 = 280.0;

/// One finding: its name, two lines of help, and the action row.
fn issue_row_height(ui: &egui::Ui) -> f32 {
    let button = ui.spacing().interact_size.y;
    let help = ui.text_style_height(&egui::TextStyle::Small) * 2.0;
    button + help + button
}

/// A book-panel section. The title stays visible; the hint and the body fold.
fn folding_section(
    ui: &mut egui::Ui,
    id: &str,
    title: &str,
    hint: &str,
    body: impl FnOnce(&mut egui::Ui),
) {
    editor_ui::fill_frame(ui, |ui| {
        egui::CollapsingHeader::new(crate::theme::sidebar_heading(title))
            .id_salt(id)
            .default_open(true)
            .show(ui, |ui| {
                if !hint.is_empty() {
                    editor_ui::hint_line(ui, hint);
                }
                ui.add_space(f32::from(crate::theme::SPACE_SM));
                body(ui);
            });
    });
}

fn chrome_frame(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::side_top_panel(ui.style()).fill(crate::theme::WINDOW)
}

fn fact_line(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = f32::from(crate::theme::SPACE_XS);
        ui.label(egui::RichText::new(label).strong());
        ui.label(value);
    });
}

fn brief_line(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = f32::from(crate::theme::SPACE_XS);
        ui.label(label);
        ui.add(egui::TextEdit::singleline(value).desired_width(ui.available_width()));
    });
}

fn issue_name(issue: &Issue) -> &'static str {
    let text = crate::i18n::t();
    match issue.kind {
        IssueKind::HoleTooSmall => text.issue_hole_short,
        IssueKind::InterleaveTooShort => text.issue_gap_short,
        IssueKind::OverlappingHole => text.issue_overlap,
    }
}

fn issue_help(issue: &Issue) -> &'static str {
    let text = crate::i18n::t();
    match issue.kind {
        IssueKind::HoleTooSmall => text.issue_hole_help,
        IssueKind::InterleaveTooShort => text.issue_gap_help,
        IssueKind::OverlappingHole => text.issue_overlap_help,
    }
}

fn issue_fix_label(issue: &Issue) -> Option<&'static str> {
    let text = crate::i18n::t();
    match issue.kind {
        IssueKind::OverlappingHole => Some(text.issue_reduce),
        IssueKind::HoleTooSmall => Some(text.issue_lengthen),
        IssueKind::InterleaveTooShort => Some(text.issue_widen_gap),
    }
}

fn leftover_line(note: &aprint_formats::UnmatchedNote) -> String {
    let text = crate::i18n::t();
    let reason = match note.kind {
        aprint_formats::MissKind::OutsideMidi => text.midi_miss_outside,
        aprint_formats::MissKind::Percussion => text.midi_miss_percussion,
        aprint_formats::MissKind::OutOfRange => text.midi_miss_range,
        aprint_formats::MissKind::NotOnScale => text.midi_miss_scale,
    };
    crate::i18n::fill(
        text.leftover_line,
        &[
            ("note", &editor_ui::note_text(note.midi)),
            ("time", &format_minutes_seconds(note.start.0)),
            ("reason", reason),
        ],
    )
}

/// Ivory card. The gap between perforation lanes stays this color.
const PAPER: egui::Color32 = egui::Color32::from_rgb(250, 244, 230);
const PAPER_EDGE: egui::Color32 = egui::Color32::from_rgb(120, 110, 90);
const LANE_NOTE: egui::Color32 = egui::Color32::from_rgb(236, 230, 218);
const LANE_PERCUSSION: egui::Color32 = egui::Color32::from_rgb(228, 220, 206);
const LANE_REGISTER: egui::Color32 = egui::Color32::from_rgb(220, 226, 230);
const LANE_SILENT: egui::Color32 = egui::Color32::from_rgb(244, 240, 232);
/// Pencil rule on the track axis. The punches stay darker than this line.
const LANE_RULE: egui::Color32 = egui::Color32::from_rgb(154, 142, 122);
/// Drawn only when the lane is tall enough that the rule does not fill it.
const LANE_RULE_MIN_PX: f32 = 3.0;
const GROUP_RULE: egui::Color32 = egui::Color32::from_rgb(96, 86, 72);
const HOLE_INK: egui::Color32 = egui::Color32::from_rgb(28, 28, 28);
const HOLE_EDGE: egui::Color32 = egui::Color32::from_rgb(40, 40, 40);
/// Selected punch. Brighter than the ink, so a one-pixel hole still reads as selected.
const HOLE_SELECTED: egui::Color32 = egui::Color32::from_rgb(48, 144, 236);
/// Rim of a selected punch. Same blue as the rubber band, dark enough to sit on the card.
const HOLE_SELECTED_EDGE: egui::Color32 = egui::Color32::from_rgb(20, 80, 160);
/// Points of selection rim left around the bright body, when the punch is large enough.
const SELECTION_RIM: f32 = 2.0;
const RULER_FILL: egui::Color32 = egui::Color32::from_rgb(245, 243, 238);
const RULER_EDGE: egui::Color32 = egui::Color32::from_rgb(180, 172, 158);
const RULER_INK: egui::Color32 = egui::Color32::from_rgb(40, 40, 40);
const PLAYHEAD: egui::Color32 = egui::Color32::from_rgb(190, 40, 40);
/// The reference edge at the start of the book. Darker than the card, apart from the playhead.
const REFERENCE_INK: egui::Color32 = egui::Color32::from_rgb(112, 48, 28);
const RUBBER: egui::Color32 = egui::Color32::from_rgb(20, 80, 160);

fn create_fill() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(20, 80, 160, 56)
}

fn track_lane_color(track: &TrackDef) -> egui::Color32 {
    match track {
        TrackDef::Note {
            pipe_stop_group: Some(name),
            ..
        } if !name.is_empty() => tinted_lane(group_hue(name)),
        TrackDef::Note { .. } => LANE_NOTE,
        TrackDef::Percussion { .. } => LANE_PERCUSSION,
        TrackDef::RegisterStart { .. } | TrackDef::RegisterReset { .. } => LANE_REGISTER,
        TrackDef::Silent => LANE_SILENT,
    }
}

fn pipe_stop_name(track: &TrackDef) -> Option<&str> {
    match track {
        TrackDef::Note {
            pipe_stop_group: Some(name),
            ..
        } if !name.is_empty() => Some(name.as_str()),
        _ => None,
    }
}

/// Same hue as [`stop_ink`], held near the paper so a pipe stop reads as a tint.
fn tinted_lane(hue: f32) -> egui::Color32 {
    let (red, green, blue) = hsv_to_rgb(hue, 0.08, 0.94);
    egui::Color32::from_rgb(red, green, blue)
}

fn group_hue(name: &str) -> f32 {
    let mut hash = 2_166_136_261u32;
    for byte in name.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    (hash % 360) as f32
}

fn hsv_to_rgb(hue: f32, saturation: f32, value: f32) -> (u8, u8, u8) {
    let chroma = value * saturation;
    let sector = (hue / 60.0) % 6.0;
    let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (red, green, blue) = match sector as i32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let match_value = value - chroma;
    (
        ((red + match_value) * 255.0) as u8,
        ((green + match_value) * 255.0) as u8,
        ((blue + match_value) * 255.0) as u8,
    )
}

fn hole_fill(
    color_by_pitch: bool,
    color_by_stop: bool,
    scale: &Scale,
    hole: &Hole,
) -> egui::Color32 {
    if let Some(TrackDef::Note {
        midi,
        pipe_stop_group,
    }) = scale.tracks().get(hole.track.0 as usize)
    {
        if color_by_pitch {
            let (red, green, blue) = pitch_rgb(*midi);
            return egui::Color32::from_rgb(red, green, blue);
        }
        if color_by_stop {
            if let Some(group) = pipe_stop_group.as_ref().filter(|name| !name.is_empty()) {
                return stop_ink(group);
            }
        }
    }
    HOLE_INK
}

/// Darker ink of the same hue as the lane, so a colored punch belongs to its stop.
fn stop_ink(name: &str) -> egui::Color32 {
    let (red, green, blue) = hsv_to_rgb(group_hue(name), 0.34, 0.46);
    egui::Color32::from_rgb(red, green, blue)
}

fn create_feedback(scale: &Scale, span: &TrackSpan, cut: bool) -> String {
    let text = crate::i18n::t();
    let Some(def) = scale.tracks().get(span.track.0 as usize) else {
        return text.drag_on_track.into();
    };
    let index = span.track.0.to_string();
    let definition = track_definition(def);
    let length = format_mm(span.w_mm);
    let seconds = format!(
        "{:.2}",
        scale.mm_to_time(Mm(span.w_mm)).0 as f64 / 1_000_000.0
    );
    let start = format_minutes_seconds(scale.mm_to_time(Mm(span.x_mm)).0);
    let pairs = [
        ("index", index.as_str()),
        ("definition", definition.as_str()),
        ("length", length.as_str()),
        ("seconds", seconds.as_str()),
        ("start", start.as_str()),
    ];
    let template = if cut {
        text.create_cut
    } else if span.defined_length {
        text.create_defined
    } else if span.held_at_minimum {
        text.create_minimum
    } else {
        text.create_measure
    };
    crate::i18n::fill(template, &pairs)
}

fn track_definition(track: &TrackDef) -> String {
    let text = crate::i18n::t();
    match track {
        TrackDef::Silent => text.kind_empty.to_string(),
        TrackDef::Note {
            midi,
            pipe_stop_group,
        } => {
            let note = editor_ui::note_text(*midi);
            match pipe_stop_group {
                Some(group) if !group.is_empty() => {
                    format!("{}, {note}, {group}", text.kind_note)
                }
                _ => format!("{}, {note}", text.kind_note),
            }
        }
        TrackDef::Percussion { midi, delay, .. } => {
            let mut line = format!("{}, {}", text.kind_percussion, editor_ui::note_text(*midi));
            push_defined_mm(&mut line, text.delay, delay);
            line
        }
        TrackDef::RegisterStart {
            group, stop, delay, ..
        } => {
            let mut line = format!("{}, {group}, {stop}", text.kind_register_on);
            push_defined_mm(&mut line, text.delay, delay);
            line
        }
        TrackDef::RegisterReset { group, delay, .. } => {
            let mut line = format!("{}, {group}", text.kind_register_off);
            push_defined_mm(&mut line, text.delay, delay);
            line
        }
    }
}

fn push_defined_mm(line: &mut String, label: &str, mm: &Option<Mm>) {
    let Some(mm) = mm.filter(|mm| mm.0.is_finite() && mm.0 > 0.0) else {
        return;
    };
    line.push_str(&format!(", {label} {} mm", format_mm(mm.0)));
}

fn format_mm(mm: f64) -> String {
    format!("{mm:.1}")
}

#[cfg(not(target_arch = "wasm32"))]
enum PdfNotice {
    Ready(String),
    Blocked(String),
}

#[cfg(not(target_arch = "wasm32"))]
fn pdf_too_wide(wide: &aprint_print::TooWide) -> String {
    let text = crate::i18n::t();
    let width = format!("{:.1}", wide.carton_mm);
    let usable = format!("{:.1}", wide.usable_mm);
    if wide.fits.is_empty() {
        let need = format!("{:.1}", wide.carton_mm + 2.0 * aprint_print::MARGIN_MM);
        crate::i18n::fill(
            text.pdf_too_wide_none,
            &[
                ("width", width.as_str()),
                ("usable", usable.as_str()),
                ("need", need.as_str()),
            ],
        )
    } else {
        let formats = wide
            .fits
            .iter()
            .map(|choice| {
                let turn = match choice.orientation {
                    aprint_print::Orientation::Portrait => text.pdf_portrait,
                    aprint_print::Orientation::Landscape => text.pdf_landscape,
                };
                format!("{} {turn}", choice.paper.label())
            })
            .collect::<Vec<_>>()
            .join(", ");
        crate::i18n::fill(
            text.pdf_too_wide,
            &[
                ("width", width.as_str()),
                ("usable", usable.as_str()),
                ("formats", formats.as_str()),
            ],
        )
    }
}

/// Width or height of the movie picture. The label sits against the field.
#[cfg(not(target_arch = "wasm32"))]
fn size_field(ui: &mut egui::Ui, label: &str, value: &mut u32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = f32::from(crate::theme::SPACE_XS);
        ui.label(label);
        ui.add(egui::DragValue::new(value).range(16..=4096).suffix("px"));
    });
}

/// Play waits when the shipped library is still arriving and the book's
/// named instrument is neither loaded nor listed yet.
#[cfg(any(test, target_arch = "wasm32"))]
fn play_waits_for_shipped_instrument(
    library_loading: bool,
    wanted: Option<&str>,
    instrument_ready: bool,
    instrument_listed: bool,
) -> bool {
    library_loading && wanted.is_some() && !instrument_ready && !instrument_listed
}

/// Where Play begins. The red bar is that time. A bar within 10 ms of the
/// end, or past it, starts the book again from the beginning.
fn playback_start_us(playhead_us: i64, length_us: i64) -> i64 {
    let at = playhead_us.max(0);
    if length_us <= 0 || at.saturating_add(10_000) >= length_us {
        0
    } else {
        at
    }
}

fn selection_edit(
    book: &Book,
    selected: &[HoleId],
    kept: &[Hole],
) -> Result<(Edit, Vec<HoleId>), String> {
    if selected.is_empty() {
        return Err("the selection is empty".into());
    }
    let mut removed = Vec::new();
    for id in selected {
        let hole = book.hole(*id).ok_or_else(|| format!("missing hole {id}"))?;
        removed.push((*id, *hole));
    }
    let mut next = book
        .holes()
        .iter()
        .map(|(id, _)| id.0)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut ids = Vec::new();
    let mut added = Vec::new();
    for hole in kept {
        let id = HoleId(next);
        next = next.saturating_add(1);
        ids.push(id);
        added.push((id, *hole));
    }
    Ok((
        Edit::Batch {
            edits: vec![
                Edit::RemoveHoles { holes: removed },
                Edit::AddHoles { holes: added },
            ],
        },
        ids,
    ))
}

/// Session snapshot a Lua tool reads. The studio refreshes it before each callback.
#[cfg(not(target_arch = "wasm32"))]
struct LuaToolHost(std::sync::Arc<std::sync::Mutex<aprint_pipeline::SessionBinding>>);

#[cfg(not(target_arch = "wasm32"))]
impl aprint_pipeline::PipelineHost for LuaToolHost {
    fn scale_names(&self) -> Vec<String> {
        self.lock().scale_names()
    }

    fn scale(&self, name: &str) -> Option<Scale> {
        self.lock().scale(name)
    }

    fn instrument_names(&self) -> Vec<String> {
        self.lock().instrument_names()
    }

    fn instrument_scale(&self, name: &str) -> Result<Scale, String> {
        self.lock().instrument_scale(name)
    }

    fn read_book(&self, path: &std::path::Path) -> Result<Book, String> {
        self.lock().read_book(path)
    }

    fn active_book(&self) -> Option<Book> {
        self.lock().active_book()
    }

    fn open_book(
        &mut self,
        book: Book,
        instrument: &str,
    ) -> Result<aprint_pipeline::OpenOutcome, String> {
        self.lock().open_book(book, instrument)
    }

    fn repository(&self) -> Option<std::path::PathBuf> {
        self.lock().repository()
    }

    fn set_repository(&mut self, root: Option<std::path::PathBuf>) -> Result<(), String> {
        self.lock().set_repository(root)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl LuaToolHost {
    fn lock(&self) -> std::sync::MutexGuard<'_, aprint_pipeline::SessionBinding> {
        self.0.lock().unwrap_or_else(|err| err.into_inner())
    }
}

fn finish_command(
    response: egui::Response,
    labels: crate::preferences::Preferences,
    label: &str,
) -> egui::Response {
    if labels.command_labels {
        response
    } else {
        response.on_hover_text(label)
    }
}

/// The toolbar keeps the word. The accelerator is the hover, next to that word.
fn show_accelerator(
    response: egui::Response,
    label: &str,
    shortcut: &egui::KeyboardShortcut,
) -> egui::Response {
    let keys = response.ctx.format_shortcut(shortcut);
    response.on_hover_text(format!("{label} ({keys})"))
}

fn finish_tool(
    response: egui::Response,
    labels: crate::preferences::Preferences,
    label: &str,
    hint: &str,
) -> egui::Response {
    if labels.tool_labels {
        response.on_hover_text(hint)
    } else {
        response.on_hover_text(format!("{label}. {hint}"))
    }
}

fn command_text(labels: crate::preferences::Preferences, label: &str) -> &str {
    if labels.command_labels {
        label
    } else {
        ""
    }
}

fn tool_text(labels: crate::preferences::Preferences, label: &str) -> &str {
    if labels.tool_labels {
        label
    } else {
        ""
    }
}

/// Create, Punch, and a Lua tool keep the middle button free to move the carton.
fn tool_middle_pans(tool: Tool) -> bool {
    match tool {
        Tool::Create | Tool::Punch => true,
        #[cfg(not(target_arch = "wasm32"))]
        Tool::Lua => true,
        _ => false,
    }
}

fn tool_hint(tool: Tool) -> &'static str {
    let text = crate::i18n::t();
    match tool {
        Tool::Pan => text.tool_pan,
        Tool::Create => text.tool_create,
        Tool::Punch => text.tool_punch,
        Tool::Select => text.tool_select,
        Tool::SelectTime => text.tool_select_time,
        Tool::SelectTracks => text.tool_select_tracks,
        Tool::Space => text.tool_space,
        Tool::ScaleTimes => text.tool_scale,
        Tool::ZoomBox => text.tool_zoom,
        Tool::PlayAtTime => text.tool_play_at_time,
        #[cfg(not(target_arch = "wasm32"))]
        Tool::Lua => text.tool_lua_hint,
    }
}

fn tool_cursor(tool: Tool) -> Option<egui::CursorIcon> {
    match tool {
        Tool::SelectTime => Some(egui::CursorIcon::ResizeHorizontal),
        Tool::SelectTracks => Some(egui::CursorIcon::ResizeVertical),
        Tool::Pan
        | Tool::Create
        | Tool::Punch
        | Tool::Select
        | Tool::Space
        | Tool::ScaleTimes
        | Tool::ZoomBox
        | Tool::PlayAtTime => None,
        #[cfg(not(target_arch = "wasm32"))]
        Tool::Lua => None,
    }
}

fn visible_ids(
    book: &aprint_kernel::Book,
    x0_mm: f64,
    x1_mm: f64,
    y0_mm: f64,
    y1_mm: f64,
) -> Vec<HoleId> {
    let scale = book.scale();
    let left = x0_mm.min(x1_mm);
    let right = x0_mm.max(x1_mm);
    let t0 = scale.mm_to_time(Mm(left));
    let t1 = scale.mm_to_time(Mm(right));
    let span = TimeUs(t1.0.saturating_sub(t0.0).max(0));
    let mut ids = Vec::new();
    for index in 0..scale.tracks().len() {
        if !track_overlaps_view(scale, index, y0_mm, y1_mm) {
            continue;
        }
        let Ok(index) = u16::try_from(index) else {
            continue;
        };
        ids.extend(book.holes_intersecting(TrackIndex(index), t0, span));
    }
    ids
}

#[derive(Clone, Copy, Debug, Default)]
struct PaintLoad {
    holes_in_book: u32,
    holes_drawn: u32,
    shapes: u32,
}

#[cfg(not(target_arch = "wasm32"))]
fn lua_overlay_pos(view: &ViewTransform, origin: egui::Pos2, x_mm: f64, y_mm: f64) -> egui::Pos2 {
    let (x, y) = view.mm_to_screen(x_mm, y_mm);
    origin + egui::vec2(x as f32, y as f32)
}

#[cfg(not(target_arch = "wasm32"))]
fn lua_overlay_stroke() -> egui::Stroke {
    egui::Stroke::new(1.5_f32, RUBBER)
}

fn screen_rect(
    view: &ViewTransform,
    origin: egui::Pos2,
    x_mm: f64,
    y_mm: f64,
    w_mm: f64,
    h_mm: f64,
) -> egui::Rect {
    let (x, y) = view.mm_to_screen(x_mm, y_mm);
    let (x2, y2) = view.mm_to_screen(x_mm + w_mm, y_mm + h_mm);
    egui::Rect::from_min_max(
        origin + egui::vec2(x as f32, y as f32),
        origin + egui::vec2(x2 as f32, y2 as f32),
    )
}

/// Inner body of a selected punch. `None` when the punch is too small for a rim,
/// in which case the whole punch is [`HOLE_SELECTED`].
fn selection_inner(rect: egui::Rect) -> Option<egui::Rect> {
    let inner = pixel_cover(rect).shrink(SELECTION_RIM);
    if inner.width() >= 1.0 && inner.height() >= 1.0 {
        Some(inner)
    } else {
        None
    }
}

/// Selected punches are a dark rim and a bright body, both in the fill mesh.
///
/// A stroke submitted before that mesh is covered by the punch, which is why a
/// selection outline on top of the ink never showed.
fn add_hole_fill(mesh: &mut egui::Mesh, rect: egui::Rect, selected: bool, base: egui::Color32) {
    let rect = pixel_cover(rect);
    if !selected {
        mesh.add_colored_rect(rect, base);
        return;
    }
    if let Some(inner) = selection_inner(rect) {
        mesh.add_colored_rect(rect, HOLE_SELECTED_EDGE);
        mesh.add_colored_rect(inner, HOLE_SELECTED);
    } else {
        mesh.add_colored_rect(rect, HOLE_SELECTED);
    }
}

/// Sub-pixel holes still cover a pixel, without a separate stroke shape.
fn pixel_cover(rect: egui::Rect) -> egui::Rect {
    let width = rect.width().max(1.0);
    let height = rect.height().max(1.0);
    egui::Rect::from_center_size(rect.center(), egui::vec2(width, height))
}

fn stroke_rect(
    painter: &egui::Painter,
    rect: egui::Rect,
    fill: egui::Color32,
    stroke: egui::Stroke,
) {
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
}

fn positive_ppp(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        1.0
    }
}

/// Perforation on the pixel grid. When the scale leaves card between tracks,
/// each edge steps in by one physical pixel so snapping cannot close that gap.
fn punch_rect(
    view: &ViewTransform,
    origin: egui::Pos2,
    mm: (f64, f64, f64, f64),
    intertrack_mm: f64,
    pixels_per_point: f32,
) -> egui::Rect {
    let (x_mm, y_mm, w_mm, h_mm) = mm;
    let mut rect = snap_rect(
        screen_rect(view, origin, x_mm, y_mm, w_mm, h_mm),
        pixels_per_point,
    );
    let ppp = positive_ppp(pixels_per_point);
    let px = 1.0 / ppp;
    if intertrack_mm > h_mm && rect.height() > px * 3.0 {
        rect.min.y += px;
        rect.max.y = (rect.max.y - px).max(rect.min.y + px);
    }
    if rect.height() < 1.0 {
        rect = pixel_cover(rect);
    }
    rect
}

/// Round a rectangle onto the pixel grid so lane edges and punches stay sharp.
fn snap_rect(rect: egui::Rect, pixels_per_point: f32) -> egui::Rect {
    let ppp = positive_ppp(pixels_per_point);
    let snap = |value: f32| (value * ppp).round() / ppp;
    egui::Rect::from_min_max(
        egui::pos2(snap(rect.min.x), snap(rect.min.y)),
        egui::pos2(snap(rect.max.x), snap(rect.max.y)),
    )
}

fn snap_px(value: f32, pixels_per_point: f32) -> f32 {
    let ppp = positive_ppp(pixels_per_point);
    (value * ppp).round() / ppp
}

/// One physical pixel on the track axis, kept inside the lane.
fn axis_rule(lane: egui::Rect, pixels_per_point: f32) -> egui::Rect {
    let ppp = positive_ppp(pixels_per_point);
    let px = 1.0 / ppp;
    let mid = (lane.min.y + lane.max.y) * 0.5;
    let y = ((mid * ppp).floor() / ppp).clamp(lane.min.y, (lane.max.y - px).max(lane.min.y));
    egui::Rect::from_min_size(egui::pos2(lane.min.x, y), egui::vec2(lane.width(), px))
}

/// One physical pixel in the card gap where the pipe stop changes.
fn section_rule(
    view: &ViewTransform,
    origin: egui::Pos2,
    y_mm: f64,
    length_mm: f64,
    pixels_per_point: f32,
) -> egui::Rect {
    let span = screen_rect(view, origin, 0.0, y_mm, length_mm, 0.0);
    let ppp = positive_ppp(pixels_per_point);
    let px = 1.0 / ppp;
    let y = (span.min.y * ppp).round() / ppp;
    let x0 = (span.min.x * ppp).round() / ppp;
    let x1 = (span.max.x * ppp).round() / ppp;
    egui::Rect::from_min_max(egui::pos2(x0, y), egui::pos2(x1.max(x0 + px), y + px))
}

#[cfg(not(target_arch = "wasm32"))]
fn provider_label(code: &str) -> &'static str {
    let text = crate::i18n::t();
    match code {
        "openai" => text.preferences_provider_openai,
        "anthropic" => text.preferences_provider_anthropic,
        "gemini" => text.preferences_provider_gemini,
        "mistral" => text.preferences_provider_mistral,
        "ollama" => text.preferences_provider_ollama,
        "openai_compat" => text.preferences_provider_compat,
        "cursor" => text.preferences_provider_cursor,
        _ => text.preferences_provider_off,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn test_assistant_connection(
    provider: aprint_assistant::Provider,
    model: &str,
    base_url: &str,
    api_key: &str,
) -> String {
    let text = crate::i18n::t();
    let mut model = model.to_string();
    if model.is_empty() {
        model = provider.default_model().to_string();
    }
    let base_url = provider.resolved_base_url(base_url);
    let config = aprint_assistant::ClientConfig {
        provider,
        model,
        base_url,
        api_key: api_key.to_string(),
    };
    match aprint_assistant::ping(&config) {
        Ok(_) => text.preferences_assistant_test_ok.into(),
        Err(err) => err.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::StudioApp;
    use crate::files::ensure_book_extension;
    use aprint_host::Host;
    use aprint_kernel::{check, Book, Edit, Hole, Mm, ScaleBuilder, TimeUs, TrackDef, TrackIndex};
    use std::path::PathBuf;

    fn book_xml(instrument: &str) -> String {
        let scale = ScaleBuilder::new("preferred")
            .width(Mm(40.0))
            .first_track_axis(Mm(10.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(4.0))
            .speed_mm_s(10.0)
            .tracks(vec![TrackDef::Note {
                midi: 72,
                pipe_stop_group: None,
            }])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "tune");
        book.meta_mut().instrument_name = instrument.to_string();
        aprint_formats::write_book(&book).expect("xml")
    }

    #[test]
    fn preferred_instrument_name_loads_the_repository_bundle() {
        let root = aprint_repository::repository_data_dir();
        let mut app = StudioApp::new(Host::new(), Some(root), None, None, None, None);
        let xml = book_xml("52 Limonaire Fournier");
        app.open_book_bytes("tune.book", xml.as_bytes(), None);
        assert_eq!(app.instrument_for.as_deref(), Some("52 Limonaire Fournier"));
        assert!(app
            .soundfont
            .as_ref()
            .is_some_and(|bytes| bytes.starts_with(b"RIFF")));
        assert!(app.status.contains("52 Limonaire Fournier"));

        let missing = book_xml("No Such Organ");
        app.open_book_bytes("other.book", missing.as_bytes(), None);
        assert_eq!(app.instrument_for, None);
        assert!(app.soundfont.is_none());
        assert!(app.status.contains("No instrument named No Such Organ"));

        app.remember_active_view();
        app.host.set_active(0);
        app.restore_active_view();
        app.announce_book_instrument(String::new());
        assert_eq!(app.instrument_for.as_deref(), Some("52 Limonaire Fournier"));
        assert!(app
            .soundfont
            .as_ref()
            .is_some_and(|bytes| bytes.starts_with(b"RIFF")));
        assert_eq!(
            app.host
                .instrument()
                .map(|instrument| instrument.name.as_str()),
            Some("52 Limonaire Fournier")
        );

        let unnamed = book_xml("");
        app.open_book_bytes("plain.book", unnamed.as_bytes(), None);
        assert!(app.soundfont.is_none());
        assert_eq!(app.instrument_for, None);
        assert!(app.status.starts_with("Opened plain.book"));
    }

    #[test]
    fn startup_path_opens_that_book() {
        let dir =
            std::env::temp_dir().join(format!("aprint-studio-open-{}-book", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        let path = dir.join("plain.book");
        std::fs::write(&path, book_xml("")).expect("write");
        let app = StudioApp::new(Host::new(), None, Some(path.clone()), None, None, None);
        assert_eq!(app.host.active_path(), Some(path.as_path()));
        assert!(app.status.starts_with("Opened "), "{}", app.status);

        let missing = dir.join("missing.book");
        let app = StudioApp::new(Host::new(), None, Some(missing.clone()), None, None, None);
        assert!(app.host.active_book().is_none());
        assert!(
            app.status.contains(&missing.display().to_string()),
            "{}",
            app.status
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn play_starts_at_the_red_bar_unless_it_is_at_the_end() {
        assert_eq!(super::playback_start_us(0, 1_000_000), 0);
        assert_eq!(super::playback_start_us(250_000, 1_000_000), 250_000);
        assert_eq!(super::playback_start_us(989_999, 1_000_000), 989_999);
        assert_eq!(super::playback_start_us(990_000, 1_000_000), 0);
        assert_eq!(super::playback_start_us(1_000_000, 1_000_000), 0);
        assert_eq!(super::playback_start_us(1_500_000, 1_000_000), 0);
        assert_eq!(super::playback_start_us(-5, 1_000_000), 0);
    }

    #[test]
    fn each_book_tab_keeps_its_view() {
        let mut app = StudioApp::new(Host::new(), None, None, None, None, None);
        app.open_book_bytes("one.book", book_xml("").as_bytes(), None);
        app.view.origin_x_mm = 120.0;
        app.view.origin_y_mm = 8.0;
        app.view.px_per_mm = 6.5;
        app.pending_view = super::PendingView::None;

        app.open_book_bytes("two.book", book_xml("").as_bytes(), None);
        assert_eq!(app.host.active_index(), Some(1));
        assert!(matches!(app.pending_view, super::PendingView::ShowStart));
        app.view.origin_x_mm = 40.0;
        app.view.px_per_mm = 2.0;
        app.pending_view = super::PendingView::None;

        app.remember_active_view();
        app.host.set_active(0);
        app.restore_active_view();
        assert_eq!(app.view.origin_x_mm, 120.0);
        assert_eq!(app.view.origin_y_mm, 8.0);
        assert_eq!(app.view.px_per_mm, 6.5);
        assert!(matches!(app.pending_view, super::PendingView::None));

        app.remember_active_view();
        app.host.set_active(1);
        app.restore_active_view();
        assert_eq!(app.view.origin_x_mm, 40.0);
        assert_eq!(app.view.px_per_mm, 2.0);

        app.close_book(1);
        assert_eq!(app.host.document_count(), 1);
        assert_eq!(app.host.active_index(), Some(0));
        assert_eq!(app.view.origin_x_mm, 120.0);
        assert_eq!(app.document_views.len(), 1);
    }

    #[test]
    fn create_and_punch_keep_the_middle_button_for_pan() {
        assert!(super::tool_middle_pans(super::Tool::Create));
        assert!(super::tool_middle_pans(super::Tool::Punch));
        #[cfg(not(target_arch = "wasm32"))]
        assert!(super::tool_middle_pans(super::Tool::Lua));
        assert!(!super::tool_middle_pans(super::Tool::Pan));
        assert!(!super::tool_middle_pans(super::Tool::Select));
    }

    #[test]
    fn play_waits_until_the_named_shipped_instrument_arrives() {
        assert!(super::play_waits_for_shipped_instrument(
            true,
            Some("52 Limonaire Fournier"),
            false,
            false
        ));
        assert!(!super::play_waits_for_shipped_instrument(
            true,
            Some("52 Limonaire Fournier"),
            false,
            true
        ));
        assert!(!super::play_waits_for_shipped_instrument(
            true,
            Some("52 Limonaire Fournier"),
            true,
            true
        ));
        assert!(!super::play_waits_for_shipped_instrument(
            false,
            Some("52 Limonaire Fournier"),
            false,
            false
        ));
        assert!(!super::play_waits_for_shipped_instrument(
            true, None, false, false
        ));
    }

    #[test]
    fn switching_books_stops_the_tune_that_was_playing() {
        let mut app = StudioApp::new(Host::new(), None, None, None, None, None);
        app.open_book_bytes("one.book", book_xml("").as_bytes(), None);
        app.open_book_bytes("two.book", book_xml("").as_bytes(), None);
        app.playing = true;
        app.playing_index = Some(1);
        app.activate_document(0);
        assert_eq!(app.host.active_index(), Some(0));
        assert!(!app.playing);
        assert_eq!(app.playing_index, None);
        assert!(!app.viewing_playback());
        app.playhead_us = 80_000;
        assert_eq!(app.shown_us(), 80_000);
        app.activate_document(1);
        assert!(!app.playing);
        app.activate_document(0);
        assert_eq!(app.playhead_us, 80_000);
        assert_eq!(app.shown_us(), 80_000);
        assert!(!app.playing);
    }

    /// An app on a book long enough that its render outlasts a few calls.
    fn app_with_long_book() -> StudioApp {
        let mut app = StudioApp::new(Host::new(), None, None, None, None, None);
        app.open_book_bytes("one.book", book_xml("").as_bytes(), None);
        app.open_book_bytes("two.book", book_xml("").as_bytes(), None);
        app.host
            .active_book_mut()
            .expect("book")
            .add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(60_000_000)))
            .expect("hole");
        app
    }

    #[test]
    fn play_prepares_in_the_background_and_stop_cancels() {
        let mut app = app_with_long_book();
        app.playhead_us = 250_000;
        app.play();
        assert!(app.preparing_fraction().is_some());
        assert!(!app.playing);
        assert_eq!(app.status, crate::i18n::t().preparing_audio_status);

        app.rewind();
        assert_eq!(app.shown_us(), 250_000);

        let ctx = eframe::egui::Context::default();
        crate::theme::install(&ctx);
        let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
            app.transport(ui);
        });
        output.textures_delta.clear();
        let shown = output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, eframe::egui::Shape::Text(text)
                if text.galley.text() == crate::i18n::t().preparing_audio)
        });
        assert!(shown, "the transport says that audio is being prepared");

        app.halt_audio();
        assert!(app.preparing_fraction().is_none());
        assert_eq!(app.playhead_us, 250_000);
        assert_eq!(app.status, crate::i18n::t().stopped);
    }

    #[test]
    fn leaving_the_book_cancels_the_preparation() {
        let mut app = app_with_long_book();
        app.play();
        app.close_book(0);
        assert_eq!(app.preparing.as_ref().map(|job| job.index), Some(0));
        app.close_book(0);
        assert!(app.preparing.is_none());

        let mut app = app_with_long_book();
        app.play();
        app.activate_document(0);
        assert!(app.preparing.is_none());
        assert!(!app.playing);
    }

    #[test]
    fn a_failed_preparation_is_reported() {
        let mut app = app_with_long_book();
        app.soundfont = Some(b"not a soundfont".to_vec());
        app.play();
        let ctx = eframe::egui::Context::default();
        let started = std::time::Instant::now();
        while app.preparing.is_some() {
            assert!(started.elapsed() < std::time::Duration::from_secs(20));
            app.sync_playback(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(!app.playing);
        assert!(app.status.starts_with("Could not play"), "{}", app.status);
    }

    #[test]
    fn rewind_returns_the_playhead_to_the_start() {
        let mut app = StudioApp::new(Host::new(), None, None, None, None, None);
        app.open_book_bytes("tune.book", book_xml("").as_bytes(), None);
        app.playhead_us = 250_000;
        app.view.origin_x_mm = 80.0;
        app.rewind();
        assert_eq!(app.playhead_us, 0);
        assert!(matches!(app.pending_view, super::PendingView::ShowStart));
        assert_eq!(app.status, crate::i18n::t().rewound);

        app.playing = true;
        app.playing_index = app.host.active_index();
        app.playhead_us = 250_000;
        app.pending_view = super::PendingView::None;
        app.rewind();
        assert_eq!(app.playhead_us, 250_000);
        assert!(matches!(app.pending_view, super::PendingView::None));
    }

    #[test]
    fn track_lanes_stay_quiet_and_punches_stay_darker() {
        let chant = note_track("CHANT");
        let accomp = note_track("ACCOMPAGNEMENT");
        let basse = note_track("BASSE");
        let chant_lane = super::track_lane_color(&chant);
        let accomp_lane = super::track_lane_color(&accomp);
        let basse_lane = super::track_lane_color(&basse);
        assert_ne!(chant_lane, accomp_lane);
        assert_ne!(accomp_lane, basse_lane);
        assert_ne!(chant_lane, basse_lane);
        for lane in [chant_lane, accomp_lane, basse_lane] {
            assert!(chroma(lane) <= 32, "{lane:?}");
        }
        for name in ["CHANT", "ACCOMPAGNEMENT", "BASSE"] {
            let ink = super::stop_ink(name);
            let lane = super::track_lane_color(&note_track(name));
            assert!(
                rgb_sum(ink) + 80 < rgb_sum(lane),
                "{name} ink {ink:?} lane {lane:?}"
            );
            assert!(chroma(ink) <= 80, "{name} {ink:?}");
            assert!(ink.r().max(ink.g()).max(ink.b()) <= 150, "{name} {ink:?}");
        }
        let plain = super::track_lane_color(&TrackDef::Note {
            midi: 60,
            pipe_stop_group: None,
        });
        assert_eq!(plain, super::LANE_NOTE);
        assert!(chroma(plain) <= 24);
    }

    #[test]
    fn snapped_book_geometry_lands_on_the_pixel_grid() {
        let rect = eframe::egui::Rect::from_min_max(
            eframe::egui::pos2(1.2, 3.6),
            eframe::egui::pos2(10.4, 8.2),
        );
        let snapped = super::snap_rect(rect, 1.0);
        assert_eq!(snapped.min, eframe::egui::pos2(1.0, 4.0));
        assert_eq!(snapped.max, eframe::egui::pos2(10.0, 8.0));
        let hidpi = super::snap_rect(rect, 2.0);
        assert_eq!(hidpi.min, eframe::egui::pos2(1.0, 3.5));
        assert_eq!(hidpi.max, eframe::egui::pos2(10.5, 8.0));

        let lane = eframe::egui::Rect::from_min_max(
            eframe::egui::pos2(0.0, 10.0),
            eframe::egui::pos2(40.0, 18.0),
        );
        let rule = super::axis_rule(lane, 2.0);
        assert!((rule.height() - 0.5).abs() < 1e-5);
        assert!(rule.min.y >= lane.min.y && rule.max.y <= lane.max.y);
    }

    #[test]
    fn adjacent_lanes_keep_a_card_gap() {
        let view = crate::view::ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: 4.0,
        };
        let origin = eframe::egui::Pos2::ZERO;
        let first = super::punch_rect(&view, origin, (0.0, 7.0, 100.0, 3.0), 3.5, 1.0);
        let second = super::punch_rect(&view, origin, (0.0, 10.5, 100.0, 3.0), 3.5, 1.0);
        assert!(
            second.min.y - first.max.y >= 1.0,
            "gap {}",
            second.min.y - first.max.y
        );

        let tight = crate::view::ViewTransform {
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            px_per_mm: 2.0,
        };
        let upper = super::punch_rect(&tight, origin, (0.0, 7.0, 40.0, 3.0), 3.2, 1.0);
        let lower = super::punch_rect(&tight, origin, (0.0, 10.2, 40.0, 3.0), 3.2, 1.0);
        assert!(
            lower.min.y - upper.max.y >= 1.0,
            "tight gap {}",
            lower.min.y - upper.max.y
        );
    }

    fn note_track(group: &str) -> TrackDef {
        TrackDef::Note {
            midi: 60,
            pipe_stop_group: Some(group.to_string()),
        }
    }

    fn chroma(color: eframe::egui::Color32) -> u8 {
        let max = color.r().max(color.g()).max(color.b());
        let min = color.r().min(color.g()).min(color.b());
        max - min
    }

    fn rgb_sum(color: eframe::egui::Color32) -> u16 {
        u16::from(color.r()) + u16::from(color.g()) + u16::from(color.b())
    }

    #[test]
    fn create_feedback_names_the_track_and_the_measure() {
        let scale = aprint_kernel::ScaleBuilder::new("create")
            .width(aprint_kernel::Mm(40.0))
            .first_track_axis(aprint_kernel::Mm(10.0))
            .track_width(aprint_kernel::Mm(2.0))
            .intertrack(aprint_kernel::Mm(4.0))
            .speed_mm_s(60.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 72,
                    pipe_stop_group: Some("CHANT".into()),
                },
                TrackDef::Percussion {
                    midi: 35,
                    delay: Some(aprint_kernel::Mm(6.0)),
                    length: Some(aprint_kernel::Mm(6.0)),
                },
            ])
            .constraints(vec![aprint_kernel::Constraint::MinimumHoleLength(
                aprint_kernel::Mm(5.0),
            )])
            .build()
            .expect("scale");
        let span = crate::view::track_span(&scale, 0.0, 10.0, 20.0, true).expect("span");
        let line = super::create_feedback(&scale, &span, false);
        assert_eq!(
            line,
            "Track 0, Note, C6 (72), CHANT. 20.0 mm (0.33 s), from 0:00."
        );

        let drum = crate::view::track_span(&scale, 4.0, 14.0, 40.0, true).expect("drum");
        let line = super::create_feedback(&scale, &drum, false);
        assert!(line.contains("Track 1, Percussion, B2 (35), Delay 6.0 mm."));
        assert!(line.contains("Length 6.0 mm"));

        let short = crate::view::track_span(&scale, 0.0, 10.0, 2.0, true).expect("short");
        let line = super::create_feedback(&scale, &short, false);
        assert!(line.contains("Minimum hole length is 5.0 mm"), "{line}");
    }

    #[test]
    fn save_path_uses_the_book_extension() {
        assert_eq!(
            ensure_book_extension(PathBuf::from("tune")),
            PathBuf::from("tune.book")
        );
        assert_eq!(
            ensure_book_extension(PathBuf::from("tune.xml")),
            PathBuf::from("tune.xml.book")
        );
        assert_eq!(
            ensure_book_extension(PathBuf::from("tune.BOOK")),
            PathBuf::from("tune.BOOK")
        );
    }

    #[test]
    fn selected_punch_reads_against_ink_and_card() {
        let body = channel_luma(super::HOLE_SELECTED);
        let rim = channel_luma(super::HOLE_SELECTED_EDGE);
        let ink = channel_luma(super::HOLE_INK);
        let card = channel_luma(super::PAPER);
        assert!(body + 80 < card, "body too close to the card");
        assert!(body > ink + 80, "body too close to the ink");
        assert!(body > rim + 80, "body should be lighter than the rim");
        assert!(rim + 80 < card, "rim too close to the card");
        assert!(super::HOLE_SELECTED.b() > super::HOLE_SELECTED.r());
        assert!(super::HOLE_SELECTED_EDGE.b() > super::HOLE_SELECTED_EDGE.r());

        let wide = eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(20.0, 8.0),
        );
        let inner = super::selection_inner(wide).expect("rim");
        assert!((wide.width() - inner.width() - 2.0 * super::SELECTION_RIM).abs() < 1e-4);
        assert!((wide.height() - inner.height() - 2.0 * super::SELECTION_RIM).abs() < 1e-4);
        let tiny = eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(2.0, 2.0),
        );
        assert!(super::selection_inner(tiny).is_none());
    }

    fn channel_luma(color: eframe::egui::Color32) -> u16 {
        u16::from(color.r()) * 3 + u16::from(color.g()) * 6 + u16::from(color.b())
    }

    fn arrange_book_xml() -> String {
        let scale = ScaleBuilder::new("arrange")
            .width(Mm(40.0))
            .first_track_axis(Mm(10.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(4.0))
            .speed_mm_s(10.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: Some("CHANT".into()),
                },
                TrackDef::Note {
                    midi: 72,
                    pipe_stop_group: Some("CHANT".into()),
                },
            ])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "tune");
        book.add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(2_000_000)))
            .expect("low");
        book.add_hole(Hole::new(
            TrackIndex(0),
            TimeUs(2_020_000),
            TimeUs(1_000_000),
        ))
        .expect("later");
        aprint_formats::write_book(&book).expect("xml")
    }

    #[test]
    fn arrange_commands_use_only_the_selection() {
        let mut app = StudioApp::new(Host::new(), None, None, None, None, None);
        app.open_book_bytes("arrange.book", arrange_book_xml().as_bytes(), None);
        let before = app.host.active_book().expect("book").hole_count();
        assert_eq!(before, 2);
        assert!(app.selection.is_empty());

        app.octave(12);
        assert_eq!(app.host.active_book().expect("book").hole_count(), before);
        assert_eq!(app.status, crate::i18n::t().nothing_selected);

        app.pick_selection();
        assert_eq!(app.host.active_book().expect("book").hole_count(), before);
        assert_eq!(app.status, crate::i18n::t().nothing_selected);

        app.ligature_selection();
        assert_eq!(app.host.active_book().expect("book").hole_count(), before);
        assert_eq!(app.status, crate::i18n::t().nothing_selected);

        let low = app.host.active_book().expect("book").holes()[0].0;
        app.selection.insert(low);
        app.octave(12);
        assert_eq!(
            app.host.active_book().expect("book").hole_count(),
            before + 1
        );
    }

    #[test]
    fn midi_import_reads_the_sample_and_opens_a_book() {
        let root = aprint_repository::repository_data_dir();
        let book = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/samples/52-bruder-107-concert.book");
        let midi = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/models/52-limonaire-example.mid");
        if !book.is_file() || !midi.is_file() {
            return;
        }
        let mut app = StudioApp::new(Host::new(), Some(root), Some(book), None, None, None);
        assert_eq!(app.host.document_count(), 1);
        app.begin_midi_import();
        app.pending = None;
        let bytes = std::fs::read(&midi).expect("sample midi");
        app.accept_midi_file(midi.display().to_string(), bytes.clone());
        let draft = app.midi_import.as_ref().expect("import window");
        assert!(!draft.needs_file());

        let ctx = eframe::egui::Context::default();
        crate::theme::install(&ctx);
        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            app.midi_import_window(ui.ctx());
        });
        output.textures_delta.clear();
        assert!(app.midi_import.is_some());

        let instrument = app
            .instruments
            .iter()
            .find(|item| item.instrument.name == "52 Limonaire Fournier")
            .expect("limonaire");
        let scale = instrument.instrument.scale.clone();
        app.run_midi_import(
            &midi.display().to_string(),
            &bytes,
            scale,
            Some("52 Limonaire Fournier".into()),
            aprint_formats::MidiImportOptions {
                semitones: 0,
                fold_octaves: true,
                double_groups: Vec::new(),
            },
        );
        assert_eq!(app.host.document_count(), 2);
        let imported = app.host.active_book().expect("imported");
        assert_eq!(imported.title(), "52-limonaire-example");
        assert_eq!(imported.meta().instrument_name, "52 Limonaire Fournier");
        assert_eq!(imported.hole_count(), 5);
        assert!(app.status.contains("52-limonaire-example.mid"));
        assert_eq!(app.active_unmatched_count(), 0);
    }

    #[test]
    fn imported_unmatched_notes_stay_with_the_book_tab() {
        let root = aprint_repository::repository_data_dir();
        let book = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/samples/52-bruder-107-concert.book");
        let midi = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/models/52-limonaire-example.mid");
        if !book.is_file() || !midi.is_file() {
            return;
        }
        let mut app = StudioApp::new(Host::new(), Some(root), Some(book), None, None, None);
        app.begin_midi_import();
        app.pending = None;
        let bytes = std::fs::read(&midi).expect("sample midi");
        let ctx = eframe::egui::Context::default();
        crate::theme::install(&ctx);
        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            app.midi_import_window(ui.ctx());
        });
        output.textures_delta.clear();
        let instrument = app
            .instruments
            .iter()
            .find(|item| item.instrument.name == "52 Limonaire Fournier")
            .expect("limonaire");
        let scale = instrument.instrument.scale.clone();
        app.run_midi_import(
            &midi.display().to_string(),
            &bytes,
            scale,
            Some("52 Limonaire Fournier".into()),
            aprint_formats::MidiImportOptions {
                semitones: 0,
                fold_octaves: false,
                double_groups: Vec::new(),
            },
        );
        let before = app.active_unmatched_count();
        assert!(before > 0);
        let first = app.active_unmatched()[0].clone();
        app.look_at_unmatched(0);
        assert_eq!(app.scroll_us, Some(first.start.0));
        app.place_unmatched(0, aprint_formats::RecoverHow::Nearest);
        assert_eq!(app.active_unmatched_count(), before - 1);
    }

    #[test]
    fn issue_cache_follows_the_edit_stamp() {
        let mut app = StudioApp::new(Host::new(), None, None, None, None, None);
        app.open_book_bytes("one.book", book_xml("").as_bytes(), None);
        {
            let book = app.host.active_book_mut().expect("book");
            let track = TrackIndex(0);
            book.add_hole(Hole::new(track, TimeUs(0), TimeUs(1_000_000)))
                .unwrap();
            book.add_hole(Hole::new(track, TimeUs(800_000), TimeUs(400_000)))
                .unwrap();
        }
        app.refresh_issue_cache();
        let first = app.issue_cache.as_ref().expect("cache").issues.len();
        assert!(first > 0);
        let stamp = app.issue_cache.as_ref().expect("cache").stamp;
        app.refresh_issue_cache();
        assert_eq!(app.issue_cache.as_ref().expect("cache").stamp, stamp);
        assert_eq!(app.issue_cache.as_ref().expect("cache").issues.len(), first);

        let track = TrackIndex(0);
        let id = app
            .host
            .active_book()
            .expect("book")
            .holes()
            .into_iter()
            .next()
            .expect("hole")
            .0;
        let hole = *app
            .host
            .active_book()
            .expect("book")
            .hole(id)
            .expect("hole");
        assert!(app.apply_edit(
            Edit::ReplaceHoles {
                holes: vec![(
                    id,
                    hole,
                    Hole::new(track, hole.start, TimeUs(hole.length.0 / 2)),
                )],
            },
            "shortened",
        ));
        app.refresh_issue_cache();
        let cache = app.issue_cache.as_ref().expect("cache");
        assert_ne!(cache.stamp, stamp);
        assert_eq!(
            cache.issues.len(),
            check(app.host.active_book().expect("book")).len()
        );
    }

    #[test]
    fn a_long_issue_list_draws_only_the_rows_in_view() {
        let mut app = StudioApp::new(Host::new(), None, None, None, None, None);
        app.open_book_bytes("many.book", book_xml("").as_bytes(), None);
        {
            let book = app.host.active_book_mut().expect("book");
            let track = TrackIndex(0);
            for step in 0..400 {
                let start = step * 200_000;
                book.add_hole(Hole::new(track, TimeUs(start), TimeUs(180_000)))
                    .unwrap();
                book.add_hole(Hole::new(track, TimeUs(start + 100_000), TimeUs(180_000)))
                    .unwrap();
            }
        }
        app.refresh_issue_cache();
        let total = app.issue_cache.as_ref().expect("cache").issues.len();
        assert!(total > 200, "issues {total}");
        let ctx = eframe::egui::Context::default();
        crate::theme::install(&ctx);
        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(360.0, 800.0),
            )),
            ..Default::default()
        };
        let started = std::time::Instant::now();
        let mut output = ctx.run_ui(input, |ui| {
            app.issues_ui(ui);
        });
        output.textures_delta.clear();
        let elapsed = started.elapsed();
        assert!(
            elapsed < std::time::Duration::from_millis(250),
            "issue list took {elapsed:?} for {total} findings"
        );
    }

    #[test]
    fn reducing_an_overlap_shortens_the_hole() {
        let mut app = StudioApp::new(Host::new(), None, None, None, None, None);
        app.open_book_bytes("one.book", book_xml("").as_bytes(), None);
        let track = TrackIndex(0);
        let first = {
            let book = app.host.active_book_mut().expect("book");
            let first = book
                .add_hole(Hole::new(track, TimeUs(0), TimeUs(1_000_000)))
                .unwrap();
            book.add_hole(Hole::new(track, TimeUs(800_000), TimeUs(400_000)))
                .unwrap();
            first
        };
        let issues = aprint_kernel::check(app.host.active_book().expect("book"));
        let overlap = issues
            .iter()
            .find(|issue| {
                issue.kind == aprint_kernel::IssueKind::OverlappingHole
                    && issue.holes == vec![first]
            })
            .cloned()
            .expect("overlap");
        app.apply_issue_fix(&overlap);
        let hole = app
            .host
            .active_book()
            .and_then(|book| book.hole(first).copied())
            .expect("kept");
        assert!(hole.length.0 < 1_000_000);
        assert!(aprint_kernel::check(app.host.active_book().expect("book"))
            .iter()
            .all(
                |issue| issue.kind != aprint_kernel::IssueKind::OverlappingHole
                    || issue.holes != vec![first]
            ));
    }

    #[test]
    fn leftover_and_issue_panels_draw_recovery_actions() {
        let root = aprint_repository::repository_data_dir();
        let book = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/samples/52-bruder-107-concert.book");
        let midi = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/models/52-limonaire-example.mid");
        if !book.is_file() || !midi.is_file() {
            return;
        }
        let mut app = StudioApp::new(Host::new(), Some(root), Some(book), None, None, None);
        app.begin_midi_import();
        app.pending = None;
        let bytes = std::fs::read(&midi).expect("sample midi");
        let ctx = eframe::egui::Context::default();
        crate::theme::install(&ctx);
        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input.clone(), |ui| {
            app.midi_import_window(ui.ctx());
        });
        output.textures_delta.clear();
        let instrument = app
            .instruments
            .iter()
            .find(|item| item.instrument.name == "52 Limonaire Fournier")
            .expect("limonaire");
        app.run_midi_import(
            &midi.display().to_string(),
            &bytes,
            instrument.instrument.scale.clone(),
            Some("52 Limonaire Fournier".into()),
            aprint_formats::MidiImportOptions {
                semitones: 0,
                fold_octaves: false,
                double_groups: Vec::new(),
            },
        );
        assert!(app.active_unmatched_count() > 0);
        {
            let book = app.host.active_book_mut().expect("book");
            let track = TrackIndex(0);
            book.add_hole(Hole::new(track, TimeUs(0), TimeUs(1_000_000)))
                .unwrap();
            book.add_hole(Hole::new(track, TimeUs(800_000), TimeUs(400_000)))
                .unwrap();
        }
        let mut output = ctx.run_ui(input, |ui| {
            app.side_panel(ui);
        });
        output.textures_delta.clear();
        assert!(app.active_unmatched_count() > 0);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_lua_tool_callback_keeps_the_studio_snapshot() {
        let root = aprint_repository::repository_data_dir();
        let mut app = StudioApp::new(Host::new(), Some(root.clone()), None, None, None, None);
        app.open_book_bytes(
            "tune.book",
            book_xml("52 Limonaire Fournier").as_bytes(),
            None,
        );
        let source = std::fs::read_to_string(root.join("tools/Punch.lua")).expect("Punch.lua");
        app.activate_lua_tool("Punch", &source);
        assert!(app.lua_tool.is_some(), "{}", app.status);
        let event = aprint_pipeline::ToolPointer {
            x_mm: 10.0,
            y_mm: 10.5,
            track: Some(0),
            start_us: Some(100_000),
            button: None,
            shift: false,
            ctrl: false,
            alt: false,
        };
        let started = std::time::Instant::now();
        for _ in 0..12 {
            app.lua_call(|tool, scale| tool.mouse_moved(&event, scale))
                .expect("moved");
            app.refresh_lua_paint();
        }
        let elapsed = started.elapsed();
        assert!(
            elapsed < std::time::Duration::from_millis(500),
            "12 Lua callbacks took {elapsed:?}"
        );
        assert_eq!(app.lua_overlays.len(), 1);
        let session = app.lua_session.as_ref().expect("session");
        let binding = session.lock().unwrap_or_else(|err| err.into_inner());
        assert_eq!(
            aprint_pipeline::PipelineHost::repository(&*binding),
            Some(root)
        );
        assert!(
            aprint_pipeline::PipelineHost::instrument_names(&*binding)
                .iter()
                .any(|name| name == "52 Limonaire Fournier"),
            "instrument names were {:?}",
            aprint_pipeline::PipelineHost::instrument_names(&*binding)
        );
    }
}
