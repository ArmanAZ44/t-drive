use thiserror::Error;

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("invalid path or filename: {0}")]
    InvalidName(String),

    #[error("validation error: {0}")]
    Validation(String),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("already exists: {0}")]
    AlreadyExists(String),

    #[error("directory is not empty: {0}")]
    NotEmpty(String),

    #[error("foreign Inbox item cannot be modified or deleted without explicit permission")]
    ForeignReadOnly,

    #[error("secret protection error: {0}")]
    Secret(String),

    #[error("encryption error: {0}")]
    Crypto(String),

    #[error("vault is locked")]
    VaultLocked,

    #[error("insufficient disk space: need {needed} bytes, available {available} bytes")]
    DiskFull { needed: u64, available: u64 },

    #[error("conflict: {0}")]
    Conflict(String),

    #[error("caption tag error: {0}")]
    Tag(String),
}
