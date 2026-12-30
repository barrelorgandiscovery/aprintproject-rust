//! Saved settings for the studio and a standalone instrument editor.
//!
//! Native storage is `$XDG_CONFIG_HOME/aprint-studio/preferences.json`, or
//! `$HOME/.config/aprint-studio/preferences.json` when that variable is unset
//! or empty. The web build uses `localStorage` key `aprint-studio.preferences`.
//!
//! The file is one JSON object. A missing key, or a value of the wrong shape,
//! reads as that setting's default and is left untouched until a setter
//! replaces it. Unknown keys are written back. A `schema` higher than
//! [`SCHEMA`], or a `schema` that is not an integer, is left as it is.
//! A file that is missing is created on the first change. A file that is not
//! a JSON object, or that cannot be read, is not written.

#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use serde_json::{Map, Value};

use crate::i18n::{self, Language};

/// Migrations this build knows. A newer file keeps its higher schema number.
const SCHEMA: u64 = 0;

const MIGRATIONS: &[fn(&mut Map<String, Value>)] = &[];

const _: () = assert!(MIGRATIONS.len() as u64 == SCHEMA);

const KEY_SCHEMA: &str = "schema";
const KEY_LANGUAGE: &str = "language";
const KEY_COMMAND_LABELS: &str = "command_labels";
const KEY_TOOL_LABELS: &str = "tool_labels";
const KEY_REFERENCE_EDGE: &str = "reference_edge";
const KEY_TOOLBAR_EXPORTS: &str = "toolbar_exports";
const KEY_RELOAD_LAST_INSTRUMENT_FOLDER: &str = "reload_last_instrument_folder";
const KEY_SCORE_SHOWN: &str = "score_shown";
const KEY_SCORE_FOLDED: &str = "score_folded";
const KEY_SCORE_HEIGHT: &str = "score_height";
const KEY_AI_ENABLED: &str = "ai_enabled";
const KEY_ASSISTANT_SHOWN: &str = "assistant_shown";
const KEY_AI_PROVIDER: &str = "ai_provider";
const KEY_AI_MODEL: &str = "ai_model";
const KEY_AI_BASE_URL: &str = "ai_base_url";
const KEY_AI_SEND_BOOK: &str = "ai_send_book_summary";
const KEY_AI_SEND_HOLES: &str = "ai_send_hole_list";
#[cfg(not(target_arch = "wasm32"))]
const KEY_MCP_ENABLED: &str = "mcp_enabled";
const KEY_AI_MAX_STEPS: &str = "ai_max_steps";
const AI_MAX_STEPS_DEFAULT: u64 = 24;
const AI_MAX_STEPS_MIN: u64 = 4;
const AI_MAX_STEPS_MAX: u64 = 64;
#[cfg(not(target_arch = "wasm32"))]
const KEY_RECENT_BOOKS: &str = "recent_books";
#[cfg(not(target_arch = "wasm32"))]
const KEY_RECENT_INSTRUMENT_FOLDERS: &str = "recent_instrument_folders";
#[cfg(not(target_arch = "wasm32"))]
const KEY_RECENT_INSTRUMENTS: &str = "recent_instruments";
#[cfg(not(target_arch = "wasm32"))]
const KEY_LAST_BOOK_FOLDER: &str = "last_book_folder";
#[cfg(not(target_arch = "wasm32"))]
const KEY_LAST_MIDI_FOLDER: &str = "last_midi_folder";
#[cfg(not(target_arch = "wasm32"))]
const KEY_LAST_EXPORT_FOLDER: &str = "last_export_folder";

/// How many paths each recent list keeps. The newest is first.
#[cfg(not(target_arch = "wasm32"))]
const RECENT_LIMIT: usize = 10;

#[cfg(target_arch = "wasm32")]
const WEB_KEY: &str = "aprint-studio.preferences";

/// Known settings. Unknown keys stay in the document and are not fields here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preferences {
    pub language: Language,
    pub command_labels: bool,
    pub tool_labels: bool,
    /// Draw the reference edge at the start of the book. Missing means shown.
    pub reference_edge: bool,
    /// Draw Export Ogg, Export movie, and Export PDF on the book toolbar. Missing means shown.
    pub toolbar_exports: bool,
    /// Draw the piano-roll score under the carton. Missing means shown.
    pub score_shown: bool,
    /// Fold the score strip to its title bar. Missing means unfolded.
    pub score_folded: bool,
    /// Height of the score strip, in points. Missing means [`crate::score_view::DEFAULT_HEIGHT`].
    pub score_height: f32,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: Language::English,
            command_labels: true,
            tool_labels: true,
            reference_edge: true,
            toolbar_exports: true,
            score_shown: true,
            score_folded: false,
            score_height: crate::score_view::DEFAULT_HEIGHT,
        }
    }
}

impl Preferences {
    fn from_doc(doc: &Map<String, Value>) -> Self {
        Self {
            language: read_language(doc),
            command_labels: read_flag(doc, KEY_COMMAND_LABELS),
            tool_labels: read_flag(doc, KEY_TOOL_LABELS),
            reference_edge: read_flag(doc, KEY_REFERENCE_EDGE),
            toolbar_exports: read_flag(doc, KEY_TOOLBAR_EXPORTS),
            score_shown: read_flag(doc, KEY_SCORE_SHOWN),
            score_folded: read_flag_or(doc, KEY_SCORE_FOLDED, false),
            score_height: read_score_height(doc),
        }
    }
}

/// One edit of the stored document. Each setter inserts only its own key.
pub struct Edit<'a> {
    doc: &'a mut Map<String, Value>,
}

impl Edit<'_> {
    pub fn set_language(&mut self, language: Language) {
        self.doc
            .insert(KEY_LANGUAGE.into(), Value::String(language.code().into()));
    }

    pub fn set_command_labels(&mut self, show: bool) {
        self.doc
            .insert(KEY_COMMAND_LABELS.into(), Value::Bool(show));
    }

    pub fn set_tool_labels(&mut self, show: bool) {
        self.doc.insert(KEY_TOOL_LABELS.into(), Value::Bool(show));
    }

    pub fn set_reference_edge(&mut self, show: bool) {
        self.doc
            .insert(KEY_REFERENCE_EDGE.into(), Value::Bool(show));
    }

    pub fn set_toolbar_exports(&mut self, show: bool) {
        self.doc
            .insert(KEY_TOOLBAR_EXPORTS.into(), Value::Bool(show));
    }

    pub fn set_score_shown(&mut self, show: bool) {
        self.doc.insert(KEY_SCORE_SHOWN.into(), Value::Bool(show));
    }

    pub fn set_score_folded(&mut self, folded: bool) {
        self.doc
            .insert(KEY_SCORE_FOLDED.into(), Value::Bool(folded));
    }

    pub fn set_reload_last_instrument_folder(&mut self, reload: bool) {
        self.doc.insert(
            KEY_RELOAD_LAST_INSTRUMENT_FOLDER.into(),
            Value::Bool(reload),
        );
    }

    pub fn set_score_height(&mut self, height: f32) {
        let height = height.clamp(crate::score_view::MIN_HEIGHT, crate::score_view::MAX_HEIGHT);
        self.doc
            .insert(KEY_SCORE_HEIGHT.into(), Value::from(f64::from(height)));
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_mcp_enabled(&mut self, enabled: bool) {
        self.doc
            .insert(KEY_MCP_ENABLED.into(), Value::Bool(enabled));
    }

    pub fn set_ai_enabled(&mut self, enabled: bool) {
        self.doc.insert(KEY_AI_ENABLED.into(), Value::Bool(enabled));
    }

    pub fn set_assistant_shown(&mut self, shown: bool) {
        self.doc
            .insert(KEY_ASSISTANT_SHOWN.into(), Value::Bool(shown));
    }

    pub fn set_ai_provider(&mut self, provider: &str) {
        self.doc
            .insert(KEY_AI_PROVIDER.into(), Value::String(provider.into()));
    }

    pub fn set_ai_model(&mut self, model: &str) {
        self.doc
            .insert(KEY_AI_MODEL.into(), Value::String(model.into()));
    }

    pub fn set_ai_base_url(&mut self, url: &str) {
        self.doc
            .insert(KEY_AI_BASE_URL.into(), Value::String(url.into()));
    }

    pub fn set_ai_send_book_summary(&mut self, send: bool) {
        self.doc.insert(KEY_AI_SEND_BOOK.into(), Value::Bool(send));
    }

    pub fn set_ai_send_hole_list(&mut self, send: bool) {
        self.doc.insert(KEY_AI_SEND_HOLES.into(), Value::Bool(send));
    }

    pub fn set_ai_max_steps(&mut self, steps: u64) {
        self.doc.insert(
            KEY_AI_MAX_STEPS.into(),
            Value::from(clamp_ai_max_steps(steps)),
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn remember_book(&mut self, path: &Path) {
        remember_in(self.doc, KEY_RECENT_BOOKS, path);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn remember_instrument_folder(&mut self, path: &Path) {
        remember_in(self.doc, KEY_RECENT_INSTRUMENT_FOLDERS, path);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn remember_instrument(&mut self, path: &Path) {
        remember_in(self.doc, KEY_RECENT_INSTRUMENTS, path);
    }

    /// Keeps the folder that holds `file`, a book picked in the open or save window.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_last_book_folder_of(&mut self, file: &Path) {
        set_folder_of(self.doc, KEY_LAST_BOOK_FOLDER, file);
    }

    /// Keeps the folder that holds `file`, a MIDI file picked in the import window.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_last_midi_folder_of(&mut self, file: &Path) {
        set_folder_of(self.doc, KEY_LAST_MIDI_FOLDER, file);
    }

    /// Keeps the folder that holds `file`, a sound, movie, or PDF named in the export window.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_last_export_folder_of(&mut self, file: &Path) {
        set_folder_of(self.doc, KEY_LAST_EXPORT_FOLDER, file);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn forget_book(&mut self, path: &str) {
        forget_in(self.doc, KEY_RECENT_BOOKS, path);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn forget_instrument_folder(&mut self, path: &str) {
        forget_in(self.doc, KEY_RECENT_INSTRUMENT_FOLDERS, path);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn forget_instrument(&mut self, path: &str) {
        forget_in(self.doc, KEY_RECENT_INSTRUMENTS, path);
    }
}

struct Session {
    started: bool,
    writable: bool,
    doc: Map<String, Value>,
    #[cfg(not(target_arch = "wasm32"))]
    path: Option<std::path::PathBuf>,
}

impl Session {
    fn empty() -> Self {
        Self {
            started: false,
            writable: false,
            doc: Map::new(),
            #[cfg(not(target_arch = "wasm32"))]
            path: None,
        }
    }
}

fn lock() -> std::sync::MutexGuard<'static, Session> {
    static SESSION: OnceLock<Mutex<Session>> = OnceLock::new();
    let session = SESSION.get_or_init(|| Mutex::new(Session::empty()));
    session.lock().unwrap_or_else(|poison| poison.into_inner())
}

/// Loads the saved language, then applies `language` when the launch asked for one.
///
/// The override is written back when the file can be updated. A launch that
/// changes nothing does not write.
pub fn begin_session(language: Option<Language>) {
    begin(language, true);
}

/// Loads the settings for a run without a window. It never writes them: the
/// recent lists stay those of the person.
#[cfg(not(target_arch = "wasm32"))]
pub fn begin_reading_session(language: Option<Language>) {
    begin(language, false);
}

fn begin(language: Option<Language>, keep: bool) {
    let loaded = read_store();
    let (mut doc, writable) = match loaded {
        Loaded::Missing => (Map::new(), true),
        Loaded::Object(doc) => (doc, true),
        Loaded::Untouched => (Map::new(), false),
    };
    let writable = writable && keep;
    let mut changed = writable && migrate(&mut doc);
    if let Some(language) = language {
        i18n::store_language(language);
        if writable && doc.get(KEY_LANGUAGE) != Some(&Value::String(language.code().into())) {
            Edit { doc: &mut doc }.set_language(language);
            changed = true;
        }
    } else {
        i18n::store_language(read_language(&doc));
    }
    #[cfg(not(target_arch = "wasm32"))]
    let path = config_path();
    if writable && changed {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = &path {
            let _ = write_file(path, &encode(&doc));
        }
        #[cfg(target_arch = "wasm32")]
        let _ = write_web(&encode(&doc));
    }
    let mut session = lock();
    session.started = true;
    session.writable = writable;
    session.doc = doc;
    #[cfg(not(target_arch = "wasm32"))]
    {
        session.path = path;
    }
}

/// The settings currently in the session. Defaults until [`begin_session`].
pub fn current() -> Preferences {
    Preferences::from_doc(&lock().doc)
}

/// Changes the document and writes it when the file can be updated.
///
/// Does nothing before [`begin_session`]. A file that cannot be read stays on disk.
pub fn update(edit: impl FnOnce(&mut Edit<'_>)) {
    let mut session = lock();
    if !session.started {
        return;
    }
    let before = session.doc.clone();
    edit(&mut Edit {
        doc: &mut session.doc,
    });
    if session.writable && session.doc != before {
        let text = encode(&session.doc);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = &session.path {
            let _ = write_file(path, &text);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = write_web(&text);
    }
}

/// Writes the language after [`i18n::set_language`], once a session has started.
pub fn persist_language(language: Language) {
    update(|edit| edit.set_language(language));
}

/// Assistant stays off until the person turns it on.
pub fn ai_enabled() -> bool {
    read_flag_or(&lock().doc, KEY_AI_ENABLED, false)
}

/// Whether the assistant panel is open. Missing means shown, once the assistant is on.
pub fn assistant_shown() -> bool {
    read_flag_or(&lock().doc, KEY_ASSISTANT_SHOWN, true)
}

/// Stored provider code. Missing or unknown reads as `off`.
pub fn ai_provider() -> String {
    read_code(&lock().doc, KEY_AI_PROVIDER, "off")
}

/// Model id typed or chosen for the current provider.
pub fn ai_model() -> String {
    read_code(&lock().doc, KEY_AI_MODEL, "")
}

/// Base URL for Ollama, Cursor, or an OpenAI-compatible endpoint.
pub fn ai_base_url() -> String {
    read_code(&lock().doc, KEY_AI_BASE_URL, "")
}

/// Send the open book summary to the model. Missing means send.
pub fn ai_send_book_summary() -> bool {
    read_flag_or(&lock().doc, KEY_AI_SEND_BOOK, true)
}

/// Send the hole list to the model. Missing means withhold.
pub fn ai_send_hole_list() -> bool {
    read_flag_or(&lock().doc, KEY_AI_SEND_HOLES, false)
}

/// Tool rounds the assistant may take before it must answer. Missing means 24.
pub fn ai_max_steps() -> usize {
    clamp_ai_max_steps(read_u64_or(
        &lock().doc,
        KEY_AI_MAX_STEPS,
        AI_MAX_STEPS_DEFAULT,
    )) as usize
}

fn clamp_ai_max_steps(steps: u64) -> u64 {
    steps.clamp(AI_MAX_STEPS_MIN, AI_MAX_STEPS_MAX)
}

fn read_code(doc: &Map<String, Value>, key: &str, default: &str) -> String {
    match doc.get(key) {
        Some(Value::String(value)) => value.clone(),
        _ => default.to_string(),
    }
}

/// Recent `.book` paths, newest first. Empty when the key is missing or unreadable.
#[cfg(not(target_arch = "wasm32"))]
pub fn recent_books() -> Vec<String> {
    read_recent(&lock().doc, KEY_RECENT_BOOKS)
}

/// Recent instrument-folder paths, newest first.
#[cfg(not(target_arch = "wasm32"))]
pub fn recent_instrument_folders() -> Vec<String> {
    read_recent(&lock().doc, KEY_RECENT_INSTRUMENT_FOLDERS)
}

/// Start the MCP server with the studio. Missing means off.
#[cfg(not(target_arch = "wasm32"))]
pub fn mcp_enabled() -> bool {
    read_flag_or(&lock().doc, KEY_MCP_ENABLED, false)
}

/// Reload the last instrument folder at startup. Missing means reload.
pub fn reload_last_instrument_folder() -> bool {
    read_flag_or(&lock().doc, KEY_RELOAD_LAST_INSTRUMENT_FOLDER, true)
}

/// Folder to open at startup. `--repository` wins. Otherwise the newest
/// recent instrument folder that is still a directory, when reload is on.
#[cfg(not(target_arch = "wasm32"))]
pub fn startup_instrument_folder(cli: Option<std::path::PathBuf>) -> Option<std::path::PathBuf> {
    if cli.is_some() {
        return cli;
    }
    if !reload_last_instrument_folder() {
        return None;
    }
    recent_instrument_folders()
        .into_iter()
        .map(std::path::PathBuf::from)
        .find(|path| path.is_dir())
}

/// Recent `.instrumentbundle` paths, newest first.
#[cfg(not(target_arch = "wasm32"))]
pub fn recent_instruments() -> Vec<String> {
    read_recent(&lock().doc, KEY_RECENT_INSTRUMENTS)
}

/// Folder of the last book picked in the open or save window, when it is still a directory.
#[cfg(not(target_arch = "wasm32"))]
pub fn last_book_folder() -> Option<std::path::PathBuf> {
    let folder = read_folder(&lock().doc, KEY_LAST_BOOK_FOLDER);
    folder.filter(|folder| folder.is_dir())
}

/// Folder of the last MIDI file picked in the import window, when it is still a directory.
#[cfg(not(target_arch = "wasm32"))]
pub fn last_midi_folder() -> Option<std::path::PathBuf> {
    let folder = read_folder(&lock().doc, KEY_LAST_MIDI_FOLDER);
    folder.filter(|folder| folder.is_dir())
}

/// Folder of the last export, when it is still a directory.
#[cfg(not(target_arch = "wasm32"))]
pub fn last_export_folder() -> Option<std::path::PathBuf> {
    let folder = read_folder(&lock().doc, KEY_LAST_EXPORT_FOLDER);
    folder.filter(|folder| folder.is_dir())
}

/// Puts `path` at the front of the recent books. A path that is not UTF-8 is skipped.
#[cfg(not(target_arch = "wasm32"))]
pub fn remember_book(path: &Path) {
    update(|edit| edit.remember_book(path));
}

/// Puts `path` at the front of the recent instrument folders.
#[cfg(not(target_arch = "wasm32"))]
pub fn remember_instrument_folder(path: &Path) {
    update(|edit| edit.remember_instrument_folder(path));
}

/// Puts `path` at the front of the recent instrument bundles.
#[cfg(not(target_arch = "wasm32"))]
pub fn remember_instrument(path: &Path) {
    update(|edit| edit.remember_instrument(path));
}

/// Drops `path` from the recent books. `path` is the stored string.
#[cfg(not(target_arch = "wasm32"))]
pub fn forget_book(path: &str) {
    update(|edit| edit.forget_book(path));
}

/// Drops `path` from the recent instrument folders.
#[cfg(not(target_arch = "wasm32"))]
pub fn forget_instrument_folder(path: &str) {
    update(|edit| edit.forget_instrument_folder(path));
}

/// Drops `path` from the recent instrument bundles.
#[cfg(not(target_arch = "wasm32"))]
pub fn forget_instrument(path: &str) {
    update(|edit| edit.forget_instrument(path));
}

fn read_language(doc: &Map<String, Value>) -> Language {
    match doc.get(KEY_LANGUAGE) {
        Some(Value::String(code)) => Language::from_code_str(code).unwrap_or(Language::English),
        _ => default_language(),
    }
}

/// Desktop, with no saved language: English. Browser, with no saved language:
/// the first of `navigator.languages` that the studio speaks, otherwise English.
fn default_language() -> Language {
    #[cfg(target_arch = "wasm32")]
    {
        browser_language().unwrap_or(Language::English)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Language::English
    }
}

#[cfg(target_arch = "wasm32")]
fn browser_language() -> Option<Language> {
    let navigator = web_sys::window()?.navigator();
    let mut tags = Vec::new();
    let list = navigator.languages();
    for index in 0..list.length() {
        if let Some(tag) = list.get(index).as_string() {
            tags.push(tag);
        }
    }
    if tags.is_empty() {
        if let Some(tag) = navigator.language() {
            tags.push(tag);
        }
    }
    Language::from_locales(tags.iter().map(String::as_str))
}

fn read_flag(doc: &Map<String, Value>, key: &str) -> bool {
    read_flag_or(doc, key, true)
}

fn read_flag_or(doc: &Map<String, Value>, key: &str, default: bool) -> bool {
    match doc.get(key) {
        Some(Value::Bool(value)) => *value,
        _ => default,
    }
}

fn read_u64_or(doc: &Map<String, Value>, key: &str, default: u64) -> u64 {
    match doc.get(key) {
        Some(Value::Number(value)) => value.as_u64().unwrap_or(default),
        _ => default,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn read_recent(doc: &Map<String, Value>, key: &str) -> Vec<String> {
    let Some(Value::Array(items)) = doc.get(key) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let Some(path) = item.as_str() else {
            continue;
        };
        if path.is_empty() || out.iter().any(|seen| seen == path) {
            continue;
        }
        out.push(path.to_string());
        if out.len() == RECENT_LIMIT {
            break;
        }
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn stored_path(path: &Path) -> Option<String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(path)
    };
    let stored = std::fs::canonicalize(&absolute).unwrap_or(absolute);
    stored
        .to_str()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

#[cfg(not(target_arch = "wasm32"))]
fn remember_in(doc: &mut Map<String, Value>, key: &str, path: &Path) {
    let Some(stored) = stored_path(path) else {
        return;
    };
    let mut list = read_recent(doc, key);
    list.retain(|item| item != &stored);
    list.insert(0, stored);
    list.truncate(RECENT_LIMIT);
    doc.insert(
        key.into(),
        Value::Array(list.into_iter().map(Value::String).collect()),
    );
}

#[cfg(not(target_arch = "wasm32"))]
fn forget_in(doc: &mut Map<String, Value>, key: &str, path: &str) {
    if path.is_empty() {
        return;
    }
    let mut list = read_recent(doc, key);
    let before = list.len();
    list.retain(|item| item != path);
    if let Some(stored) = stored_path(Path::new(path)) {
        list.retain(|item| item != &stored);
    }
    if list.len() == before {
        return;
    }
    doc.insert(
        key.into(),
        Value::Array(list.into_iter().map(Value::String).collect()),
    );
}

#[cfg(not(target_arch = "wasm32"))]
fn read_folder(doc: &Map<String, Value>, key: &str) -> Option<std::path::PathBuf> {
    match doc.get(key) {
        Some(Value::String(folder)) if !folder.is_empty() => Some(folder.into()),
        _ => None,
    }
}

/// Stores the folder that holds `file`. A relative path, or one that is not UTF-8, is skipped.
#[cfg(not(target_arch = "wasm32"))]
fn set_folder_of(doc: &mut Map<String, Value>, key: &str, file: &Path) {
    let folder = file.parent().filter(|folder| folder.is_absolute());
    if let Some(folder) = folder.and_then(Path::to_str) {
        doc.insert(key.into(), Value::String(folder.into()));
    }
}

fn read_score_height(doc: &Map<String, Value>) -> f32 {
    match doc.get(KEY_SCORE_HEIGHT) {
        Some(Value::Number(number)) => number
            .as_f64()
            .map(|value| value as f32)
            .filter(|value| value.is_finite())
            .unwrap_or(crate::score_view::DEFAULT_HEIGHT)
            .clamp(crate::score_view::MIN_HEIGHT, crate::score_view::MAX_HEIGHT),
        _ => crate::score_view::DEFAULT_HEIGHT,
    }
}

/// Runs migrations when `schema` is an integer below [`SCHEMA`].
///
/// Returns whether the document changed. A higher schema, or a schema that is
/// not an integer, is left in place.
fn migrate(doc: &mut Map<String, Value>) -> bool {
    let schema = match doc.get(KEY_SCHEMA) {
        Some(Value::Number(number)) => match number.as_u64() {
            Some(schema) => schema,
            None => return false,
        },
        Some(_) => return false,
        None => 0,
    };
    if schema > SCHEMA {
        return false;
    }
    let mut schema = schema;
    let mut changed = false;
    // `SCHEMA` is 0 until the first migration. The comparison is the upgrade path.
    #[allow(clippy::absurd_extreme_comparisons)]
    while schema < SCHEMA {
        MIGRATIONS[schema as usize](doc);
        schema += 1;
        changed = true;
    }
    if changed {
        doc.insert(KEY_SCHEMA.into(), Value::from(schema));
    }
    changed
}

enum Loaded {
    Missing,
    Object(Map<String, Value>),
    Untouched,
}

fn parse_document(text: &str) -> Loaded {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(doc)) => Loaded::Object(doc),
        _ => Loaded::Untouched,
    }
}

fn encode(doc: &Map<String, Value>) -> String {
    let mut text = serde_json::to_string_pretty(doc).unwrap_or_else(|_| "{}".to_string());
    text.push('\n');
    text
}

fn read_store() -> Loaded {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(storage) = local_storage() else {
            return Loaded::Untouched;
        };
        match storage.get_item(WEB_KEY) {
            Ok(None) => Loaded::Missing,
            Ok(Some(text)) => parse_document(&text),
            Err(_) => Loaded::Untouched,
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Some(path) = config_path() else {
            return Loaded::Untouched;
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => parse_document(&text),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Loaded::Missing,
            Err(_) => Loaded::Untouched,
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn write_web(text: &str) -> bool {
    let Some(storage) = local_storage() else {
        return false;
    };
    storage.set_item(WEB_KEY, text).is_ok()
}

#[cfg(target_arch = "wasm32")]
fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(not(target_arch = "wasm32"))]
fn write_file(path: &std::path::Path, text: &str) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return false;
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, text).is_err() {
        return false;
    }
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

#[cfg(not(target_arch = "wasm32"))]
fn config_path() -> Option<std::path::PathBuf> {
    #[cfg(test)]
    if let Some(dir) = TEST_DIR
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone()
    {
        return Some(dir.join("preferences.json"));
    }
    let base = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty());
    let base = base.map(std::path::PathBuf::from).or_else(|| {
        std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
    })?;
    Some(base.join("aprint-studio").join("preferences.json"))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
static TEST_DIR: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn object(value: Value) -> Map<String, Value> {
        match value {
            Value::Object(doc) => doc,
            _ => panic!("expected an object"),
        }
    }

    #[test]
    fn absent_keys_use_defaults_and_are_not_inserted() {
        let doc = object(json!({"extra": 1}));
        assert_eq!(read_language(&doc), Language::English);
        assert!(read_flag(&doc, KEY_COMMAND_LABELS));
        assert!(read_flag(&doc, KEY_TOOL_LABELS));
        assert!(read_flag(&doc, KEY_REFERENCE_EDGE));
        assert!(read_flag(&doc, KEY_TOOLBAR_EXPORTS));
        assert!(read_flag(&doc, KEY_SCORE_SHOWN));
        assert!(!read_flag_or(&doc, KEY_SCORE_FOLDED, false));
        assert_eq!(read_score_height(&doc), crate::score_view::DEFAULT_HEIGHT);
        assert!(!doc.contains_key(KEY_LANGUAGE));
        assert!(!doc.contains_key(KEY_COMMAND_LABELS));
        assert!(!doc.contains_key(KEY_TOOL_LABELS));
        assert!(!doc.contains_key(KEY_REFERENCE_EDGE));
        assert!(!doc.contains_key(KEY_TOOLBAR_EXPORTS));
        assert!(!doc.contains_key(KEY_SCORE_SHOWN));
        assert!(!doc.contains_key(KEY_SCORE_FOLDED));
        assert!(!doc.contains_key(KEY_SCORE_HEIGHT));
        assert!(!read_flag_or(&doc, KEY_AI_ENABLED, false));
        assert!(read_flag_or(&doc, KEY_ASSISTANT_SHOWN, true));
        assert_eq!(read_code(&doc, KEY_AI_PROVIDER, "off"), "off");
        assert_eq!(read_code(&doc, KEY_AI_MODEL, ""), "");
        assert!(read_flag_or(&doc, KEY_AI_SEND_BOOK, true));
        assert!(!read_flag_or(&doc, KEY_AI_SEND_HOLES, false));
        assert!(!doc.contains_key(KEY_AI_ENABLED));
        assert!(!doc.contains_key(KEY_ASSISTANT_SHOWN));
        assert!(!doc.contains_key(KEY_AI_PROVIDER));
        #[cfg(not(target_arch = "wasm32"))]
        {
            assert!(read_recent(&doc, KEY_RECENT_BOOKS).is_empty());
            assert!(read_recent(&doc, KEY_RECENT_INSTRUMENT_FOLDERS).is_empty());
            assert!(read_recent(&doc, KEY_RECENT_INSTRUMENTS).is_empty());
            assert!(!doc.contains_key(KEY_RECENT_BOOKS));
            assert!(!doc.contains_key(KEY_RECENT_INSTRUMENT_FOLDERS));
            assert!(!doc.contains_key(KEY_RECENT_INSTRUMENTS));
        }
        assert_eq!(doc.get("extra"), Some(&json!(1)));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn recent_paths_start_empty_and_a_setter_keeps_the_rest() {
        let absent = object(json!({"future": {"a": 1}}));
        assert!(read_recent(&absent, KEY_RECENT_BOOKS).is_empty());
        assert!(!absent.contains_key(KEY_RECENT_BOOKS));

        let mut wrong = object(json!({
            "recent_books": "tune.book",
            "recent_instrument_folders": 1,
            "recent_instruments": {"path": "a.instrumentbundle"},
            "future": {"a": 1}
        }));
        assert!(read_recent(&wrong, KEY_RECENT_BOOKS).is_empty());
        assert!(read_recent(&wrong, KEY_RECENT_INSTRUMENT_FOLDERS).is_empty());
        assert!(read_recent(&wrong, KEY_RECENT_INSTRUMENTS).is_empty());
        Edit { doc: &mut wrong }.remember_book(Path::new("/books/tune.book"));
        assert_eq!(
            wrong.get(KEY_RECENT_BOOKS),
            Some(&json!(
                [stored_path(Path::new("/books/tune.book")).unwrap()]
            ))
        );
        assert_eq!(wrong.get("recent_instrument_folders"), Some(&json!(1)));
        assert_eq!(wrong.get("future"), Some(&json!({"a": 1})));

        let mut newer = object(json!({"schema": 4, "future": {"a": 1}}));
        assert!(!migrate(&mut newer));
        Edit { doc: &mut newer }.remember_instrument_folder(Path::new("/library"));
        Edit { doc: &mut newer }.remember_instrument(Path::new("/library/organ.instrumentbundle"));
        let saved: Value = serde_json::from_str(&encode(&newer)).expect("json");
        assert_eq!(saved[KEY_SCHEMA], json!(4));
        assert_eq!(saved["future"], json!({"a": 1}));
        assert_eq!(
            saved[KEY_RECENT_INSTRUMENT_FOLDERS],
            json!([stored_path(Path::new("/library")).unwrap()])
        );
        assert_eq!(
            saved[KEY_RECENT_INSTRUMENTS],
            json!([stored_path(Path::new("/library/organ.instrumentbundle")).unwrap()])
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn remembering_a_path_moves_it_first_and_keeps_ten() {
        let mut doc = object(json!({"future": true}));
        for index in 0..12 {
            Edit { doc: &mut doc }.remember_book(Path::new(&format!("/books/{index}.book")));
        }
        let books = read_recent(&doc, KEY_RECENT_BOOKS);
        assert_eq!(books.len(), 10);
        assert_eq!(books[0], stored_path(Path::new("/books/11.book")).unwrap());
        assert_eq!(books[9], stored_path(Path::new("/books/2.book")).unwrap());

        Edit { doc: &mut doc }.remember_book(Path::new("/books/5.book"));
        let books = read_recent(&doc, KEY_RECENT_BOOKS);
        assert_eq!(books[0], stored_path(Path::new("/books/5.book")).unwrap());
        assert_eq!(books.len(), 10);
        assert_eq!(doc.get("future"), Some(&json!(true)));

        let gone = stored_path(Path::new("/books/5.book")).unwrap();
        Edit { doc: &mut doc }.forget_book(&gone);
        let books = read_recent(&doc, KEY_RECENT_BOOKS);
        assert!(!books.iter().any(|path| path == &gone));
        assert_eq!(books.len(), 9);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn last_folders_start_empty_and_a_setter_keeps_the_rest() {
        let absent = object(json!({"future": {"a": 1}}));
        assert_eq!(read_folder(&absent, KEY_LAST_BOOK_FOLDER), None);
        assert_eq!(read_folder(&absent, KEY_LAST_MIDI_FOLDER), None);
        assert!(!absent.contains_key(KEY_LAST_BOOK_FOLDER));
        assert!(!absent.contains_key(KEY_LAST_MIDI_FOLDER));
        assert_eq!(read_folder(&absent, KEY_LAST_EXPORT_FOLDER), None);
        assert!(!absent.contains_key(KEY_LAST_EXPORT_FOLDER));

        let dir = std::env::temp_dir();
        let mut wrong = object(json!({
            "last_book_folder": 1,
            "last_midi_folder": ["/midi"],
            "last_export_folder": false,
            "future": {"a": 1}
        }));
        assert_eq!(read_folder(&wrong, KEY_LAST_BOOK_FOLDER), None);
        assert_eq!(read_folder(&wrong, KEY_LAST_MIDI_FOLDER), None);
        Edit { doc: &mut wrong }.set_last_book_folder_of(Path::new("tune.book"));
        assert_eq!(wrong.get(KEY_LAST_BOOK_FOLDER), Some(&json!(1)));
        Edit { doc: &mut wrong }.set_last_book_folder_of(&dir.join("tune.book"));
        assert_eq!(read_folder(&wrong, KEY_LAST_BOOK_FOLDER), Some(dir.clone()));
        assert_eq!(wrong.get(KEY_LAST_MIDI_FOLDER), Some(&json!(["/midi"])));
        assert_eq!(read_folder(&wrong, KEY_LAST_EXPORT_FOLDER), None);
        assert_eq!(wrong.get(KEY_LAST_EXPORT_FOLDER), Some(&json!(false)));
        assert_eq!(wrong.get("future"), Some(&json!({"a": 1})));

        let mut newer = object(json!({"schema": 4, "future": {"a": 1}}));
        assert!(!migrate(&mut newer));
        Edit { doc: &mut newer }.set_last_midi_folder_of(&dir.join("tune.mid"));
        Edit { doc: &mut newer }.set_last_export_folder_of(&dir.join("tune.ogg"));
        let saved = object(serde_json::from_str(&encode(&newer)).expect("json"));
        assert_eq!(saved[KEY_SCHEMA], json!(4));
        assert_eq!(saved["future"], json!({"a": 1}));
        assert_eq!(read_folder(&saved, KEY_LAST_MIDI_FOLDER), Some(dir.clone()));
        assert_eq!(read_folder(&saved, KEY_LAST_EXPORT_FOLDER), Some(dir));
        assert!(!saved.contains_key(KEY_LAST_BOOK_FOLDER));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn last_folders_survive_a_restart_and_a_missing_one_is_ignored() {
        let guard = SessionTest::begin();
        begin_session(None);
        let books = guard.dir.join("books");
        let midi = guard.dir.join("midi");
        std::fs::create_dir_all(&books).unwrap();
        std::fs::create_dir_all(&midi).unwrap();
        update(|edit| edit.set_last_book_folder_of(&books.join("tune.book")));
        update(|edit| edit.set_last_midi_folder_of(&midi.join("tune.mid")));
        update(|edit| edit.set_last_export_folder_of(&guard.dir.join("tune.ogg")));

        begin_session(None);
        assert_eq!(last_book_folder(), Some(books.clone()));
        assert_eq!(last_midi_folder(), Some(midi.clone()));
        assert_eq!(last_export_folder(), Some(guard.dir.clone()));

        std::fs::remove_dir_all(&books).unwrap();
        assert_eq!(last_book_folder(), None);
        assert_eq!(last_midi_folder(), Some(midi));
    }

    #[test]
    fn score_starts_shown_and_a_setter_keeps_the_rest() {
        let absent = object(json!({"future": {"a": 1}}));
        assert!(Preferences::from_doc(&absent).score_shown);
        assert!(!Preferences::from_doc(&absent).score_folded);
        assert_eq!(
            Preferences::from_doc(&absent).score_height,
            crate::score_view::DEFAULT_HEIGHT
        );
        assert!(!absent.contains_key(KEY_SCORE_SHOWN));
        assert!(!absent.contains_key(KEY_SCORE_FOLDED));
        assert!(!absent.contains_key(KEY_SCORE_HEIGHT));

        let mut wrong = object(json!({
            "score_shown": "yes",
            "score_folded": "yes",
            "score_height": "tall",
            "future": {"a": 1}
        }));
        assert!(Preferences::from_doc(&wrong).score_shown);
        assert!(!Preferences::from_doc(&wrong).score_folded);
        assert_eq!(
            Preferences::from_doc(&wrong).score_height,
            crate::score_view::DEFAULT_HEIGHT
        );
        Edit { doc: &mut wrong }.set_score_shown(false);
        Edit { doc: &mut wrong }.set_score_folded(true);
        Edit { doc: &mut wrong }.set_score_height(140.0);
        assert_eq!(wrong.get(KEY_SCORE_SHOWN), Some(&json!(false)));
        assert_eq!(wrong.get(KEY_SCORE_FOLDED), Some(&json!(true)));
        assert_eq!(wrong.get("future"), Some(&json!({"a": 1})));

        let mut newer = object(json!({"schema": 4, "future": {"a": 1}}));
        assert!(!migrate(&mut newer));
        Edit { doc: &mut newer }.set_score_shown(false);
        Edit { doc: &mut newer }.set_score_folded(true);
        Edit { doc: &mut newer }.set_score_height(160.0);
        let saved: Value = serde_json::from_str(&encode(&newer)).expect("json");
        assert_eq!(saved[KEY_SCHEMA], json!(4));
        assert_eq!(saved["future"], json!({"a": 1}));
        assert_eq!(saved[KEY_SCORE_SHOWN], json!(false));
        assert_eq!(saved[KEY_SCORE_FOLDED], json!(true));
    }

    #[test]
    fn reference_edge_starts_shown_and_a_setter_keeps_the_rest() {
        let absent = object(json!({"future": {"a": 1}}));
        assert!(Preferences::from_doc(&absent).reference_edge);
        assert!(!absent.contains_key(KEY_REFERENCE_EDGE));

        let mut wrong = object(json!({
            "reference_edge": "yes",
            "future": {"a": 1}
        }));
        assert!(Preferences::from_doc(&wrong).reference_edge);
        Edit { doc: &mut wrong }.set_reference_edge(false);
        assert_eq!(wrong.get(KEY_REFERENCE_EDGE), Some(&json!(false)));
        assert_eq!(wrong.get("future"), Some(&json!({"a": 1})));

        let mut newer = object(json!({"schema": 4, "future": {"a": 1}}));
        assert!(!migrate(&mut newer));
        Edit { doc: &mut newer }.set_reference_edge(false);
        let saved: Value = serde_json::from_str(&encode(&newer)).expect("json");
        assert_eq!(saved[KEY_SCHEMA], json!(4));
        assert_eq!(saved["future"], json!({"a": 1}));
        assert_eq!(saved[KEY_REFERENCE_EDGE], json!(false));
    }

    #[test]
    fn reload_last_instrument_folder_starts_on_and_a_setter_keeps_the_rest() {
        let absent = object(json!({"future": {"a": 1}}));
        assert!(read_flag_or(
            &absent,
            KEY_RELOAD_LAST_INSTRUMENT_FOLDER,
            true
        ));
        assert!(!absent.contains_key(KEY_RELOAD_LAST_INSTRUMENT_FOLDER));

        let mut wrong = object(json!({
            "reload_last_instrument_folder": "yes",
            "future": {"a": 1}
        }));
        assert!(read_flag_or(
            &wrong,
            KEY_RELOAD_LAST_INSTRUMENT_FOLDER,
            true
        ));
        Edit { doc: &mut wrong }.set_reload_last_instrument_folder(false);
        assert_eq!(
            wrong.get(KEY_RELOAD_LAST_INSTRUMENT_FOLDER),
            Some(&json!(false))
        );
        assert_eq!(wrong.get("future"), Some(&json!({"a": 1})));

        let mut newer = object(json!({"schema": 4, "future": {"a": 1}}));
        assert!(!migrate(&mut newer));
        Edit { doc: &mut newer }.set_reload_last_instrument_folder(false);
        let saved: Value = serde_json::from_str(&encode(&newer)).expect("json");
        assert_eq!(saved[KEY_SCHEMA], json!(4));
        assert_eq!(saved["future"], json!({"a": 1}));
        assert_eq!(saved[KEY_RELOAD_LAST_INSTRUMENT_FOLDER], json!(false));
    }

    #[test]
    fn mcp_starts_off_and_a_setter_keeps_the_rest() {
        let absent = object(json!({"future": {"a": 1}}));
        assert!(!read_flag_or(&absent, KEY_MCP_ENABLED, false));
        assert!(!absent.contains_key(KEY_MCP_ENABLED));

        let mut wrong = object(json!({"mcp_enabled": "yes", "future": {"a": 1}}));
        assert!(!read_flag_or(&wrong, KEY_MCP_ENABLED, false));
        assert_eq!(wrong.get(KEY_MCP_ENABLED), Some(&json!("yes")));
        Edit { doc: &mut wrong }.set_mcp_enabled(true);
        assert_eq!(wrong.get(KEY_MCP_ENABLED), Some(&json!(true)));
        assert_eq!(wrong.get("future"), Some(&json!({"a": 1})));

        let mut newer = object(json!({"schema": 4, "future": {"a": 1}}));
        assert!(!migrate(&mut newer));
        Edit { doc: &mut newer }.set_mcp_enabled(true);
        let saved: Value = serde_json::from_str(&encode(&newer)).expect("json");
        assert_eq!(saved[KEY_SCHEMA], json!(4));
        assert_eq!(saved["future"], json!({"a": 1}));
        assert_eq!(saved[KEY_MCP_ENABLED], json!(true));
    }

    #[test]
    fn toolbar_exports_start_shown_and_a_setter_keeps_the_rest() {
        let absent = object(json!({"future": {"a": 1}}));
        assert!(Preferences::from_doc(&absent).toolbar_exports);
        assert!(!absent.contains_key(KEY_TOOLBAR_EXPORTS));

        let mut wrong = object(json!({
            "toolbar_exports": "yes",
            "future": {"a": 1}
        }));
        assert!(Preferences::from_doc(&wrong).toolbar_exports);
        Edit { doc: &mut wrong }.set_toolbar_exports(false);
        assert_eq!(wrong.get(KEY_TOOLBAR_EXPORTS), Some(&json!(false)));
        assert_eq!(wrong.get("future"), Some(&json!({"a": 1})));

        let mut newer = object(json!({"schema": 4, "future": {"a": 1}}));
        assert!(!migrate(&mut newer));
        Edit { doc: &mut newer }.set_toolbar_exports(false);
        let saved: Value = serde_json::from_str(&encode(&newer)).expect("json");
        assert_eq!(saved[KEY_SCHEMA], json!(4));
        assert_eq!(saved["future"], json!({"a": 1}));
        assert_eq!(saved[KEY_TOOLBAR_EXPORTS], json!(false));
    }

    #[test]
    fn assistant_starts_off_and_a_setter_keeps_the_rest() {
        let absent = object(json!({"future": {"a": 1}}));
        assert!(!read_flag_or(&absent, KEY_AI_ENABLED, false));
        assert!(read_flag_or(&absent, KEY_ASSISTANT_SHOWN, true));
        assert_eq!(read_code(&absent, KEY_AI_PROVIDER, "off"), "off");
        assert_eq!(
            clamp_ai_max_steps(read_u64_or(&absent, KEY_AI_MAX_STEPS, AI_MAX_STEPS_DEFAULT)),
            AI_MAX_STEPS_DEFAULT
        );
        assert!(!absent.contains_key(KEY_AI_ENABLED));
        assert!(!absent.contains_key(KEY_ASSISTANT_SHOWN));
        assert!(!absent.contains_key(KEY_AI_PROVIDER));
        assert!(!absent.contains_key(KEY_AI_MAX_STEPS));

        let mut wrong = object(json!({
            "ai_enabled": "yes",
            "assistant_shown": "yes",
            "ai_provider": 1,
            "ai_model": false,
            "ai_max_steps": "many",
            "future": {"a": 1}
        }));
        assert!(!read_flag_or(&wrong, KEY_AI_ENABLED, false));
        assert!(read_flag_or(&wrong, KEY_ASSISTANT_SHOWN, true));
        assert_eq!(wrong.get(KEY_ASSISTANT_SHOWN), Some(&json!("yes")));
        assert_eq!(read_code(&wrong, KEY_AI_PROVIDER, "off"), "off");
        assert_eq!(read_code(&wrong, KEY_AI_MODEL, ""), "");
        assert_eq!(
            read_u64_or(&wrong, KEY_AI_MAX_STEPS, AI_MAX_STEPS_DEFAULT),
            AI_MAX_STEPS_DEFAULT
        );
        assert_eq!(wrong.get(KEY_AI_MAX_STEPS), Some(&json!("many")));
        Edit { doc: &mut wrong }.set_ai_enabled(true);
        Edit { doc: &mut wrong }.set_assistant_shown(false);
        Edit { doc: &mut wrong }.set_ai_provider("ollama");
        Edit { doc: &mut wrong }.set_ai_model("llama3.2");
        Edit { doc: &mut wrong }.set_ai_base_url("http://127.0.0.1:11434/v1");
        Edit { doc: &mut wrong }.set_ai_send_book_summary(false);
        Edit { doc: &mut wrong }.set_ai_send_hole_list(true);
        Edit { doc: &mut wrong }.set_ai_max_steps(32);
        assert_eq!(wrong.get(KEY_AI_ENABLED), Some(&json!(true)));
        assert_eq!(wrong.get(KEY_ASSISTANT_SHOWN), Some(&json!(false)));
        assert_eq!(wrong.get(KEY_AI_MAX_STEPS), Some(&json!(32)));
        assert_eq!(wrong.get(KEY_AI_PROVIDER), Some(&json!("ollama")));
        assert_eq!(wrong.get("future"), Some(&json!({"a": 1})));
        assert_eq!(wrong.get("ai_model"), Some(&json!("llama3.2")));

        let mut newer = object(json!({"schema": 4, "future": {"a": 1}}));
        assert!(!migrate(&mut newer));
        Edit { doc: &mut newer }.set_ai_enabled(true);
        Edit { doc: &mut newer }.set_assistant_shown(false);
        Edit { doc: &mut newer }.set_ai_provider("openai");
        Edit { doc: &mut newer }.set_ai_max_steps(100);
        let saved: Value = serde_json::from_str(&encode(&newer)).expect("json");
        assert_eq!(saved[KEY_SCHEMA], json!(4));
        assert_eq!(saved["future"], json!({"a": 1}));
        assert_eq!(saved[KEY_AI_ENABLED], json!(true));
        assert_eq!(saved[KEY_ASSISTANT_SHOWN], json!(false));
        assert_eq!(saved[KEY_AI_PROVIDER], json!("openai"));
        assert_eq!(saved[KEY_AI_MAX_STEPS], json!(64));
    }

    #[test]
    fn a_wrong_type_stays_until_the_setter_replaces_it() {
        let mut doc = object(json!({
            "language": 1,
            "command_labels": "yes",
            "tool_labels": 0
        }));
        assert_eq!(read_language(&doc), Language::English);
        assert!(read_flag(&doc, KEY_COMMAND_LABELS));
        assert!(read_flag(&doc, KEY_TOOL_LABELS));
        Edit { doc: &mut doc }.set_language(Language::French);
        Edit { doc: &mut doc }.set_command_labels(false);
        assert_eq!(doc.get(KEY_LANGUAGE), Some(&json!("fr")));
        assert_eq!(doc.get(KEY_COMMAND_LABELS), Some(&json!(false)));
        assert_eq!(doc.get(KEY_TOOL_LABELS), Some(&json!(0)));
    }

    #[test]
    fn a_setter_leaves_unknown_keys_in_place() {
        let mut doc = object(json!({"future": {"a": 1}, "language": "nl"}));
        Edit { doc: &mut doc }.set_tool_labels(false);
        assert_eq!(doc.get("future"), Some(&json!({"a": 1})));
        assert_eq!(doc.get(KEY_LANGUAGE), Some(&json!("nl")));
        assert!(doc.get(KEY_COMMAND_LABELS).is_none());
    }

    #[test]
    fn a_newer_schema_and_unknown_keys_survive_a_save() {
        let mut doc = object(json!({"schema": 4, "future": {"a": 1}, "language": "nl"}));
        assert!(!migrate(&mut doc));
        Edit { doc: &mut doc }.set_tool_labels(false);
        let saved: Value = serde_json::from_str(&encode(&doc)).expect("json");
        assert_eq!(saved[KEY_SCHEMA], json!(4));
        assert_eq!(saved["future"], json!({"a": 1}));
        assert_eq!(saved[KEY_LANGUAGE], json!("nl"));
        assert_eq!(saved[KEY_TOOL_LABELS], json!(false));
        assert!(saved.get(KEY_COMMAND_LABELS).is_none());
    }

    #[test]
    fn a_non_integer_schema_is_left_alone() {
        let mut doc = object(json!({"schema": "1", "language": "de"}));
        assert!(!migrate(&mut doc));
        assert_eq!(doc.get(KEY_SCHEMA), Some(&json!("1")));
        assert_eq!(read_language(&doc), Language::German);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_session_writes_the_changed_key_and_leaves_a_broken_file() {
        let _guard = SessionTest::begin();
        let broken = "{not json";
        std::fs::write(&_guard.path, broken).unwrap();
        begin_session(None);
        update(|edit| edit.set_command_labels(false));
        assert_eq!(std::fs::read_to_string(&_guard.path).unwrap(), broken);
        assert!(!current().command_labels);

        std::fs::write(&_guard.path, "{\"extra\":true}\n").unwrap();
        begin_session(None);
        update(|edit| edit.set_tool_labels(false));
        let saved: Value =
            serde_json::from_str(&std::fs::read_to_string(&_guard.path).unwrap()).unwrap();
        assert_eq!(saved["extra"], json!(true));
        assert_eq!(saved[KEY_TOOL_LABELS], json!(false));
        assert!(saved.get(KEY_COMMAND_LABELS).is_none());
        assert!(saved.get(KEY_LANGUAGE).is_none());

        let _ = std::fs::remove_file(&_guard.path);
        begin_session(Some(Language::English));
        let saved: Value =
            serde_json::from_str(&std::fs::read_to_string(&_guard.path).unwrap()).unwrap();
        assert_eq!(saved[KEY_LANGUAGE], json!("en"));
        assert!(saved.get(KEY_TOOL_LABELS).is_none());

        remember_book(Path::new("/books/tune.book"));
        remember_instrument_folder(Path::new("/library"));
        remember_instrument(Path::new("/library/organ.instrumentbundle"));
        begin_session(None);
        assert_eq!(
            recent_books(),
            vec![stored_path(Path::new("/books/tune.book")).unwrap()]
        );
        assert_eq!(
            recent_instrument_folders(),
            vec![stored_path(Path::new("/library")).unwrap()]
        );
        assert_eq!(
            recent_instruments(),
            vec![stored_path(Path::new("/library/organ.instrumentbundle")).unwrap()]
        );
        let saved: Value =
            serde_json::from_str(&std::fs::read_to_string(&_guard.path).unwrap()).unwrap();
        assert_eq!(saved[KEY_LANGUAGE], json!("en"));
    }

    #[cfg(not(target_arch = "wasm32"))]
    struct SessionTest {
        path: std::path::PathBuf,
        dir: std::path::PathBuf,
        _lock: std::sync::MutexGuard<'static, ()>,
    }

    #[cfg(not(target_arch = "wasm32"))]
    impl SessionTest {
        fn begin() -> Self {
            static LOCK: Mutex<()> = Mutex::new(());
            let lock = LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
            let dir = std::env::temp_dir().join(format!(
                "aprint-preferences-{}-{}",
                std::process::id(),
                lock_token()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            *TEST_DIR.lock().unwrap_or_else(|poison| poison.into_inner()) = Some(dir.clone());
            Self {
                path: dir.join("preferences.json"),
                dir,
                _lock: lock,
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    impl Drop for SessionTest {
        fn drop(&mut self) {
            *TEST_DIR.lock().unwrap_or_else(|poison| poison.into_inner()) = None;
            let mut session = lock();
            *session = Session::empty();
            drop(session);
            let _ = std::fs::remove_dir_all(&self.dir);
            i18n::store_language(Language::English);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lock_token() -> u64 {
        use std::sync::atomic::{AtomicU64, Ordering};
        static TOKEN: AtomicU64 = AtomicU64::new(0);
        TOKEN.fetch_add(1, Ordering::Relaxed)
    }
}
