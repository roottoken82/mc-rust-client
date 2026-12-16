use thiserror::Error;

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("process spawn failed for `{cmd}`: {source}")]
    Spawn {
        cmd: String,
        #[source]
        source: std::io::Error,
    },

    #[error("could not determine a data directory (no HOME/APPDATA)")]
    NoDataDir,
}

pub type Result<T, E = PlatformError> = std::result::Result<T, E>;
