//! `downloads` — queue-free download manager with progress, resume, checksum
//! verification and cancellation via drop.
//!
//! CONTRACT: this is the public surface the app and `modpacks`/`minecraft`
//! depend on. Do not change signatures without updating callers.

use std::path::Path;
use std::path::PathBuf;

use reqwest::Client;
use sha1::Sha1;
use sha2::Digest;
use sha2::Sha256;
use thiserror::Error;
use url::Url;

pub type Result<T, E = DownloadError> = std::result::Result<T, E>;

#[derive(Debug, Error)]
pub enum DownloadError {
    #[error("HTTP {status} for {url}: {message}")]
    Http {
        status: u16,
        url: String,
        message: String,
    },
    #[error("request failed for {url}: {source}")]
    Request {
        url: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("checksum mismatch for {path}: expected {expected}, got {actual}")]
    ChecksumMismatch {
        path: String,
        expected: String,
        actual: String,
    },
    #[error("I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid URL: {0}")]
    Url(#[from] url::ParseError),
    #[error("invalid checksum: {0}")]
    InvalidChecksum(String),
    #[error("resumable download of {url} lacks Content-Length")]
    NoContentLength { url: String },
}

/// A file integrity checksum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checksum {
    Sha1(String),
    Sha256(String),
    Md5(String),
}

/// Progress of an in-flight download. `total` is absent when unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DownloadProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
}

impl DownloadProgress {
    pub fn fraction(&self) -> Option<f32> {
        self.total.filter(|&t| t > 0).map(|t| self.downloaded as f32 / t as f32)
    }
}

/// A single download request.
#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub url: Url,
    pub dest: PathBuf,
    /// When set, the file is verified after download and removed on mismatch.
    pub checksum: Option<Checksum>,
    /// Resume from an existing partial file (`.part`) when the server supports it.
    pub resume: bool,
}

/// Shared HTTP client plus download helpers. Cheap to clone.
#[derive(Clone)]
pub struct DownloadManager {
    client: Client,
}

impl DownloadManager {
    /// Build a manager with the Vesper user agent.
    pub fn new() -> Result<Self> {
        let client = Client::builder()
            .user_agent(format!("vesper/{}", vesper_core::CLIENT_VERSION))
            .build()
            .map_err(|source| DownloadError::Request {
                url: "<client-builder>".to_string(),
                source,
            })?;
        Ok(Self { client })
    }

    pub fn with_client(client: Client) -> Self {
        Self { client }
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    /// GET a URL and deserialize the body as JSON.
    pub async fn fetch_json<T: serde::de::DeserializeOwned>(&self, url: &Url) -> Result<T> {
        // IMPLEMENT(agent: downloads)
        unimplemented!("fetch_json")
    }

    /// Download `req.url` to `req.dest`, reporting progress via `on_progress`.
    /// Writes to `dest.part` then atomically renames on success; verifies the
    /// checksum (if any) before the rename.
    pub async fn download(
        &self,
        req: &DownloadRequest,
        on_progress: impl FnMut(DownloadProgress),
    ) -> Result<()> {
        // IMPLEMENT(agent: downloads)
        let _ = (req, on_progress);
        unimplemented!("download")
    }

    /// Verify `path` against a checksum, returning `true` on match. A `None`
    /// checksum always verifies.
    pub fn verify_checksum(path: &Path, checksum: &Checksum) -> Result<bool> {
        // IMPLEMENT(agent: downloads)
        let _ = (path, checksum);
        unimplemented!("verify_checksum")
    }

    /// SHA-1 hex digest of a file.
    pub fn sha1_of(path: &Path) -> Result<String> {
        hash_file::<Sha1>(path)
    }

    /// SHA-256 hex digest of a file.
    pub fn sha256_of(path: &Path) -> Result<String> {
        hash_file::<Sha256>(path)
    }
}

fn hash_file<D: Digest + Default>(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|source| DownloadError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let mut hasher = D::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|source| DownloadError::Io {
            path: path.display().to_string(),
            source,
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}
