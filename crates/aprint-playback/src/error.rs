/// Failure while rendering a book or opening an output device.
#[derive(Debug, thiserror::Error)]
pub enum PlayError {
    #[error("soundfont: {0}")]
    SoundFont(String),
    #[error("synthesizer: {0}")]
    Synthesizer(String),
    #[error("wav: {0}")]
    Wav(#[from] hound::Error),
    #[error("ogg: {0}")]
    Ogg(String),
    #[error("audio device: {0}")]
    Device(String),
    /// The caller asked the render to stop. No file is written.
    #[error("export cancelled")]
    Cancelled,
}
