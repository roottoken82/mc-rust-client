use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProfilesError {
    #[error("storage error: {0}")]
    Storage(#[from] storage::StorageError),

    #[error("core error: {0}")]
    Core(#[from] vesper_core::CoreError),

    #[error("I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("profile `{0}` is locked")]
    Locked(String),

    #[error("profile not found: {0}")]
    NotFound(String),

    #[error("a profile named `{0}` already exists")]
    DuplicateName(String),

    #[error("invalid profile name: {0}")]
    InvalidName(String),
}

pub type Result<T, E = ProfilesError> = std::result::Result<T, E>;
