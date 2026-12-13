/// Failure while reading or writing the personal folder.
#[derive(Debug, thiserror::Error)]
pub enum RepoError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Message(String),
}
