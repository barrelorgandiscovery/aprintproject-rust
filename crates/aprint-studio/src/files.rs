//! File dialogs and file reads that must not run on the interface thread.
//!
//! `rfd`'s synchronous dialog blocks until the portal closes. Called from
//! `StudioApp::ui`, that blocks the winit loop, so the compositor stops
//! getting a reply and reports the window as not responding. The dialog, the
//! read, and the book parse run on a worker. The interface thread only applies
//! the message on a later frame, and keeps answering the compositor.
//!
//! The browser build cannot block a frame either. It waits on a future and
//! delivers the same messages. Cancelling still sends [`Msg::Dismissed`].

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc,
};

use eframe::egui;

pub enum Msg {
    /// Book bytes the interface thread still has to parse. The browser has
    /// already read the file off the frame.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    BookBytes {
        name: String,
        bytes: Vec<u8>,
        path: Option<PathBuf>,
        chooser: bool,
    },
    /// A book parsed on a worker.
    #[cfg(not(target_arch = "wasm32"))]
    BookReady {
        name: String,
        book: Box<aprint_kernel::Book>,
        path: Option<PathBuf>,
        chooser: bool,
    },
    Midi {
        name: String,
        bytes: Vec<u8>,
        chooser: bool,
    },
    /// The browser finished writing the book.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    Saved {
        name: String,
        path: Option<PathBuf>,
        as_2010: bool,
        chooser: bool,
    },
    /// The desktop save dialog picked a path. The interface thread writes the
    /// book that is open when this arrives, then marks that book saved.
    #[cfg(not(target_arch = "wasm32"))]
    SaveTo {
        path: PathBuf,
        as_2010: bool,
    },
    /// An export path is chosen. The file is still being written.
    ///
    /// `progress` is thousandths done, from 0 to 1000, for WAV, Ogg, and a movie.
    /// A PDF has no count, so it stays empty. `cancel` stops that same export.
    #[cfg(not(target_arch = "wasm32"))]
    Exporting {
        progress: Option<Arc<AtomicU32>>,
        cancel: Option<Arc<AtomicBool>>,
    },
    /// A WAV, Ogg, or movie file was written. `name` is the path.
    #[cfg(not(target_arch = "wasm32"))]
    Exported {
        name: String,
    },
    /// The export stopped before the file was written.
    #[cfg(not(target_arch = "wasm32"))]
    Cancelled,
    #[cfg(not(target_arch = "wasm32"))]
    Folder(PathBuf),
    Failed {
        message: String,
        chooser: bool,
    },
    /// The chooser closed without a file.
    Dismissed,
}

impl Msg {
    pub fn closes_chooser(&self) -> bool {
        match self {
            Msg::BookBytes { chooser, .. }
            | Msg::Midi { chooser, .. }
            | Msg::Saved { chooser, .. }
            | Msg::Failed { chooser, .. } => *chooser,
            #[cfg(not(target_arch = "wasm32"))]
            Msg::BookReady { chooser, .. } => *chooser,
            #[cfg(not(target_arch = "wasm32"))]
            Msg::SaveTo { .. } | Msg::Folder(_) | Msg::Exported { .. } | Msg::Cancelled => true,
            #[cfg(not(target_arch = "wasm32"))]
            Msg::Exporting { .. } => false,
            Msg::Dismissed => true,
        }
    }
}

pub struct Port {
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

impl Port {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx }
    }

    pub fn sender(&self) -> Sender<Msg> {
        self.tx.clone()
    }

    pub fn try_recv(&self) -> Option<Msg> {
        self.rx.try_recv().ok()
    }
}

/// How a book is written, and which title the chooser shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookSaveKind {
    /// Current format. The chooser title is "Save book".
    Current,
    /// Current format, under a name the person picks.
    As,
    /// The 2010 namespace.
    As2010,
}

impl BookSaveKind {
    pub fn as_2010(self) -> bool {
        matches!(self, Self::As2010)
    }

    fn dialog_title(self) -> &'static str {
        let text = crate::i18n::t();
        match self {
            Self::Current => text.dialog_save_book,
            Self::As => text.dialog_save_as,
            Self::As2010 => text.dialog_save_2010,
        }
    }
}

/// Books are XML on disk, with the `.book` extension used by APrint Studio.
pub(crate) fn ensure_book_extension(path: PathBuf) -> PathBuf {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("book") => path,
        _ => {
            let mut name = path.into_os_string();
            name.push(".book");
            PathBuf::from(name)
        }
    }
}

/// A book dropped onto the page. The browser reads it after this frame.
#[cfg(target_arch = "wasm32")]
pub fn begin_dropped_book(ctx: &egui::Context, tx: Sender<Msg>, name: String, file: web_sys::File) {
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let msg = match read_dropped(file).await {
            Ok(bytes) => Msg::BookBytes {
                name,
                bytes,
                path: None,
                chooser: false,
            },
            Err(err) => Msg::Failed {
                message: crate::i18n::fill(
                    crate::i18n::t().could_not_open,
                    &[("name", &name), ("err", &err)],
                ),
                chooser: false,
            },
        };
        deliver(&ctx, &tx, msg);
    });
}

#[cfg(target_arch = "wasm32")]
async fn read_dropped(file: web_sys::File) -> Result<Vec<u8>, String> {
    if file.size() > f64::from(u32::MAX) {
        return Err(format!(
            "File is too large: browser file reads are limited to {} bytes",
            u32::MAX
        ));
    }
    let buffer = wasm_bindgen_futures::JsFuture::from(file.array_buffer())
        .await
        .map_err(|err| format!("{err:?}"))?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

#[cfg(target_arch = "wasm32")]
pub fn begin_open_book(ctx: &egui::Context, tx: Sender<Msg>) {
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let Some(handle) = rfd::AsyncFileDialog::new()
            .set_title(crate::i18n::t().dialog_open_book)
            .add_filter(crate::i18n::t().filter_book, &["book"])
            .pick_file()
            .await
        else {
            deliver(&ctx, &tx, Msg::Dismissed);
            return;
        };
        let name = handle.file_name();
        let bytes = handle.read().await;
        deliver(
            &ctx,
            &tx,
            Msg::BookBytes {
                name,
                bytes,
                path: None,
                chooser: true,
            },
        );
    });
}

#[cfg(target_arch = "wasm32")]
pub fn begin_import_midi(ctx: &egui::Context, tx: Sender<Msg>) {
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let Some(handle) = rfd::AsyncFileDialog::new()
            .set_title(crate::i18n::t().dialog_import_midi)
            .add_filter("MIDI", &["mid", "midi", "kar"])
            .pick_file()
            .await
        else {
            deliver(&ctx, &tx, Msg::Dismissed);
            return;
        };
        let name = handle.file_name();
        let bytes = handle.read().await;
        deliver(
            &ctx,
            &tx,
            Msg::Midi {
                name,
                bytes,
                chooser: true,
            },
        );
    });
}

#[cfg(target_arch = "wasm32")]
pub fn begin_save(
    ctx: &egui::Context,
    tx: Sender<Msg>,
    xml: String,
    suggested: String,
    kind: BookSaveKind,
) {
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let as_2010 = kind.as_2010();
        let Some(handle) = rfd::AsyncFileDialog::new()
            .set_title(kind.dialog_title())
            .add_filter(crate::i18n::t().filter_book, &["book"])
            .set_file_name(&suggested)
            .save_file()
            .await
        else {
            deliver(&ctx, &tx, Msg::Dismissed);
            return;
        };
        let name = {
            let raw = handle.file_name();
            if raw.is_empty() {
                suggested
            } else {
                raw
            }
        };
        let msg = match handle.write(xml.as_bytes()).await {
            Ok(()) => Msg::Saved {
                name,
                path: None,
                as_2010,
                chooser: true,
            },
            Err(err) => Msg::Failed {
                message: crate::i18n::fill(
                    crate::i18n::t().could_not_save,
                    &[("err", &err.to_string())],
                ),
                chooser: true,
            },
        };
        deliver(&ctx, &tx, msg);
    });
}

#[cfg(target_arch = "wasm32")]
fn deliver(ctx: &egui::Context, tx: &Sender<Msg>, msg: Msg) {
    let _ = tx.send(msg);
    ctx.request_repaint();
}

/// Opens the book chooser on a worker. The parent handle is copied first, on
/// the interface thread, so the portal dialog stays attached to this window.
#[cfg(not(target_arch = "wasm32"))]
pub fn begin_open_book(ctx: &egui::Context, parent: &eframe::Frame, tx: Sender<Msg>) {
    let text = crate::i18n::t();
    let dialog = rfd::FileDialog::new()
        .set_title(text.dialog_open_book)
        .add_filter(text.filter_book, &["book"])
        .set_parent(parent);
    spawn_work(ctx.clone(), tx, chooser_failed, move || {
        let dialog = starting_in(dialog, crate::preferences::last_book_folder());
        match dialog.pick_file() {
            Some(path) => {
                crate::preferences::update(|edit| edit.set_last_book_folder_of(&path));
                load_book(path, true)
            }
            None => Msg::Dismissed,
        }
    });
}

/// Opens the chooser in `folder`. With none, the system picks the folder.
#[cfg(not(target_arch = "wasm32"))]
fn starting_in(dialog: rfd::FileDialog, folder: Option<PathBuf>) -> rfd::FileDialog {
    match folder {
        Some(folder) => dialog.set_directory(folder),
        None => dialog,
    }
}

/// Reads and parses a book the user already named: a drop, or a book written
/// by the capture window. No chooser is involved.
#[cfg(not(target_arch = "wasm32"))]
pub fn begin_read_book(ctx: &egui::Context, tx: Sender<Msg>, path: PathBuf) {
    let name = path.display().to_string();
    spawn_work(
        ctx.clone(),
        tx,
        move |err| Msg::Failed {
            message: crate::i18n::fill(
                crate::i18n::t().could_not_open,
                &[("name", &name), ("err", err)],
            ),
            chooser: false,
        },
        move || load_book(path, false),
    );
}

#[cfg(not(target_arch = "wasm32"))]
pub fn begin_save_dialog(
    ctx: &egui::Context,
    parent: &eframe::Frame,
    tx: Sender<Msg>,
    suggested: String,
    kind: BookSaveKind,
) {
    let text = crate::i18n::t();
    let dialog = rfd::FileDialog::new()
        .set_title(kind.dialog_title())
        .add_filter(text.filter_book, &["book"])
        .set_file_name(suggested)
        .set_parent(parent);
    spawn_work(ctx.clone(), tx, chooser_failed, move || {
        let dialog = starting_in(dialog, crate::preferences::last_book_folder());
        match dialog.save_file() {
            Some(path) => {
                crate::preferences::update(|edit| edit.set_last_book_folder_of(&path));
                Msg::SaveTo {
                    path: ensure_book_extension(path),
                    as_2010: kind.as_2010(),
                }
            }
            None => Msg::Dismissed,
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub fn begin_open_folder(ctx: &egui::Context, parent: &eframe::Frame, tx: Sender<Msg>) {
    let dialog = rfd::FileDialog::new()
        .set_title(crate::i18n::t().dialog_folder)
        .set_parent(parent);
    spawn_work(ctx.clone(), tx, chooser_failed, move || {
        match dialog.pick_folder() {
            Some(path) => Msg::Folder(path),
            None => Msg::Dismissed,
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub fn begin_import_midi(ctx: &egui::Context, parent: &eframe::Frame, tx: Sender<Msg>) {
    let dialog = rfd::FileDialog::new()
        .set_title(crate::i18n::t().dialog_import_midi)
        .add_filter("MIDI", &["mid", "midi", "kar"])
        .set_parent(parent);
    spawn_work(ctx.clone(), tx, chooser_failed, move || {
        let dialog = starting_in(dialog, crate::preferences::last_midi_folder());
        let Some(path) = dialog.pick_file() else {
            return Msg::Dismissed;
        };
        crate::preferences::update(|edit| edit.set_last_midi_folder_of(&path));
        let name = path.display().to_string();
        match std::fs::read(&path) {
            Ok(bytes) => Msg::Midi {
                name,
                bytes,
                chooser: true,
            },
            Err(err) => Msg::Failed {
                message: crate::i18n::fill(
                    crate::i18n::t().could_not_open,
                    &[("name", &name), ("err", &err.to_string())],
                ),
                chooser: true,
            },
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn chooser_failed(err: &str) -> Msg {
    Msg::Failed {
        message: crate::i18n::fill(
            crate::i18n::t().could_not_start_file_window,
            &[("err", err)],
        ),
        chooser: true,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn load_book(path: PathBuf, chooser: bool) -> Msg {
    let name = path.display().to_string();
    let fail = |message: String| Msg::Failed { message, chooser };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(err) => {
            return fail(crate::i18n::fill(
                crate::i18n::t().could_not_open,
                &[("name", &name), ("err", &err.to_string())],
            ));
        }
    };
    let Some(text) = std::str::from_utf8(&bytes).ok() else {
        return fail(crate::i18n::fill(
            crate::i18n::t().could_not_open_utf8,
            &[("name", &name)],
        ));
    };
    match aprint_formats::read_book(text) {
        Ok(book) => Msg::BookReady {
            name,
            book: Box::new(book),
            path: Some(path),
            chooser,
        },
        Err(err) => fail(crate::i18n::fill(
            crate::i18n::t().could_not_open,
            &[("name", &name), ("err", &err.to_string())],
        )),
    }
}

/// What `begin_export` writes. The book and the sound are captured when the
/// command is chosen, so a later edit does not change the file.
#[cfg(not(target_arch = "wasm32"))]
pub enum ExportKind {
    Wav,
    Ogg,
    Movie(aprint_video::MovieOptions),
    Pdf(aprint_print::PrintOptions),
}

/// Asks for a path, then writes the WAV, Ogg, movie, or PDF on this worker.
///
/// [`Msg::Exporting`] is sent after the path is chosen and before the encode,
/// so the window can say that it is writing. [`Msg::Dismissed`] is the cancel.
#[cfg(not(target_arch = "wasm32"))]
pub fn begin_export(
    ctx: &egui::Context,
    parent: &eframe::Frame,
    tx: Sender<Msg>,
    book: aprint_kernel::Book,
    soundfont: Option<Vec<u8>>,
    stem: String,
    kind: ExportKind,
) {
    let text = crate::i18n::t();
    let (title, extension, suggested) = match &kind {
        ExportKind::Wav => (text.dialog_export_wav, "wav", format!("{stem}.wav")),
        ExportKind::Ogg => (text.dialog_export_ogg, "ogg", format!("{stem}.ogg")),
        ExportKind::Movie(_) => (text.dialog_export_movie, "mp4", format!("{stem}.mp4")),
        ExportKind::Pdf(_) => (text.dialog_export_pdf, "pdf", format!("{stem}.pdf")),
    };
    let mut dialog = rfd::FileDialog::new()
        .set_title(title)
        .set_file_name(suggested)
        .set_parent(parent);
    dialog = match &kind {
        ExportKind::Wav => dialog.add_filter(text.filter_wav, &[extension]),
        ExportKind::Ogg => dialog.add_filter(text.filter_ogg, &[extension]),
        ExportKind::Movie(_) => dialog
            .add_filter(text.filter_mp4, &["mp4"])
            .add_filter(text.filter_mov, &["mov"]),
        ExportKind::Pdf(_) => dialog.add_filter(text.filter_pdf, &[extension]),
    };
    let ctx_for_job = ctx.clone();
    let tx_for_job = tx.clone();
    let started = std::thread::Builder::new()
        .name("export".into())
        .spawn(move || {
            let dialog = starting_in(dialog, crate::preferences::last_export_folder());
            let Some(path) = dialog.save_file() else {
                let _ = tx_for_job.send(Msg::Dismissed);
                ctx_for_job.request_repaint();
                return;
            };
            crate::preferences::update(|edit| edit.set_last_export_folder_of(&path));
            let path = match &kind {
                ExportKind::Movie(_) => ensure_movie_extension(path),
                _ => ensure_extension(path, extension),
            };
            let tracked = !matches!(kind, ExportKind::Pdf(_));
            let progress = tracked.then(|| Arc::new(AtomicU32::new(0)));
            let cancel = tracked.then(|| Arc::new(AtomicBool::new(false)));
            let _ = tx_for_job.send(Msg::Exporting {
                progress: progress.clone(),
                cancel: cancel.clone(),
            });
            ctx_for_job.request_repaint();
            let msg = match write_export(
                &path,
                &book,
                soundfont.as_deref(),
                &kind,
                progress.as_deref(),
                cancel.as_deref(),
            ) {
                Ok(()) => Msg::Exported {
                    name: path.display().to_string(),
                },
                Err(ExportError::Cancelled) => Msg::Cancelled,
                Err(ExportError::Failed(err)) => Msg::Failed {
                    message: crate::i18n::fill(crate::i18n::t().could_not_export, &[("err", &err)]),
                    chooser: true,
                },
            };
            let _ = tx_for_job.send(msg);
            ctx_for_job.request_repaint();
        });
    if let Err(err) = started {
        let _ = tx.send(chooser_failed(&err.to_string()));
        ctx.request_repaint();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn ensure_movie_extension(path: PathBuf) -> PathBuf {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("mp4") || ext.eq_ignore_ascii_case("mov") => path,
        _ => ensure_extension(path, "mp4"),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn ensure_extension(path: PathBuf, extension: &str) -> PathBuf {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case(extension) => path,
        _ => {
            let mut name = path.into_os_string();
            name.push(".");
            name.push(extension);
            PathBuf::from(name)
        }
    }
}

/// The last slice of the bar is the copy onto disk. The rest is the encode.
#[cfg(not(target_arch = "wasm32"))]
const EXPORT_DISK: f32 = 0.02;
/// Share of the encode spent rendering sound before the picture of a movie.
#[cfg(not(target_arch = "wasm32"))]
const MOVIE_SOUND: f32 = 0.2;

#[cfg(not(target_arch = "wasm32"))]
fn stage(slot: Option<&AtomicU32>, start: f32, end: f32, local: f32) {
    let Some(slot) = slot else {
        return;
    };
    let fraction = start + (end - start) * local.clamp(0.0, 1.0);
    let units = (fraction.clamp(0.0, 1.0) * 1000.0).round() as u32;
    slot.store(units.min(1000), Ordering::Relaxed);
}

#[cfg(not(target_arch = "wasm32"))]
fn stopped(cancel: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|flag| flag.load(Ordering::Relaxed))
}

#[cfg(not(target_arch = "wasm32"))]
enum ExportError {
    Failed(String),
    Cancelled,
}

/// Writes one export to `path`. The agent catalog uses this without a file dialog.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_export_file(
    path: &std::path::Path,
    book: &aprint_kernel::Book,
    soundfont: Option<&[u8]>,
    kind: &ExportKind,
    progress: Option<&AtomicU32>,
    cancel: Option<&AtomicBool>,
) -> Result<(), String> {
    write_export(path, book, soundfont, kind, progress, cancel).map_err(|err| match err {
        ExportError::Failed(message) => message,
        ExportError::Cancelled => "export cancelled".into(),
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn write_export(
    path: &std::path::Path,
    book: &aprint_kernel::Book,
    soundfont: Option<&[u8]>,
    kind: &ExportKind,
    progress: Option<&AtomicU32>,
    cancel: Option<&AtomicBool>,
) -> Result<(), ExportError> {
    let ahead = 1.0 - EXPORT_DISK;
    let bytes = match kind {
        ExportKind::Wav => aprint_playback::render_wav_with(book, soundfont, &mut |fraction| {
            stage(progress, 0.0, ahead, fraction);
            !stopped(cancel)
        })
        .map_err(play_error)?,
        ExportKind::Ogg => aprint_playback::render_ogg_with(book, soundfont, &mut |fraction| {
            stage(progress, 0.0, ahead, fraction);
            !stopped(cancel)
        })
        .map_err(play_error)?,
        ExportKind::Movie(options) => {
            let extension = path
                .extension()
                .and_then(|ext| ext.to_str())
                .and_then(aprint_video::MovieFile::from_extension)
                .ok_or_else(|| ExportError::Failed("export a .mp4 or a .mov".to_string()))?;
            let sound_end = MOVIE_SOUND * ahead;
            let pcm = aprint_playback::render_pcm_with(book, soundfont, &mut |fraction| {
                stage(progress, 0.0, sound_end, fraction);
                !stopped(cancel)
            })
            .map_err(play_error)?;
            aprint_video::export_for_with(
                book,
                &pcm,
                aprint_playback::SAMPLE_RATE,
                options,
                extension,
                &mut |fraction| {
                    stage(progress, sound_end, ahead, fraction);
                    !stopped(cancel)
                },
            )
            .map_err(video_error)?
        }
        ExportKind::Pdf(options) => aprint_print::export_pdf(book, options)
            .map_err(|err| ExportError::Failed(err.to_string()))?,
    };
    if stopped(cancel) {
        return Err(ExportError::Cancelled);
    }
    write_bytes(path, &bytes, cancel, &mut |fraction| {
        stage(progress, ahead, 1.0, fraction);
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn play_error(err: aprint_playback::PlayError) -> ExportError {
    match err {
        aprint_playback::PlayError::Cancelled => ExportError::Cancelled,
        other => ExportError::Failed(other.to_string()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn video_error(err: aprint_video::VideoError) -> ExportError {
    match err {
        aprint_video::VideoError::Cancelled => ExportError::Cancelled,
        other => ExportError::Failed(other.to_string()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn write_bytes(
    path: &std::path::Path,
    bytes: &[u8],
    cancel: Option<&AtomicBool>,
    progress: &mut dyn FnMut(f32),
) -> Result<(), ExportError> {
    use std::io::Write;
    let mut file =
        std::fs::File::create(path).map_err(|err| ExportError::Failed(err.to_string()))?;
    let total = bytes.len().max(1);
    let mut written = 0usize;
    for piece in bytes.chunks(256 * 1024) {
        if stopped(cancel) {
            drop(file);
            let _ = std::fs::remove_file(path);
            return Err(ExportError::Cancelled);
        }
        file.write_all(piece)
            .map_err(|err| ExportError::Failed(err.to_string()))?;
        written += piece.len();
        progress(written as f32 / total as f32);
    }
    file.flush()
        .map_err(|err| ExportError::Failed(err.to_string()))?;
    progress(1.0);
    Ok(())
}

/// Runs `job` off the interface thread and wakes the window when it finishes.
/// `fail` runs on the interface thread when the worker cannot be started.
#[cfg(not(target_arch = "wasm32"))]
fn spawn_work(
    ctx: egui::Context,
    tx: Sender<Msg>,
    fail: impl FnOnce(&str) -> Msg,
    job: impl FnOnce() -> Msg + Send + 'static,
) {
    let ctx_for_job = ctx.clone();
    let tx_for_job = tx.clone();
    let started = std::thread::Builder::new()
        .name("file-dialog".into())
        .spawn(move || {
            let msg = job();
            let _ = tx_for_job.send(msg);
            ctx_for_job.request_repaint();
        });
    if let Err(err) = started {
        let _ = tx.send(fail(&err.to_string()));
        ctx.request_repaint();
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::{
        ensure_book_extension, ensure_extension, ensure_movie_extension, load_book, stage, Msg,
    };
    use aprint_kernel::{Book, Mm, ScaleBuilder, TrackDef};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn book_xml() -> String {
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
        let book = Book::new(scale, "tune");
        aprint_formats::write_book(&book).expect("xml")
    }

    #[test]
    fn load_book_parses_off_the_caller() {
        let dir =
            std::env::temp_dir().join(format!("aprint-studio-load-{}-book", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        let path = dir.join("tune.book");
        std::fs::write(&path, book_xml()).expect("write");

        match load_book(path.clone(), true) {
            Msg::BookReady {
                name,
                book,
                path: loaded,
                chooser,
            } => {
                assert_eq!(book.title(), "tune");
                assert_eq!(name, path.display().to_string());
                assert_eq!(loaded.as_deref(), Some(path.as_path()));
                assert!(chooser);
            }
            Msg::Failed { message, .. } => panic!("{message}"),
            Msg::Dismissed => panic!("dismissed"),
            _ => panic!("unexpected message"),
        }

        let missing = dir.join("missing.book");
        match load_book(missing.clone(), false) {
            Msg::Failed {
                message, chooser, ..
            } => {
                assert!(!chooser);
                assert!(
                    message.contains(&missing.display().to_string()),
                    "{message}"
                );
            }
            _ => panic!("missing file should fail"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_extension_is_added_once() {
        assert_eq!(
            ensure_extension(PathBuf::from("tune"), "ogg"),
            PathBuf::from("tune.ogg")
        );
        assert_eq!(
            ensure_extension(PathBuf::from("tune.OGG"), "ogg"),
            PathBuf::from("tune.OGG")
        );
        assert_eq!(
            ensure_extension(PathBuf::from("tune.wav"), "mov"),
            PathBuf::from("tune.wav.mov")
        );
        assert_eq!(
            ensure_movie_extension(PathBuf::from("tune")),
            PathBuf::from("tune.mp4")
        );
        assert_eq!(
            ensure_movie_extension(PathBuf::from("tune.MOV")),
            PathBuf::from("tune.MOV")
        );
        assert_eq!(
            ensure_movie_extension(PathBuf::from("tune.mp4")),
            PathBuf::from("tune.mp4")
        );
    }

    #[test]
    fn book_extension_is_added_once() {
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
    fn export_stage_moves_within_its_share() {
        let slot = AtomicU32::new(0);
        stage(Some(&slot), 0.25, 0.75, 0.0);
        assert_eq!(slot.load(Ordering::Relaxed), 250);
        stage(Some(&slot), 0.25, 0.75, 1.0);
        assert_eq!(slot.load(Ordering::Relaxed), 750);
        stage(Some(&slot), 0.75, 1.0, 1.0);
        assert_eq!(slot.load(Ordering::Relaxed), 1000);
        stage(None, 0.0, 1.0, 1.0);
    }
}
