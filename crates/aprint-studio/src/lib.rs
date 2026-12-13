//! Book window for APrint Studio.
//!
//! Pitch colors are a display overlay computed from `TrackDef::Note`. They are
//! not stored on the hole and [`aprint_formats::write_book`] never sees them.

mod display_metrics;
mod editor_ui;
#[cfg(target_arch = "wasm32")]
mod files;
#[cfg(not(target_arch = "wasm32"))]
mod instrument_app;
mod instrument_editor;
mod scale_editor;
mod studio;
mod theme;
mod view;
#[cfg(target_arch = "wasm32")]
mod web;

pub use instrument_editor::InstrumentEditor;
pub use scale_editor::ScaleEditor;

/// Opens the studio window on `host` and runs until it closes.
///
/// `repository` is a folder of `.instrumentbundle` files opened at startup.
#[cfg(not(target_arch = "wasm32"))]
pub fn run(host: aprint_host::Host, repository: Option<std::path::PathBuf>) -> eframe::Result<()> {
    studio::run(host, repository)
}

/// Opens the instrument editor in its own window, without the book studio.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_instrument_editor(editor: InstrumentEditor) -> eframe::Result<()> {
    instrument_app::run(editor)
}
