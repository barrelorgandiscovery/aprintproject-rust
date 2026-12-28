//! Book window for APrint Studio.
//!
//! Pitch colors are a display overlay computed from `TrackDef::Note`. They are
//! not stored on the hole and [`aprint_formats::write_book`] never sees them.

mod accelerators;
#[cfg(not(target_arch = "wasm32"))]
mod ai_secrets;
#[cfg(not(target_arch = "wasm32"))]
mod assistant_desk;
#[cfg(not(target_arch = "wasm32"))]
mod capture;
mod display_metrics;
mod editor_ui;
mod files;
mod i18n;
mod icons;
#[cfg(not(target_arch = "wasm32"))]
mod instrument_app;
mod instrument_editor;
mod instrument_pick;
mod issue_fix;
mod midi_import;
#[cfg(not(target_arch = "wasm32"))]
mod model_tool;
mod new_book;
mod preferences;
#[cfg(not(target_arch = "wasm32"))]
mod recognition;
mod scale_editor;
mod scale_view;
mod score_symbols;
mod score_view;
#[cfg(not(target_arch = "wasm32"))]
mod script_desk;
mod splash;
mod studio;
mod theme;
mod tool_window;
mod view;
#[cfg(not(target_arch = "wasm32"))]
mod voice;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
mod web_library;

pub use i18n::Language;
pub use instrument_editor::{InstrumentEditor, InstrumentWindow};
pub use scale_editor::ScaleEditor;

/// Opens the studio window on `host` and runs until it closes.
///
/// `repository` is a folder of `.instrumentbundle` files opened at startup.
/// `book` is a `.book` file opened in the window at startup.
/// Pass `language` to override the saved interface language. The override is saved.
#[cfg(not(target_arch = "wasm32"))]
pub fn run(
    host: aprint_host::Host,
    repository: Option<std::path::PathBuf>,
    book: Option<std::path::PathBuf>,
    language: Option<Language>,
) -> eframe::Result<()> {
    preferences::begin_session(language);
    let (client, inbox) = aprint_host::agent_channel();
    let local = aprint_app::start_local_mcp(client.clone()).ok();
    studio::run(host, repository, book, Some(inbox), Some(client), local)
}

/// Same as [`run`], and drains `agent` on the UI thread when it is present.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_with_agent(
    host: aprint_host::Host,
    repository: Option<std::path::PathBuf>,
    book: Option<std::path::PathBuf>,
    language: Option<Language>,
    agent: Option<aprint_host::AgentInbox>,
    client: Option<aprint_host::AgentClient>,
    local_mcp: Option<aprint_app::LocalMcp>,
) -> eframe::Result<()> {
    preferences::begin_session(language);
    studio::run(host, repository, book, agent, client, local_mcp)
}

/// Opens the recognition trainer in its own window.
///
/// Pass `language` to override the saved interface language. The override is saved.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_recognition(
    launch: recognition::Launch,
    language: Option<Language>,
) -> eframe::Result<()> {
    preferences::begin_session(language);
    recognition::run(launch)
}

/// What the recognition window opens. The studio menu opens an empty window.
#[cfg(not(target_arch = "wasm32"))]
pub use recognition::Launch as RecognitionLaunch;

/// Opens the instrument editor in its own window, without the book studio.
///
/// Pass `language` to override the saved interface language. The override is saved.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_instrument_editor(
    editor: InstrumentEditor,
    language: Option<Language>,
) -> eframe::Result<()> {
    preferences::begin_session(language);
    instrument_app::run(editor)
}
