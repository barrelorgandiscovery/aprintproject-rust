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
#[cfg(any(test, target_arch = "wasm32"))]
mod example_book;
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
#[cfg(not(target_arch = "wasm32"))]
mod tool_desk;
mod tool_window;
mod view;
#[cfg(not(target_arch = "wasm32"))]
mod voice;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
mod web_book;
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
    studio::run(
        host,
        repository,
        book,
        AgentLink {
            inbox,
            client,
            local,
            server: None,
            port: aprint_host::AGENT_PORT,
        },
    )
}

/// How an agent reaches the studio.
#[cfg(not(target_arch = "wasm32"))]
pub struct AgentLink {
    /// Calls the window answers.
    pub inbox: aprint_host::AgentInbox,
    /// Sender of those calls, for a listener started later.
    pub client: aprint_host::AgentClient,
    /// Channel of the assistant inside the studio.
    pub local: Option<aprint_app::LocalMcp>,
    /// Listener already started by the launch.
    pub server: Option<aprint_app::McpServer>,
    /// Port of the listener the preferences start.
    pub port: u16,
}

/// Same as [`run`], with the agent channel the launch prepared.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_with_agent(
    host: aprint_host::Host,
    repository: Option<std::path::PathBuf>,
    book: Option<std::path::PathBuf>,
    language: Option<Language>,
    link: AgentLink,
) -> eframe::Result<()> {
    preferences::begin_session(language);
    studio::run(host, repository, book, link)
}

/// Serves MCP on standard input and output, without a window.
///
/// Returns when the caller closes standard input. The saved settings are read
/// and never written.
#[cfg(not(target_arch = "wasm32"))]
pub fn serve_stdio(
    host: aprint_host::Host,
    repository: Option<std::path::PathBuf>,
    book: Option<std::path::PathBuf>,
    language: Option<Language>,
) -> Result<(), String> {
    preferences::begin_reading_session(language);
    let (client, inbox) = aprint_host::agent_channel();
    let server = std::thread::Builder::new()
        .name("aprint-mcp-stdio".into())
        .spawn(move || aprint_app::serve_mcp_stdio(client))
        .map_err(|err| err.to_string())?;
    studio::serve_headless(host, repository, book, inbox);
    server
        .join()
        .unwrap_or_else(|_| Err("the MCP server stopped".into()))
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
