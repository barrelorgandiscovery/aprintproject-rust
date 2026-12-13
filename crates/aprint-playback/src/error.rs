/// Failure while rendering a book or opening an output device.
#[derive(Debug, thiserror::Error)]
pub enum PlayError {
    #[error("soundfont: {0}")]
    SoundFont(String),
    #[error("synthesizer: {0}")]
    Synthesizer(String),
    #[error("wav: {0}")]
    Wav(#[from] hound::Error),
    #[error("audio device: {0}")]
    Device(String),
}
