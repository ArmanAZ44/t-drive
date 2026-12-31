use tdrive_core::CoreError;
use tdrive_telegram::TelegramError;
use thiserror::Error;

pub type FsResult<T> = Result<T, FsError>;

#[derive(Debug, Error)]
pub enum FsError {
    #[error(transparent)]
    Core(#[from] CoreError),

    #[error(transparent)]
    Telegram(#[from] TelegramError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("already exists: {0}")]
    AlreadyExists(String),

    #[error("not a directory: {0}")]
    NotDirectory(String),

    #[error("is a directory: {0}")]
    IsDirectory(String),

    #[error("operation blocked: {0}")]
    AccessDenied(String),

    #[error("WinFsp unavailable: {0}")]
    WinFspUnavailable(String),

    #[error("filesystem error: {0}")]
    Other(String),
}
