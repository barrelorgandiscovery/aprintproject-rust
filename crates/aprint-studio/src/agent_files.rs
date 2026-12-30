//! Books an agent names by file, and the jobs that write files.
//!
//! Child of `studio`, next to `agent_desk`. A book read here is never opened,
//! so the tabs of the person stay as they are. An export runs on a worker and
//! the window keeps drawing.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use aprint_host::{music_json, AgentReply};
use aprint_kernel::Book;
use aprint_repository::{InstalledInstrument, Library};
use serde_json::{json, Value};

use super::agent_desk::{
    book_json, export_extension, export_path, holes_json, movie_options, pdf_options, scale_json,
};
use super::agent_facts::{check_rows, summary};
use super::{bank_of, InstrumentNote, StudioApp};
use crate::files::ExportKind;

/// An export of the open book answers when the file is written, or after this
/// time with the job number. A caller gives up after 120 seconds.
const EXPORT_WAIT: Duration = Duration::from_secs(45);

/// Finished jobs `query` `jobs` still lists.
const KEPT_JOBS: usize = 20;

// ---- books read from files

/// Reads a book without opening it.
pub(super) fn read_book_file(path: &Path) -> Result<Book, String> {
    let text = std::fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
    aprint_formats::read_book(&text).map_err(|err| format!("{}: {err}", path.display()))
}

/// `args.files`: book files, and folders that stand for the books they hold.
fn listed_books(args: &Value) -> Result<Vec<PathBuf>, String> {
    let Some(rows) = args.get("files").filter(|value| !value.is_null()) else {
        return Ok(Vec::new());
    };
    let rows = rows
        .as_array()
        .ok_or("files is a list of .book files or folders")?;
    let mut found = Vec::new();
    for row in rows {
        let path = PathBuf::from(
            row.as_str()
                .ok_or("files is a list of .book files or folders")?,
        );
        if path.is_dir() {
            let mut inside: Vec<_> = std::fs::read_dir(&path)
                .map_err(|err| format!("{}: {err}", path.display()))?
                .filter_map(|entry| Some(entry.ok()?.path()))
                .filter(|path| path.is_file() && is_book(path))
                .collect();
            if inside.is_empty() {
                return Err(format!("{} holds no .book file", path.display()));
            }
            inside.sort();
            found.extend(inside);
        } else if path.is_file() {
            found.push(path);
        } else {
            return Err(format!("{} is not a file or a folder", path.display()));
        }
    }
    let mut seen = HashSet::new();
    found.retain(|path| seen.insert(path.clone()));
    if found.is_empty() {
        return Err("files is empty".into());
    }
    Ok(found)
}

fn is_book(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("book"))
}

/// Whether a query names its books by file. It then needs no window state and
/// can be answered away from the UI thread.
pub(super) fn reads_files(target: &str, args: &Value) -> bool {
    matches!(target, "book" | "scale" | "holes" | "music" | "checks")
        && ["path", "files"]
            .iter()
            .any(|key| args.get(key).is_some_and(|value| !value.is_null()))
}

/// The answer to a query for which [`reads_files`] is true.
pub(super) fn query_files(target: &str, args: &Value) -> AgentReply {
    match file_answer(target, args) {
        Ok(body) => AgentReply::ok(body),
        Err(err) => AgentReply::err(err),
    }
}

fn file_answer(target: &str, args: &Value) -> Result<Value, String> {
    if args.get("files").is_some_and(|value| !value.is_null()) {
        if target != "checks" {
            return Err(format!("query {target} takes path, one .book file"));
        }
        return Ok(check_files(&listed_books(args)?));
    }
    let path = args
        .get("path")
        .and_then(Value::as_str)
        .ok_or("path is one .book file")?;
    let book = read_book_file(Path::new(path))?;
    let mut body = match target {
        "book" => book_json(&book, false),
        "scale" => scale_json(&book),
        "holes" => holes_json(&book, args, None)?,
        "music" => music_json(&book, args),
        _ => checks_json(&book),
    };
    if let Some(body) = body.as_object_mut() {
        body.insert("path".into(), json!(path));
    }
    Ok(body)
}

/// Every finding of the checkers on one book.
pub(super) fn checks_json(book: &Book) -> Value {
    json!({
        "length_us": book.length_us().0,
        "issues": check_rows(book),
    })
}

/// One line for each file: its holes, and the findings counted by kind.
fn check_files(paths: &[PathBuf]) -> Value {
    let mut unreadable = 0;
    let rows: Vec<Value> = paths
        .iter()
        .map(|path| {
            let mut row = match read_book_file(path) {
                Ok(book) => {
                    let mut row = summary(&book);
                    row["title"] = json!(book.title());
                    row
                }
                Err(err) => {
                    unreadable += 1;
                    json!({ "error": err })
                }
            };
            row["path"] = json!(path.display().to_string());
            row
        })
        .collect();
    json!({ "count": rows.len(), "unreadable": unreadable, "files": rows })
}

// ---- jobs

/// Files an agent asked for, written one after the other on a worker.
#[derive(Default)]
pub(super) struct Jobs {
    last: u64,
    list: Vec<Job>,
}

struct Job {
    id: u64,
    kind: String,
    outputs: Vec<PathBuf>,
    /// Thousandths of the file being written.
    progress: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
    rows: Arc<Mutex<Vec<Value>>>,
    worker: JoinHandle<()>,
    /// The caller still waiting for the file, and until when.
    waiting: Option<(Sender<AgentReply>, Instant)>,
    announced: bool,
}

impl Job {
    fn running(&self) -> bool {
        !self.worker.is_finished()
    }

    fn rows(&self) -> Vec<Value> {
        match self.rows.lock() {
            Ok(rows) => rows.clone(),
            Err(poison) => poison.into_inner().clone(),
        }
    }

    fn body(&self, with_files: bool) -> Value {
        let running = self.running();
        let rows = self.rows();
        let failed = rows.iter().filter(|row| row.get("error").is_some()).count();
        let mut body = json!({
            "job": self.id,
            "kind": self.kind,
            "running": running,
            "total": self.outputs.len(),
            "written": rows.len() - failed,
            "failed": failed,
        });
        if running {
            body["percent_of_current"] = json!(self.progress.load(Ordering::Relaxed) / 10);
        } else {
            body["cancelled"] = json!(self.cancel.load(Ordering::Relaxed));
            body["not_done"] = json!(self.outputs.len() - rows.len());
        }
        if with_files {
            body["files"] = json!(rows);
        }
        body
    }

    /// The answer to the caller that waited for the open book.
    fn single_reply(&self) -> AgentReply {
        match self.rows().first() {
            Some(row) => match row.get("error").and_then(Value::as_str) {
                Some(err) => AgentReply::err(err),
                None => {
                    let mut row = row.clone();
                    row["job"] = json!(self.id);
                    AgentReply::ok(row)
                }
            },
            None => AgentReply::err("the export stopped before it wrote the file"),
        }
    }
}

enum Source {
    Open(Box<Book>, Sound),
    File(PathBuf),
}

struct Task {
    source: Source,
    out: PathBuf,
}

enum Work {
    Export(ExportKind),
    Midi,
    Save2010,
}

impl Work {
    fn sounds(&self) -> bool {
        matches!(
            self,
            Self::Export(ExportKind::Wav | ExportKind::Ogg | ExportKind::Movie(_))
        )
    }
}

/// What a sound export plays: the recordings of an instrument, or plain tones.
#[derive(Clone, Default)]
struct Sound {
    font: Option<Arc<Vec<u8>>>,
    instrument: Option<String>,
    /// Why there are no recordings.
    missing: Option<String>,
}

/// Finds the recordings for books that are not open. Keeps the last bank: the
/// books of one folder are usually for one organ.
struct Sounds {
    library: Option<Library>,
    instruments: Vec<InstalledInstrument>,
    last: Option<(String, Sound)>,
}

impl Sounds {
    fn of(&mut self, book: &Book) -> Sound {
        let name = book.meta().instrument_name.trim().to_string();
        if let Some((_, sound)) = self.last.as_ref().filter(|(last, _)| *last == name) {
            return sound.clone();
        }
        let sound = match self.load(&name) {
            Ok(font) => Sound {
                font: Some(Arc::new(font)),
                instrument: Some(name.clone()),
                missing: None,
            },
            Err(missing) => Sound {
                missing: Some(missing),
                ..Sound::default()
            },
        };
        self.last = Some((name, sound.clone()));
        sound
    }

    fn load(&self, name: &str) -> Result<Vec<u8>, String> {
        if name.is_empty() {
            return Err("the book names no instrument".into());
        }
        let library = self
            .library
            .as_ref()
            .ok_or("no instrument folder is open: run library.open")?;
        let installed = self
            .instruments
            .iter()
            .find(|item| item.instrument.name == name)
            .ok_or_else(|| format!("no instrument is named {name} in the open folder"))?;
        let font = library
            .read_soundfont(installed)
            .map_err(|err| err.to_string())?;
        if let Some(font) = font {
            return Ok(font);
        }
        let samples = library
            .read_samples(installed)
            .map_err(|err| err.to_string())?;
        bank_of(installed, &samples).ok_or_else(|| format!("{name} has no recordings"))
    }
}

fn run_task(
    task: Task,
    work: &Work,
    sounds: &mut Sounds,
    progress: &AtomicU32,
    cancel: &AtomicBool,
) -> Result<Value, String> {
    let (book, sound) = match task.source {
        Source::Open(book, sound) => (*book, sound),
        Source::File(path) => {
            let book = read_book_file(&path)?;
            let sound = if work.sounds() {
                sounds.of(&book)
            } else {
                Sound::default()
            };
            (book, sound)
        }
    };
    let out = &task.out;
    let write = |bytes: Vec<u8>| {
        std::fs::write(out, bytes).map_err(|err| format!("{}: {err}", out.display()))
    };
    match work {
        Work::Export(kind) => crate::files::write_export_file(
            out,
            &book,
            sound.font.as_ref().map(|font| font.as_slice()),
            kind,
            Some(progress),
            Some(cancel),
        )?,
        Work::Midi => write(aprint_formats::export_midi(&book).map_err(|err| err.to_string())?)?,
        Work::Save2010 => write(
            aprint_formats::write_book_2010(&book)
                .map_err(|err| err.to_string())?
                .into_bytes(),
        )?,
    }
    let mut row = json!({
        "exported": true,
        "title": book.title(),
        "instrument": book.meta().instrument_name,
        "length_us": book.length_us().0,
        "holes": book.hole_count(),
    });
    if work.sounds() {
        row["sound"] = match &sound.instrument {
            Some(name) if sound.font.is_some() => {
                json!({ "source": "recordings", "instrument": name })
            }
            _ => json!({
                "source": "plain tones",
                "why": sound.missing.unwrap_or_else(|| "no instrument is loaded".into()),
            }),
        };
    }
    Ok(row)
}

impl StudioApp {
    /// Writes the open book, or `args.files`, on a worker. Answers with the job.
    pub(super) fn cmd_export(&mut self, args: &Value, kind: &str) -> AgentReply {
        let work = match kind {
            "midi" => Work::Midi,
            "wav" => Work::Export(ExportKind::Wav),
            "ogg" => Work::Export(ExportKind::Ogg),
            "pdf" => Work::Export(ExportKind::Pdf(pdf_options(args))),
            "movie" => Work::Export(ExportKind::Movie(movie_options(args))),
            other => return AgentReply::err(format!("unknown export {other}")),
        };
        if work.sounds() {
            self.ensure_instrument_library();
        }
        let files = match listed_books(args) {
            Ok(files) => files,
            Err(err) => return AgentReply::err(err),
        };
        let started = if files.is_empty() {
            self.open_book_task(args, kind, &work)
                .map(|task| (vec![task], true))
        } else {
            export_extension(kind)
                .and_then(|extension| file_tasks(files, args, extension))
                .map(|tasks| (tasks, false))
        };
        match started {
            Ok((tasks, single)) => self.start_job(kind, work, tasks, single, args),
            Err(err) => AgentReply::err(err),
        }
    }

    /// Converts `args.files` to the 2010 format, into `args.folder`.
    pub(super) fn cmd_convert_2010(&mut self, args: &Value) -> AgentReply {
        if args.get("folder").and_then(Value::as_str).is_none() {
            return AgentReply::err(
                "book.save_2010 with files needs folder, where the 2010 books go",
            );
        }
        match listed_books(args).and_then(|files| file_tasks(files, args, "book")) {
            Ok(tasks) => self.start_job("book_2010", Work::Save2010, tasks, false, args),
            Err(err) => AgentReply::err(err),
        }
    }

    fn open_book_task(&mut self, args: &Value, kind: &str, work: &Work) -> Result<Task, String> {
        let mut sound = Sound::default();
        if work.sounds() {
            // The folder of instruments may have been opened after the book.
            if let InstrumentNote::Problem(why) = self.ensure_book_instrument() {
                sound.missing = Some(why);
            }
            sound.instrument = self.instrument_for.clone();
            sound.font = self.soundfont.clone().map(Arc::new);
        }
        let book = self.host.active_book().cloned().ok_or("no active book")?;
        let out = export_path(args, self.host.active_path(), &book, kind)?;
        Ok(Task {
            source: Source::Open(Box::new(book), sound),
            out,
        })
    }

    fn start_job(
        &mut self,
        kind: &str,
        work: Work,
        tasks: Vec<Task>,
        single: bool,
        args: &Value,
    ) -> AgentReply {
        let outputs: Vec<PathBuf> = tasks.iter().map(|task| task.out.clone()).collect();
        if let Some(job) = self
            .jobs
            .list
            .iter()
            .find(|job| job.running() && job.outputs.iter().any(|path| outputs.contains(path)))
        {
            return AgentReply::err(format!("job {} is already writing this file", job.id));
        }
        let existing: Vec<String> = outputs
            .iter()
            .filter(|path| path.exists())
            .map(|path| path.display().to_string())
            .collect();
        if !existing.is_empty() && args.get("confirm").and_then(Value::as_bool) != Some(true) {
            let mut body = json!({ "needs_confirm": true, "kind": kind });
            if single {
                body["path"] = json!(existing[0]);
            } else {
                body["existing"] = json!(existing);
            }
            return AgentReply::ok(body);
        }
        for folder in outputs.iter().filter_map(|path| path.parent()) {
            if !folder.as_os_str().is_empty() {
                if let Err(err) = std::fs::create_dir_all(folder) {
                    return AgentReply::err(format!("{}: {err}", folder.display()));
                }
            }
        }

        let progress = Arc::new(AtomicU32::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let rows = Arc::new(Mutex::new(Vec::new()));
        let mut sounds = Sounds {
            library: self
                .library
                .as_ref()
                .and_then(|library| Library::read(library.root()).ok()),
            instruments: self.instruments.clone(),
            last: None,
        };
        let kind_name = kind.to_string();
        let shared = (progress.clone(), cancel.clone(), rows.clone());
        let worker = std::thread::Builder::new()
            .name("agent-export".into())
            .spawn(move || {
                let (progress, cancel, rows) = shared;
                for task in tasks {
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    progress.store(0, Ordering::Relaxed);
                    let out = task.out.display().to_string();
                    let from = match &task.source {
                        Source::File(path) => Some(path.display().to_string()),
                        Source::Open(..) => None,
                    };
                    let mut row = run_task(task, &work, &mut sounds, &progress, &cancel)
                        .unwrap_or_else(|err| json!({ "error": err }));
                    row["path"] = json!(out);
                    row["kind"] = json!(kind_name);
                    if let Some(from) = from {
                        row["from"] = json!(from);
                    }
                    if let Ok(mut rows) = rows.lock() {
                        rows.push(row);
                    }
                }
            });
        let worker = match worker {
            Ok(worker) => worker,
            Err(err) => return AgentReply::err(err.to_string()),
        };
        self.jobs.last += 1;
        self.jobs.list.push(Job {
            id: self.jobs.last,
            kind: kind.to_string(),
            outputs,
            progress,
            cancel,
            rows,
            worker,
            waiting: None,
            announced: false,
        });
        self.status = crate::i18n::t().exporting.into();
        AgentReply::ok(json!({
            "job": self.jobs.last,
            "kind": kind,
            "running": true,
            "total": self.jobs.list.last().map_or(0, |job| job.outputs.len()),
            "note": "Files are still being written. query target jobs with this job number says when they are done.",
        }))
    }

    /// Keeps the caller of a single export until its file is written.
    pub(super) fn wait_for_job(&mut self, answer: AgentReply, reply: Sender<AgentReply>) {
        let id = answer.body.get("job").and_then(Value::as_u64);
        match self.jobs.list.iter_mut().find(|job| Some(job.id) == id) {
            Some(job) if answer.ok => job.waiting = Some((reply, Instant::now() + EXPORT_WAIT)),
            _ => {
                let _ = reply.send(answer);
            }
        }
    }

    /// Answers the callers whose file is written, and says so on the status line.
    pub(super) fn poll_jobs(&mut self) {
        let mut said = None;
        for job in &mut self.jobs.list {
            let running = job.running();
            if let Some((reply, until)) = job.waiting.take() {
                if !running {
                    let _ = reply.send(job.single_reply());
                } else if Instant::now() >= until {
                    let _ = reply.send(AgentReply::ok(job.body(false)));
                } else {
                    job.waiting = Some((reply, until));
                }
            }
            if !running && !job.announced {
                job.announced = true;
                said = Some((job.rows(), job.cancel.load(Ordering::Relaxed)));
            }
        }
        if let Some((rows, cancelled)) = said {
            let text = crate::i18n::t();
            let error = rows
                .iter()
                .find_map(|row| row.get("error").and_then(Value::as_str));
            let path = rows
                .last()
                .and_then(|row| row.get("path").and_then(Value::as_str));
            self.status = match (cancelled, error, path) {
                (true, ..) => text.export_cancelled.into(),
                (_, Some(err), _) => crate::i18n::fill(text.could_not_export, &[("err", err)]),
                (_, None, Some(path)) => crate::i18n::fill(text.exported_path, &[("path", path)]),
                _ => String::new(),
            };
        }
        let finished = self.jobs.list.iter().filter(|job| !job.running()).count();
        let mut extra = finished.saturating_sub(KEPT_JOBS);
        self.jobs.list.retain(|job| {
            let drop = extra > 0 && !job.running() && job.waiting.is_none() && job.announced;
            extra -= usize::from(drop);
            !drop
        });
    }

    /// `args.job` gives one job with its files. Without it, one line for each.
    pub(super) fn query_jobs(&self, args: &Value) -> AgentReply {
        match args.get("job").and_then(Value::as_u64) {
            Some(id) => match self.jobs.list.iter().find(|job| job.id == id) {
                Some(job) => AgentReply::ok(job.body(true)),
                None => AgentReply::err(format!("no job {id}")),
            },
            None => AgentReply::ok(json!({
                "jobs": self.jobs.list.iter().map(|job| job.body(false)).collect::<Vec<_>>(),
            })),
        }
    }

    /// Stops a job. The files already written stay.
    pub(super) fn cmd_job_cancel(&mut self, args: &Value) -> AgentReply {
        let id = args.get("job").and_then(Value::as_u64);
        match self.jobs.list.iter().find(|job| Some(job.id) == id) {
            Some(job) if job.running() => {
                job.cancel.store(true, Ordering::Relaxed);
                AgentReply::ok(json!({ "job": job.id, "stopping": true }))
            }
            Some(job) => AgentReply::err(format!("job {} is already finished", job.id)),
            None => AgentReply::err("job.cancel needs args.job, a number from query jobs"),
        }
    }

    /// Stops every job and waits for the workers to put their file away.
    pub(super) fn stop_jobs(&mut self) {
        for job in &self.jobs.list {
            job.cancel.store(true, Ordering::Relaxed);
        }
        for job in self.jobs.list.drain(..) {
            let _ = job.worker.join();
        }
    }
}

/// One output for each file: beside it, or in `args.folder`.
fn file_tasks(files: Vec<PathBuf>, args: &Value, extension: &str) -> Result<Vec<Task>, String> {
    if args.get("path").is_some_and(|value| !value.is_null()) {
        return Err("files writes several files: give folder, not path".into());
    }
    let folder = args
        .get("folder")
        .and_then(Value::as_str)
        .map(PathBuf::from);
    let mut seen = HashSet::new();
    files
        .into_iter()
        .map(|file| {
            let mut out = match (&folder, file.file_name()) {
                (Some(folder), Some(name)) => folder.join(name),
                _ => file.clone(),
            };
            out.set_extension(extension);
            if same_file(&out, &file) {
                return Err(format!("{} would replace itself", file.display()));
            }
            if !seen.insert(out.clone()) {
                return Err(format!("two books would be written to {}", out.display()));
            }
            Ok(Task {
                source: Source::File(file),
                out,
            })
        })
        .collect()
}

fn same_file(one: &Path, two: &Path) -> bool {
    match (one.canonicalize(), two.canonicalize()) {
        (Ok(one), Ok(two)) => one == two,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use aprint_host::{AgentCall, AgentReply, Host};
    use aprint_kernel::{Book, Hole, Mm, ScaleBuilder, TimeUs, TrackDef, TrackIndex};
    use serde_json::{json, Value};

    use super::StudioApp;

    const ORGAN: &str = "52 Limonaire Fournier";

    /// A folder of its own for one test, removed at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("aprint-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("folder");
            Self(path)
        }

        fn book(&self, name: &str, title: &str, instrument: &str) -> String {
            let path = self.0.join(name);
            let xml = aprint_formats::write_book(&tune(title, instrument)).expect("xml");
            std::fs::write(&path, xml).expect("write");
            path.display().to_string()
        }

        fn path(&self, name: &str) -> String {
            self.0.join(name).display().to_string()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Two holes that overlap on one note, and one drum.
    fn tune(title: &str, instrument: &str) -> Book {
        let scale = ScaleBuilder::new("files")
            .width(Mm(40.0))
            .first_track_axis(Mm(10.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(4.0))
            .speed_mm_s(50.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 72,
                    pipe_stop_group: None,
                },
                TrackDef::Percussion {
                    midi: 38,
                    delay: None,
                    length: None,
                },
            ])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, title);
        book.meta_mut().instrument_name = instrument.into();
        for (track, start) in [(0, 0), (0, 200_000), (1, 0)] {
            book.add_hole(Hole {
                track: TrackIndex(track),
                start: TimeUs(start),
                length: TimeUs(300_000),
            })
            .expect("hole");
        }
        book
    }

    fn studio() -> StudioApp {
        let root = aprint_repository::repository_data_dir();
        StudioApp::new(Host::new(), Some(root), None, None, None, None)
    }

    fn ask(app: &mut StudioApp, call: AgentCall) -> AgentReply {
        let (tx, rx) = mpsc::channel();
        app.answer(call, tx);
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            app.poll_jobs();
            if let Ok(reply) = rx.recv_timeout(Duration::from_millis(5)) {
                return reply;
            }
            assert!(Instant::now() < end, "no answer");
        }
    }

    fn command(app: &mut StudioApp, id: &str, args: Value) -> AgentReply {
        ask(
            app,
            AgentCall::Command {
                id: id.into(),
                args,
            },
        )
    }

    fn query(app: &mut StudioApp, target: &str, args: Value) -> AgentReply {
        ask(
            app,
            AgentCall::Query {
                target: target.into(),
                args,
            },
        )
    }

    /// The job with its files, once it is over.
    fn finished(app: &mut StudioApp, started: &AgentReply) -> Value {
        assert!(started.ok, "{:?}", started.error);
        let job = started.body["job"].as_u64().expect("job");
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            let state = query(app, "jobs", json!({ "job": job }));
            if state.body["running"] == false {
                return state.body;
            }
            assert!(Instant::now() < end, "job still running");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn read(path: &str) -> Book {
        super::read_book_file(Path::new(path)).expect("book")
    }

    #[test]
    fn a_file_is_read_without_opening_it() {
        let folder = Folder::new("read");
        let path = folder.book("one.book", "One", ORGAN);
        let mut app = studio();
        for target in ["book", "scale", "holes", "music", "checks"] {
            let reply = query(&mut app, target, json!({ "path": path }));
            assert!(reply.ok, "{target}: {:?}", reply.error);
            assert_eq!(reply.body["path"], json!(path), "{target}");
        }
        let holes = query(&mut app, "holes", json!({ "path": path }));
        assert_eq!(holes.body["holes"].as_array().map(Vec::len), Some(3));
        assert_eq!(app.host.document_count(), 0);

        let missing = query(&mut app, "book", json!({ "path": folder.path("no.book") }));
        assert!(!missing.ok);
    }

    #[test]
    fn checks_on_a_folder_report_every_file() {
        let folder = Folder::new("checks");
        folder.book("b.book", "Second", ORGAN);
        folder.book("a.book", "First", ORGAN);
        std::fs::write(folder.path("c.book"), "not a book").expect("write");
        std::fs::write(folder.path("notes.txt"), "no").expect("write");
        let mut app = studio();
        let reply = query(&mut app, "checks", json!({ "files": [folder.0] }));
        assert!(reply.ok, "{:?}", reply.error);
        assert_eq!(reply.body["count"], 3);
        assert_eq!(reply.body["unreadable"], 1);
        assert_eq!(reply.body["files"][0]["title"], "First");
        assert_eq!(reply.body["files"][0]["holes"], 3);
        assert_eq!(reply.body["files"][1]["title"], "Second");
        assert!(reply.body["files"][2]["error"].is_string());

        let wrong = query(&mut app, "holes", json!({ "files": [folder.0] }));
        assert!(!wrong.ok);
    }

    #[test]
    fn an_unreadable_file_is_an_error_with_a_book_open() {
        let folder = Folder::new("open");
        let good = folder.book("good.book", "Good", ORGAN);
        std::fs::write(folder.path("bad.book"), "not a book").expect("write");
        let mut app = studio();
        assert!(command(&mut app, "book.open", json!({ "path": good })).ok);
        let bad = command(
            &mut app,
            "book.open",
            json!({ "path": folder.path("bad.book") }),
        );
        assert!(!bad.ok);
        assert_eq!(app.host.document_count(), 1);

        let lost = folder.path("no-folder/x.book");
        assert!(!command(&mut app, "book.save_as", json!({ "path": lost })).ok);
    }

    #[test]
    fn checks_and_close_follow_the_book_index() {
        let folder = Folder::new("index");
        let mut app = studio();
        for (name, title) in [("one.book", "One"), ("two.book", "Two")] {
            let path = folder.book(name, title, ORGAN);
            assert!(command(&mut app, "book.open", json!({ "path": path })).ok);
        }
        assert!(query(&mut app, "checks", json!({ "book": 0 })).ok);
        assert!(!query(&mut app, "checks", json!({ "book": 5 })).ok);
        assert!(!query(&mut app, "holes", json!({ "book": 0, "selected": true })).ok);
        assert!(!command(&mut app, "book.close", json!({ "book": 5 })).ok);
        assert!(command(&mut app, "book.close", json!({ "book": 0 })).ok);
        assert_eq!(app.host.document_count(), 1);
        assert_eq!(app.host.active_book().map(Book::title), Some("Two"));
    }

    #[test]
    fn the_next_book_keeps_its_own_title() {
        let folder = Folder::new("title");
        let one = folder.book("one.book", "One", ORGAN);
        let two = folder.book("two.book", "Two", ORGAN);
        let mut app = studio();
        assert!(command(&mut app, "book.open", json!({ "path": one })).ok);
        app.sync_brief();
        // Same index, and no frame drawn between the two calls.
        assert!(command(&mut app, "book.close", json!({})).ok);
        assert!(command(&mut app, "book.open", json!({ "path": two })).ok);
        app.sync_brief();
        app.apply_brief();
        assert_eq!(app.host.active_book().map(Book::title), Some("Two"));
    }

    #[test]
    fn an_export_answers_once_the_file_is_written() {
        let folder = Folder::new("export");
        let path = folder.book("one.book", "One", ORGAN);
        let mut app = studio();
        assert!(command(&mut app, "book.open", json!({ "path": path })).ok);
        let reply = command(&mut app, "export.wav", json!({}));
        assert!(reply.ok, "{:?}", reply.error);
        assert_eq!(reply.body["exported"], true);
        assert_eq!(reply.body["kind"], "wav");
        assert_eq!(reply.body["sound"]["source"], "recordings");
        assert!(Path::new(reply.body["path"].as_str().expect("path")).is_file());

        let again = command(&mut app, "export.wav", json!({}));
        assert_eq!(again.body["needs_confirm"], true);
        let started = command(
            &mut app,
            "export.wav",
            json!({ "confirm": true, "background": true }),
        );
        assert_eq!(started.body["running"], true);
        assert_eq!(finished(&mut app, &started)["written"], 1);
    }

    #[test]
    fn a_list_of_exports_reports_each_file() {
        let folder = Folder::new("batch");
        let files = json!([
            folder.book("one.book", "One", ORGAN),
            folder.book("two.book", "Two", "No Such Organ"),
        ]);
        std::fs::write(folder.path("bad.book"), "not a book").expect("write");
        let mut app = studio();
        let out = folder.path("sound");
        let started = command(
            &mut app,
            "export.wav",
            json!({ "files": files, "folder": out }),
        );
        let done = finished(&mut app, &started);
        assert_eq!(done["written"], 2);
        assert_eq!(done["files"][0]["sound"]["source"], "recordings");
        assert_eq!(done["files"][0]["sound"]["instrument"], ORGAN);
        assert_eq!(done["files"][1]["sound"]["source"], "plain tones");
        assert!(done["files"][1]["sound"]["why"]
            .as_str()
            .is_some_and(|why| why.contains("No Such Organ")));
        assert!(folder.0.join("sound/one.wav").is_file());
        assert_eq!(app.host.document_count(), 0);

        let again = command(
            &mut app,
            "export.wav",
            json!({ "files": files, "folder": out }),
        );
        assert_eq!(again.body["existing"].as_array().map(Vec::len), Some(2));

        // One bad file does not stop the others.
        let started = command(
            &mut app,
            "export.midi",
            json!({ "files": [folder.0], "folder": folder.path("midi") }),
        );
        let done = finished(&mut app, &started);
        assert_eq!(done["written"], 2);
        assert_eq!(done["failed"], 1);
    }

    #[test]
    fn books_convert_to_2010_in_another_folder_only() {
        let folder = Folder::new("convert");
        let path = folder.book("one.book", "One", ORGAN);
        let mut app = studio();
        assert!(!command(&mut app, "book.save_2010", json!({ "files": [path] })).ok);
        assert!(
            !command(
                &mut app,
                "book.save_2010",
                json!({ "files": [path], "folder": folder.0 }),
            )
            .ok
        );
        let started = command(
            &mut app,
            "book.save_2010",
            json!({ "files": [path], "folder": folder.path("2010") }),
        );
        assert_eq!(finished(&mut app, &started)["written"], 1);
        let made = folder.path("2010/one.book");
        let text = std::fs::read_to_string(&made).expect("text");
        assert!(text.contains("virtualbook/2010"));
        assert!(text.contains("ACOUSTIC_SNARE"));
        assert_eq!(read(&made).holes(), read(&path).holes());
    }

    #[test]
    fn a_stopped_job_says_what_it_left() {
        let folder = Folder::new("cancel");
        for n in 0..40 {
            folder.book(&format!("{n:02}.book"), "Tune", ORGAN);
        }
        let mut app = studio();
        let started = command(
            &mut app,
            "export.ogg",
            json!({ "files": [folder.0], "folder": folder.path("out") }),
        );
        let job = started.body["job"].clone();
        assert!(command(&mut app, "job.cancel", json!({ "job": job })).ok);
        let done = finished(&mut app, &started);
        assert_eq!(done["cancelled"], true);
        assert!(done["not_done"].as_u64().is_some_and(|left| left > 0));
        assert!(!command(&mut app, "job.cancel", json!({ "job": 99 })).ok);
    }

    #[test]
    fn the_assistant_page_gives_the_mcp_address() {
        let mut app = studio();
        app.mcp_error = "port 9090: taken".into();
        app.open_preferences_page(super::super::PreferencesPage::Assistant);
        let ctx = eframe::egui::Context::default();
        crate::theme::install(&ctx);
        let mut shown = Vec::new();
        // A window takes one frame to measure itself.
        for _ in 0..2 {
            let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
                app.preferences_mcp(ui);
            });
            output.textures_delta.clear();
            shown = std::mem::take(&mut output.shapes);
        }
        let text = format!("{shown:?}");
        for part in ["http://127.0.0.1:9090/mcp", "port 9090: taken"] {
            assert!(text.contains(part), "{part}");
        }
    }

    #[test]
    fn the_switch_starts_and_stops_the_listener() {
        let (client, _inbox) = aprint_host::agent_channel();
        let mut app = StudioApp::new(Host::new(), None, None, None, Some(client), None);
        // Port 0 takes a free one, so a running studio is not disturbed.
        app.mcp_port = 0;
        app.apply_mcp(false, true);
        let port = app.mcp_server.as_ref().expect("server").addr.port();
        assert!(app.mcp_error.is_empty());

        let (client, _other) = aprint_host::agent_channel();
        let mut second = StudioApp::new(Host::new(), None, None, None, Some(client), None);
        second.mcp_port = port;
        second.apply_mcp(false, true);
        assert!(second.mcp_server.is_none());
        assert!(second.mcp_error.contains(&port.to_string()));

        // `--mcp` without the switch: applying other settings leaves it alone.
        app.apply_mcp(false, false);
        assert!(app.mcp_server.is_some());
        app.apply_mcp(true, false);
        assert!(app.mcp_server.is_none());
    }
}
