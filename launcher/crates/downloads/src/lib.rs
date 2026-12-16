//! `downloads` — queue-free download manager with progress, resume, checksum
//! verification and cancellation via drop.
//!
//! CONTRACT: this is the public surface the app and `modpacks`/`minecraft`
//! depend on. Do not change signatures without updating callers.

use std::path::Path;
use std::path::PathBuf;

use futures::StreamExt;
use reqwest::Client;
use reqwest::header::CONTENT_RANGE;
use reqwest::header::RANGE;
use sha1::Sha1;
use sha2::Digest;
use sha2::Sha256;
use thiserror::Error;
use tokio::io::AsyncWriteExt;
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
        let url_text = url.to_string();
        let response = self
            .client
            .get(url.clone())
            .send()
            .await
            .map_err(|source| DownloadError::Request {
                url: url_text.clone(),
                source,
            })?;
        if !response.status().is_success() {
            let status = response.status().as_u16();
            let message = response.text().await.unwrap_or_default();
            return Err(DownloadError::Http {
                status,
                url: url_text,
                message,
            });
        }
        response
            .json::<T>()
            .await
            .map_err(|source| DownloadError::Request {
                url: url_text,
                source,
            })
    }

    /// Download `req.url` to `req.dest`, reporting progress via `on_progress`.
    /// Writes to `dest.part` then atomically renames on success; verifies the
    /// checksum (if any) before the rename.
    pub async fn download(
        &self,
        req: &DownloadRequest,
        mut on_progress: impl FnMut(DownloadProgress),
    ) -> Result<()> {
        let url_text = req.url.to_string();
        if let Some(parent) = req.dest.parent().filter(|p| !p.as_os_str().is_empty()) {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|source| io_error(parent, source))?;
        }

        let part = part_path(&req.dest);
        let existing = if req.resume {
            match tokio::fs::metadata(&part).await {
                Ok(meta) => meta.len(),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => 0,
                Err(source) => return Err(io_error(&part, source)),
            }
        } else {
            remove_if_exists(&part).await?;
            0
        };

        let mut request = self.client.get(req.url.clone());
        if existing > 0 {
            request = request.header(RANGE, format!("bytes={existing}-"));
        }
        let response = request.send().await.map_err(|source| DownloadError::Request {
            url: url_text.clone(),
            source,
        })?;
        let status = response.status();

        let (append, start, total) = if existing > 0 && status == reqwest::StatusCode::PARTIAL_CONTENT
        {
            let range_total = response
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|value| value.to_str().ok())
                .and_then(parse_content_range_total);
            let total = range_total.or_else(|| response.content_length().map(|len| existing + len));
            if total.is_none() {
                return Err(DownloadError::NoContentLength { url: url_text });
            }
            (true, existing, total)
        } else if status.is_success() {
            // Either a fresh download, or the server ignored the Range header.
            (false, 0, response.content_length())
        } else {
            let status_code = status.as_u16();
            let message = response.text().await.unwrap_or_default();
            return Err(DownloadError::Http {
                status: status_code,
                url: url_text,
                message,
            });
        };

        let mut file = if append {
            tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&part)
                .await
                .map_err(|source| io_error(&part, source))?
        } else {
            tokio::fs::File::create(&part)
                .await
                .map_err(|source| io_error(&part, source))?
        };

        let mut downloaded = start;
        on_progress(DownloadProgress { downloaded, total });
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|source| DownloadError::Request {
                url: url_text.clone(),
                source,
            })?;
            file.write_all(&chunk)
                .await
                .map_err(|source| io_error(&part, source))?;
            downloaded += chunk.len() as u64;
            on_progress(DownloadProgress { downloaded, total });
        }
        file.flush()
            .await
            .map_err(|source| io_error(&part, source))?;
        drop(file);

        if let Some(checksum) = &req.checksum {
            let expected = validate_checksum(checksum)?;
            let actual = hash_for_checksum(&part, checksum)?;
            if !actual.eq_ignore_ascii_case(expected) {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(DownloadError::ChecksumMismatch {
                    path: req.dest.display().to_string(),
                    expected: expected.to_ascii_lowercase(),
                    actual,
                });
            }
        }

        if let Err(source) = tokio::fs::rename(&part, &req.dest).await {
            // Windows does not replace an existing destination atomically.
            if tokio::fs::try_exists(&req.dest).await.unwrap_or(false) {
                tokio::fs::remove_file(&req.dest)
                    .await
                    .map_err(|err| io_error(&req.dest, err))?;
                tokio::fs::rename(&part, &req.dest)
                    .await
                    .map_err(|err| io_error(&req.dest, err))?;
            } else {
                return Err(io_error(&req.dest, source));
            }
        }
        Ok(())
    }

    /// Verify `path` against a checksum, returning `true` on match. A `None`
    /// checksum always verifies.
    pub fn verify_checksum(path: &Path, checksum: &Checksum) -> Result<bool> {
        let expected = validate_checksum(checksum)?;
        let actual = hash_for_checksum(path, checksum)?;
        Ok(actual.eq_ignore_ascii_case(expected))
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

fn part_path(dest: &Path) -> PathBuf {
    let mut raw = dest.as_os_str().to_os_string();
    raw.push(".part");
    PathBuf::from(raw)
}

async fn remove_if_exists(path: &Path) -> Result<()> {
    match tokio::fs::remove_file(path).await {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(io_error(path, source)),
    }
}

fn io_error(path: &Path, source: std::io::Error) -> DownloadError {
    DownloadError::Io {
        path: path.display().to_string(),
        source,
    }
}

fn parse_content_range_total(value: &str) -> Option<u64> {
    let (_, total) = value.rsplit_once('/')?;
    if total == "*" {
        return None;
    }
    total.trim().parse().ok()
}

fn validate_checksum(checksum: &Checksum) -> Result<&str> {
    let (hex, len, label) = match checksum {
        Checksum::Sha1(hex) => (hex, 40, "SHA-1"),
        Checksum::Sha256(hex) => (hex, 64, "SHA-256"),
        Checksum::Md5(hex) => (hex, 32, "MD5"),
    };
    if hex.len() != len || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(DownloadError::InvalidChecksum(format!(
            "{label} expects {len} hex characters, got `{hex}`"
        )));
    }
    Ok(hex)
}

fn hash_for_checksum(path: &Path, checksum: &Checksum) -> Result<String> {
    match checksum {
        Checksum::Sha1(_) => hash_file::<Sha1>(path),
        Checksum::Sha256(_) => hash_file::<Sha256>(path),
        Checksum::Md5(_) => md5_file(path),
    }
}

fn md5_file(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|source| DownloadError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let mut ctx = md5::Context::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|source| DownloadError::Io {
            path: path.display().to_string(),
            source,
        })?;
        if n == 0 {
            break;
        }
        ctx.consume(&buf[..n]);
    }
    Ok(format!("{:x}", ctx.finalize()))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new() -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "vesper-downloads-test-{}-{id}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    fn serve_once(
        body: Vec<u8>,
        handler: impl FnOnce(&str) -> Vec<u8> + Send + 'static,
    ) -> (Url, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
        let addr = listener.local_addr().expect("local addr");
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept request");
            let mut request = Vec::new();
            let mut buf = [0u8; 1024];
            loop {
                let n = stream.read(&mut buf).expect("read request");
                if n == 0 {
                    break;
                }
                request.extend_from_slice(&buf[..n]);
                if request.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let request = String::from_utf8_lossy(&request).to_string();
            let response = if body.is_empty() {
                handler(&request)
            } else {
                let mut response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .into_bytes();
                response.extend_from_slice(&body);
                response
            };
            stream.write_all(&response).expect("write response");
            request
        });
        let url = Url::parse(&format!("http://{addr}/file.bin")).expect("url");
        (url, handle)
    }

    #[tokio::test]
    async fn downloads_to_part_then_renames_atomically() {
        let dir = TempDir::new();
        let dest = dir.path().join("payload.bin");
        let body = b"hello vesper downloads".to_vec();
        let expected_sha256 = {
            let mut hasher = Sha256::new();
            hasher.update(&body);
            hex::encode(hasher.finalize())
        };
        let (url, server) = serve_once(body.clone(), |_| Vec::new());
        let manager = DownloadManager::new().expect("manager");
        let request = DownloadRequest {
            url,
            dest: dest.clone(),
            checksum: Some(Checksum::Sha256(expected_sha256)),
            resume: false,
        };
        let mut progress = Vec::new();
        manager
            .download(&request, |p| progress.push(p))
            .await
            .expect("download");
        let request_head = server.join().expect("server");
        assert!(request_head.starts_with("GET /file.bin HTTP/1.1"));
        assert_eq!(std::fs::read(&dest).expect("read dest"), body);
        assert!(!part_path(&dest).exists());
        assert_eq!(
            progress.last().and_then(|p| p.total),
            Some(body.len() as u64)
        );
        assert_eq!(
            progress.last().map(|p| p.downloaded),
            Some(body.len() as u64)
        );
    }

    #[tokio::test]
    async fn checksum_mismatch_deletes_partial_file() {
        let dir = TempDir::new();
        let dest = dir.path().join("bad.bin");
        let (url, _server) = serve_once(b"corrupt bytes".to_vec(), |_| Vec::new());
        let manager = DownloadManager::new().expect("manager");
        let request = DownloadRequest {
            url,
            dest: dest.clone(),
            checksum: Some(Checksum::Sha256("0".repeat(64))),
            resume: false,
        };
        let err = manager
            .download(&request, |_| {})
            .await
            .expect_err("checksum mismatch");
        assert!(matches!(err, DownloadError::ChecksumMismatch { .. }));
        assert!(!dest.exists());
        assert!(!part_path(&dest).exists());
    }

    #[tokio::test]
    async fn resume_uses_range_and_appends() {
        let dir = TempDir::new();
        let dest = dir.path().join("resume.bin");
        let body = b"0123456789abcdefghijklmnopqrstuvwxyz".to_vec();
        let prefix_len = 10usize;
        std::fs::write(part_path(&dest), &body[..prefix_len]).expect("seed part");
        let full_body = body.clone();
        let (url, server) = serve_once(Vec::new(), move |request| {
            assert!(
                request.to_ascii_lowercase().contains("range: bytes=10-"),
                "expected range header, got: {request}"
            );
            let remaining = &full_body[prefix_len..];
            let mut response = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                remaining.len(),
                prefix_len,
                full_body.len() - 1,
                full_body.len()
            )
            .into_bytes();
            response.extend_from_slice(remaining);
            response
        });
        let manager = DownloadManager::new().expect("manager");
        let request = DownloadRequest {
            url,
            dest: dest.clone(),
            checksum: None,
            resume: true,
        };
        manager.download(&request, |_| {}).await.expect("resume");
        let _ = server.join().expect("server");
        assert_eq!(std::fs::read(&dest).expect("read dest"), body);
    }

    #[tokio::test]
    async fn resume_false_ignores_existing_part() {
        let dir = TempDir::new();
        let dest = dir.path().join("fresh.bin");
        std::fs::write(part_path(&dest), b"stale").expect("seed part");
        let body = b"fresh contents".to_vec();
        let (url, server) = serve_once(body.clone(), |_| Vec::new());
        let manager = DownloadManager::new().expect("manager");
        let request = DownloadRequest {
            url,
            dest: dest.clone(),
            checksum: None,
            resume: false,
        };
        manager.download(&request, |_| {}).await.expect("download");
        let request_head = server.join().expect("server");
        assert!(!request_head.to_ascii_lowercase().contains("range:"));
        assert_eq!(std::fs::read(&dest).expect("read dest"), body);
    }

    #[tokio::test]
    async fn checksum_algorithms_verify() {
        let dir = TempDir::new();
        let path = dir.path().join("digest.bin");
        std::fs::write(&path, b"abc").expect("write fixture");
        // Known digests for "abc".
        assert!(
            DownloadManager::verify_checksum(
                &path,
                &Checksum::Sha1("a9993e364706816aba3e25717850c26c9cd0d89d".into())
            )
            .expect("sha1")
        );
        assert!(
            DownloadManager::verify_checksum(
                &path,
                &Checksum::Sha256(
                    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into()
                )
            )
            .expect("sha256")
        );
        assert!(
            DownloadManager::verify_checksum(
                &path,
                &Checksum::Md5("900150983cd24fb0d6963f7d28e17f72".into())
            )
            .expect("md5")
        );
        assert!(
            !DownloadManager::verify_checksum(&path, &Checksum::Md5("0".repeat(32)))
                .expect("md5 mismatch")
        );
        assert!(matches!(
            DownloadManager::verify_checksum(&path, &Checksum::Md5("not-hex".into())),
            Err(DownloadError::InvalidChecksum(_))
        ));
    }

    #[tokio::test]
    async fn fetch_json_deserializes_body() {
        let (url, _server) = serve_once(br#"{"ok":true,"count":3}"#.to_vec(), |_| Vec::new());
        #[derive(serde::Deserialize, PartialEq, Debug)]
        struct Payload {
            ok: bool,
            count: u32,
        }
        let manager = DownloadManager::new().expect("manager");
        let payload: Payload = manager.fetch_json(&url).await.expect("fetch json");
        assert_eq!(
            payload,
            Payload {
                ok: true,
                count: 3
            }
        );
    }
}
