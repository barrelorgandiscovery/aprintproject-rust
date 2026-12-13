use thiserror::Error;

/// Failure while reading or writing a gamme, a book, or a MIDI file.
#[derive(Debug, Error)]
pub enum FormatError {
    #[error("{0}")]
    Message(String),

    #[error("gamme line {line}: {message}")]
    Gamme { line: usize, message: String },

    #[error(transparent)]
    Xml(#[from] quick_xml::Error),

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error(transparent)]
    Midi(#[from] midly::Error),
}

impl FormatError {
    pub(crate) fn message(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }

    pub(crate) fn gamme(line: usize, message: impl Into<String>) -> Self {
        Self::Gamme {
            line,
            message: message.into(),
        }
    }
}
