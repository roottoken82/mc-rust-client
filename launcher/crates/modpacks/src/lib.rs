//! `modpacks` — Modrinth search/install, `.mrpack` import, safe ZIP extraction
//! and dependency/conflict detection.
//!
//! CONTRACT: public surface used by the app. Downloads go through the
//! `downloads` crate. No universal mod compatibility is claimed; conflicts are
//! detected and reported, never silently resolved.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use downloads::{Checksum, DownloadManager, DownloadRequest};
use serde::Deserialize;
use thiserror::Error;
use url::Url;
use vesper_core::model::{ModEntry, ModSource};

pub type Result<T, E = ModpacksError> = std::result::Result<T, E>;

/// Modrinth API base.
pub const MODRINTH_API: &str = "https://api.modrinth.com/v2";

#[derive(Debug, Error)]
pub enum ModpacksError {
    #[error("request failed: {0}")]
    Request(#[from] reqwest::Error),
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("download failed: {0}")]
    Download(#[from] downloads::DownloadError),
    #[error("I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("zip error: {0}")]
    Zip(String),
    #[error("unsafe archive entry `{0}` (path traversal)")]
    PathTraversal(String),
    #[error("archive entry `{0}` is missing a SHA-1 checksum")]
    MissingChecksum(String),
    #[error("refusing non-HTTPS download URL `{0}`")]
    InsecureDownload(String),
    #[error("project `{0}` not found on Modrinth")]
    ProjectNotFound(String),
    #[error("no compatible version of `{0}` found")]
    NoCompatibleVersion(String),
    #[error("missing index.json in modpack archive")]
    MissingIndex,
    #[error("modpack format version {0} is unsupported")]
    UnsupportedFormat(u32),
    #[error("invalid URL: {0}")]
    Url(#[from] url::ParseError),
}

fn io_err(path: &Path, source: std::io::Error) -> ModpacksError {
    ModpacksError::Io {
        path: path.display().to_string(),
        source,
    }
}

fn zip_err(source: zip::result::ZipError) -> ModpacksError {
    ModpacksError::Zip(source.to_string())
}

// ---------------------------------------------------------------------------
// Modrinth
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthSearchResult {
    pub slug: String,
    pub title: String,
    pub description: String,
    pub downloads: u64,
    pub categories: Vec<String>,
    pub project_type: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthFile {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    pub hashes: HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthVersion {
    pub id: String,
    pub name: String,
    pub version_number: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub files: Vec<ModrinthFile>,
}

/// A modrinth version + its download source, ready to install.
#[derive(Debug, Clone)]
pub struct ModrinthDownload {
    pub slug: String,
    pub title: String,
    pub version_id: String,
    pub version_number: String,
    pub file_name: String,
    pub url: Url,
    pub sha1: Option<String>,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
}

impl ModrinthDownload {
    pub fn to_mod_entry(&self) -> ModEntry {
        ModEntry {
            id: format!("modrinth:{}", self.slug),
            name: self.title.clone(),
            version_id: Some(self.version_id.clone()),
            file_name: self.file_name.clone(),
            source: ModSource::Modrinth,
            enabled: true,
        }
    }
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    hits: Vec<ModrinthSearchResult>,
}

pub struct ModrinthClient {
    client: reqwest::Client,
    base_url: String,
}

impl ModrinthClient {
    pub fn new(client: reqwest::Client) -> Self {
        Self {
            client,
            base_url: MODRINTH_API.to_string(),
        }
    }

    /// Build a client against an alternate API base (useful for proxies/tests).
    pub fn with_base_url(client: reqwest::Client, base_url: impl Into<String>) -> Self {
        Self {
            client,
            base_url: base_url.into().trim_end_matches('/').to_string(),
        }
    }

    /// Search Modrinth for projects (facets: project types mod/modpack).
    pub async fn search(&self, query: &str, limit: usize) -> Result<Vec<ModrinthSearchResult>> {
        let mut url = Url::parse(&format!("{}/search", self.base_url))?;
        let facets = r#"[["project_type:mod"],["project_type:modpack"]]"#;
        url.query_pairs_mut()
            .append_pair("query", query)
            .append_pair("limit", &limit.to_string())
            .append_pair("facets", facets);
        let response = self.client.get(url).send().await?.error_for_status()?;
        let body = response.text().await?;
        let parsed: SearchResponse = serde_json::from_str(&body)?;
        Ok(parsed.hits)
    }

    /// List versions of a project, newest first.
    pub async fn versions(&self, slug: &str) -> Result<Vec<ModrinthVersion>> {
        let url = Url::parse(&format!("{}/project/{}/version", self.base_url, slug))?;
        let response = self.client.get(url).send().await?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(ModpacksError::ProjectNotFound(slug.to_string()));
        }
        let body = response.error_for_status()?.text().await?;
        Ok(serde_json::from_str(&body)?)
    }

    /// Pick the latest version compatible with a game version + loader, and
    /// resolve its primary file into a [`ModrinthDownload`].
    pub async fn resolve_download(
        &self,
        slug: &str,
        game_version: &str,
        loader: &str,
    ) -> Result<ModrinthDownload> {
        let loader = loader.trim().to_ascii_lowercase();
        let versions = self.versions(slug).await?;
        let version = versions
            .into_iter()
            .find(|v| {
                v.game_versions.iter().any(|g| g == game_version)
                    && v.loaders
                        .iter()
                        .any(|l| l.trim().to_ascii_lowercase() == loader)
            })
            .ok_or_else(|| ModpacksError::NoCompatibleVersion(slug.to_string()))?;

        let file = version
            .files
            .iter()
            .find(|f| f.primary)
            .or_else(|| version.files.first())
            .ok_or_else(|| ModpacksError::NoCompatibleVersion(slug.to_string()))?;

        Ok(ModrinthDownload {
            slug: slug.to_string(),
            title: slug.to_string(),
            version_id: version.id,
            version_number: version.version_number,
            file_name: file.filename.clone(),
            url: Url::parse(&file.url)?,
            sha1: file.hashes.get("sha1").cloned(),
            game_versions: version.game_versions,
            loaders: version.loaders,
        })
    }
}

// ---------------------------------------------------------------------------
// .mrpack import
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackIndex {
    #[serde(rename = "formatVersion")]
    pub format_version: u32,
    pub game: String,
    #[serde(rename = "versionId")]
    pub version_id: String,
    pub name: String,
    #[serde(default)]
    pub summary: Option<String>,
    pub files: Vec<MrpackFile>,
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackFile {
    pub path: String,
    pub hashes: BTreeMap<String, String>,
    #[serde(default)]
    pub env: Option<MrpackEnv>,
    pub downloads: Vec<String>,
    #[serde(rename = "fileSize")]
    pub file_size: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MrpackEnv {
    pub client: String,
    pub server: String,
}

#[derive(Debug, Clone)]
pub struct MrpackImportResult {
    pub name: String,
    pub game_version: String,
    pub loader: String,
    pub version_id: String,
    pub files_installed: usize,
    pub overrides_applied: bool,
}

/// Read and parse `index.json` from a `.mrpack` archive.
pub fn parse_mrpack_index(archive: &Path) -> Result<MrpackIndex> {
    let file = File::open(archive).map_err(|source| io_err(archive, source))?;
    let mut zip = zip::ZipArchive::new(file).map_err(zip_err)?;
    let mut entry = match zip.by_name("index.json") {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Err(ModpacksError::MissingIndex),
        Err(err) => return Err(zip_err(err)),
    };
    let mut content = String::new();
    entry
        .read_to_string(&mut content)
        .map_err(|source| io_err(archive, source))?;
    let index: MrpackIndex = serde_json::from_str(&content)?;
    if index.format_version != 1 {
        return Err(ModpacksError::UnsupportedFormat(index.format_version));
    }
    Ok(index)
}

fn detect_loader(dependencies: &BTreeMap<String, String>) -> String {
    if dependencies.contains_key("fabric-loader") {
        "fabric".to_string()
    } else if dependencies.contains_key("forge") {
        "forge".to_string()
    } else if dependencies.contains_key("neoforge") {
        "neoforge".to_string()
    } else if dependencies.contains_key("quilt-loader") || dependencies.contains_key("quilt") {
        "quilt".to_string()
    } else {
        String::new()
    }
}

fn extract_prefix(zip: &mut zip::ZipArchive<File>, prefix: &str, dest: &Path) -> Result<usize> {
    let mut files = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(zip_err)?;
        let raw = entry.name().map_err(zip_err)?.into_owned();
        let Some(stripped) = raw.strip_prefix(prefix).filter(|s| !s.is_empty()) else {
            continue;
        };
        let rel = safe_relative_path(stripped)
            .ok_or_else(|| ModpacksError::PathTraversal(raw.clone()))?;
        let is_dir = entry.is_dir();
        let mode = entry.unix_mode();
        if write_zip_entry(&mut entry, is_dir, mode, &raw, &rel, dest)? {
            files += 1;
        }
    }
    Ok(files)
}

fn extract_overrides(archive: &Path, dest: &Path) -> Result<bool> {
    let file = File::open(archive).map_err(|source| io_err(archive, source))?;
    let mut zip = zip::ZipArchive::new(file).map_err(zip_err)?;
    let mut written = extract_prefix(&mut zip, "overrides/", dest)?;
    // Client-specific overrides are applied after shared overrides per mrpack.
    written += extract_prefix(&mut zip, "client-overrides/", dest)?;
    Ok(written > 0)
}

fn mod_target_path(path: &str) -> Result<PathBuf> {
    let rel =
        safe_relative_path(path).ok_or_else(|| ModpacksError::PathTraversal(path.to_string()))?;
    let rel = rel.strip_prefix("mods").unwrap_or(&rel);
    if rel.as_os_str().is_empty() {
        return Err(ModpacksError::PathTraversal(path.to_string()));
    }
    Ok(rel.to_path_buf())
}

/// Install a `.mrpack` into `dest`: extract `overrides/`, download declared
/// files into `dest/mods/` (client env only), verify hashes.
pub async fn install_mrpack(
    archive: &Path,
    dest: &Path,
    downloader: &DownloadManager,
) -> Result<MrpackImportResult> {
    let index = parse_mrpack_index(archive)?;
    std::fs::create_dir_all(dest).map_err(|source| io_err(dest, source))?;

    let overrides_applied = extract_overrides(archive, dest)?;

    let mods_dir = dest.join("mods");
    std::fs::create_dir_all(&mods_dir).map_err(|source| io_err(&mods_dir, source))?;

    let mut files_installed = 0;
    for file in &index.files {
        if file
            .env
            .as_ref()
            .is_some_and(|env| env.client.eq_ignore_ascii_case("unsupported"))
        {
            continue;
        }

        let rel = mod_target_path(&file.path)?;
        let target = mods_dir.join(rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|source| io_err(parent, source))?;
        }

        let url_str = file.downloads.first().ok_or_else(|| {
            ModpacksError::Zip(format!("file `{}` declares no download URL", file.path))
        })?;
        let sha1 = file
            .hashes
            .get("sha1")
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
            .ok_or_else(|| ModpacksError::MissingChecksum(file.path.clone()))?;
        let url = Url::parse(url_str)?;
        if url.scheme() != "https" {
            return Err(ModpacksError::InsecureDownload(url_str.clone()));
        }
        let request = DownloadRequest {
            url,
            dest: target,
            checksum: Some(Checksum::Sha1(sha1.to_string())),
            resume: false,
        };
        downloader.download(&request, |_| {}).await?;
        files_installed += 1;
    }

    Ok(MrpackImportResult {
        name: index.name,
        game_version: index
            .dependencies
            .get("minecraft")
            .cloned()
            .unwrap_or_default(),
        loader: detect_loader(&index.dependencies),
        version_id: index.version_id,
        files_installed,
        overrides_applied,
    })
}

// ---------------------------------------------------------------------------
// Safe extraction & conflict detection
// ---------------------------------------------------------------------------

/// Convert an archive-relative name to a safe relative path, rejecting
/// absolute paths, parent traversal and Windows drive/UNC prefixes.
fn safe_relative_path(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains('\0') {
        return None;
    }
    let normalized = name.replace('\\', "/");
    if normalized.starts_with('/') {
        return None;
    }
    let mut out = PathBuf::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains(':') {
            return None;
        }
        if part.ends_with('.') || part.ends_with(' ') {
            return None;
        }
        let trimmed = part.trim_matches(|c| c == '.' || c == ' ');
        if trimmed.is_empty() || trimmed == ".." {
            return None;
        }
        if is_windows_reserved_name(part) {
            return None;
        }
        out.push(part);
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

fn is_windows_reserved_name(component: &str) -> bool {
    let stem = component
        .split('.')
        .next()
        .unwrap_or(component)
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let bytes = stem.as_bytes();
    bytes.len() == 4
        && (stem.starts_with("COM") || stem.starts_with("LPT"))
        && matches!(bytes[3], b'1'..=b'9')
}

fn write_zip_entry<R: Read>(
    entry: &mut R,
    is_dir: bool,
    unix_mode: Option<u32>,
    raw: &str,
    rel: &Path,
    dest: &Path,
) -> Result<bool> {
    if let Some(mode) = unix_mode {
        if mode & 0o170000 == 0o120000 {
            return Err(ModpacksError::PathTraversal(raw.to_string()));
        }
    }
    let out_path = dest.join(rel);
    if is_dir {
        std::fs::create_dir_all(&out_path).map_err(|source| io_err(&out_path, source))?;
        return Ok(false);
    }
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| io_err(parent, source))?;
    }
    let mut out = File::create(&out_path).map_err(|source| io_err(&out_path, source))?;
    std::io::copy(entry, &mut out).map_err(|source| io_err(&out_path, source))?;
    Ok(true)
}

/// Extract a ZIP archive safely into `dest`, rejecting path traversal. Returns
/// the number of files written.
pub fn safe_extract(archive: &Path, dest: &Path) -> Result<usize> {
    let file = File::open(archive).map_err(|source| io_err(archive, source))?;
    let mut zip = zip::ZipArchive::new(file).map_err(zip_err)?;
    std::fs::create_dir_all(dest).map_err(|source| io_err(dest, source))?;

    let mut files = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(zip_err)?;
        let raw = entry.name().map_err(zip_err)?.into_owned();
        let rel =
            safe_relative_path(&raw).ok_or_else(|| ModpacksError::PathTraversal(raw.clone()))?;
        let is_dir = entry.is_dir();
        let mode = entry.unix_mode();
        if write_zip_entry(&mut entry, is_dir, mode, &raw, &rel, dest)? {
            files += 1;
        }
    }
    Ok(files)
}

/// A detected conflict between two mods.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModConflict {
    pub a: String,
    pub b: String,
    pub reason: String,
}

/// Detect conflicts between already-installed and incoming mods (same slug
/// with a different version, or same target file path). `ModEntry::id` is the
/// stable project id; `file_name` collisions are flagged too.
pub fn detect_conflicts(installed: &[ModEntry], incoming: &[ModEntry]) -> Vec<ModConflict> {
    let mut conflicts = Vec::new();
    for a in installed {
        for b in incoming {
            if a.id == b.id && a.version_id != b.version_id {
                conflicts.push(ModConflict {
                    a: a.id.clone(),
                    b: b.id.clone(),
                    reason: format!(
                        "different version: installed {:?}, incoming {:?}",
                        a.version_id, b.version_id
                    ),
                });
            } else if a.id != b.id && a.file_name == b.file_name {
                conflicts.push(ModConflict {
                    a: a.id.clone(),
                    b: b.id.clone(),
                    reason: format!("same target file name `{}`", b.file_name),
                });
            }
        }
    }
    conflicts
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicU64, Ordering};
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "vesper-modpacks-{label}-{}-{nanos}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn build_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut writer = ZipWriter::new(file);
        for (name, data) in entries {
            let options =
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            writer.start_file(*name, options).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }

    fn mod_entry(id: &str, version: Option<&str>, file_name: &str) -> ModEntry {
        ModEntry {
            id: id.to_string(),
            name: id.to_string(),
            version_id: version.map(str::to_string),
            file_name: file_name.to_string(),
            source: ModSource::Modrinth,
            enabled: true,
        }
    }

    #[test]
    fn parses_mrpack_index_from_zip() {
        let dir = temp_dir("index");
        let archive = dir.join("pack.mrpack");
        let index = br#"{
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "1.0.0",
            "name": "Test Pack",
            "summary": "A test modpack",
            "files": [{
                "path": "mods/example.jar",
                "hashes": {"sha1": "abc123"},
                "env": {"client": "required", "server": "optional"},
                "downloads": ["https://cdn.example/example.jar"],
                "fileSize": 42
            }],
            "dependencies": {"minecraft": "1.20.1", "fabric-loader": "0.15.0"}
        }"#;
        build_zip(&archive, &[("index.json", index)]);

        let parsed = parse_mrpack_index(&archive).unwrap();
        assert_eq!(parsed.format_version, 1);
        assert_eq!(parsed.game, "minecraft");
        assert_eq!(parsed.version_id, "1.0.0");
        assert_eq!(parsed.name, "Test Pack");
        assert_eq!(parsed.files.len(), 1);
        assert_eq!(parsed.files[0].path, "mods/example.jar");
        assert_eq!(parsed.files[0].hashes.get("sha1").unwrap(), "abc123");
        assert_eq!(parsed.files[0].env.as_ref().unwrap().client, "required");
        assert_eq!(parsed.dependencies.get("minecraft").unwrap(), "1.20.1");

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn parse_mrpack_index_reports_missing_and_unsupported() {
        let dir = temp_dir("index-errors");
        let no_index = dir.join("no-index.mrpack");
        build_zip(&no_index, &[("overrides/foo.txt", b"x")]);
        assert!(matches!(
            parse_mrpack_index(&no_index),
            Err(ModpacksError::MissingIndex)
        ));

        let bad_format = dir.join("bad-format.mrpack");
        build_zip(
            &bad_format,
            &[(
                "index.json",
                br#"{"formatVersion":2,"game":"minecraft","versionId":"1","name":"x","files":[]}"#,
            )],
        );
        assert!(matches!(
            parse_mrpack_index(&bad_format),
            Err(ModpacksError::UnsupportedFormat(2))
        ));

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn safe_extract_rejects_parent_traversal() {
        let dir = temp_dir("traversal");
        let archive = dir.join("evil.zip");
        build_zip(&archive, &[("../escape.txt", b"bad")]);
        let dest = dir.join("out");

        let err = safe_extract(&archive, &dest).unwrap_err();
        assert!(matches!(
            &err,
            ModpacksError::PathTraversal(name) if name == "../escape.txt"
        ));
        assert!(!dir.join("escape.txt").exists());

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn safe_relative_path_rejects_windows_reserved_and_trailing_chars() {
        for bad in [
            "CON",
            "con.txt",
            "NUL",
            "PRN.log",
            "AUX",
            "COM1",
            "com9.jar",
            "LPT1",
            "lpt9.log",
            "file.",
            "file ",
            "dir/file. /x",
            "...",
            "a/.../b",
            "C:evil",
        ] {
            assert!(
                safe_relative_path(bad).is_none(),
                "expected `{bad}` to be rejected"
            );
        }
        assert!(safe_relative_path("mods/converter.jar").is_some());
        assert!(safe_relative_path("mods/com10.jar").is_some());
        assert!(safe_relative_path("config/settings.txt").is_some());
    }

    #[tokio::test]
    async fn install_mrpack_requires_sha1_checksum() {
        let dir = temp_dir("missing-sha1");
        let archive = dir.join("pack.mrpack");
        let index = br#"{
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "1.0.0",
            "name": "Unverified Pack",
            "files": [{
                "path": "mods/example.jar",
                "hashes": {},
                "downloads": ["https://example.invalid/example.jar"],
                "fileSize": 1
            }],
            "dependencies": {"minecraft": "1.20.1"}
        }"#;
        build_zip(&archive, &[("index.json", index)]);
        let dest = dir.join("instance");
        let downloader = DownloadManager::with_client(reqwest::Client::new());

        let err = install_mrpack(&archive, &dest, &downloader)
            .await
            .unwrap_err();
        assert!(matches!(err, ModpacksError::MissingChecksum(_)));

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn install_mrpack_rejects_non_https_downloads() {
        let dir = temp_dir("insecure-url");
        let archive = dir.join("pack.mrpack");
        let index = br#"{
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "1.0.0",
            "name": "Insecure Pack",
            "files": [{
                "path": "mods/example.jar",
                "hashes": {"sha1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},
                "downloads": ["http://example.invalid/example.jar"],
                "fileSize": 1
            }],
            "dependencies": {"minecraft": "1.20.1"}
        }"#;
        build_zip(&archive, &[("index.json", index)]);
        let dest = dir.join("instance");
        let downloader = DownloadManager::with_client(reqwest::Client::new());

        let err = install_mrpack(&archive, &dest, &downloader)
            .await
            .unwrap_err();
        assert!(matches!(err, ModpacksError::InsecureDownload(_)));

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn safe_extract_rejects_absolute_and_windows_paths() {
        let dir = temp_dir("absolute");
        let dest = dir.join("out");

        let absolute = dir.join("absolute.zip");
        build_zip(&absolute, &[("/etc/evil", b"bad")]);
        assert!(matches!(
            safe_extract(&absolute, &dest),
            Err(ModpacksError::PathTraversal(_))
        ));

        let windows = dir.join("windows.zip");
        build_zip(&windows, &[("..\\evil.txt", b"bad")]);
        assert!(matches!(
            safe_extract(&windows, &dest),
            Err(ModpacksError::PathTraversal(_))
        ));

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn safe_extract_writes_files_under_dest() {
        let dir = temp_dir("extract");
        let archive = dir.join("ok.zip");
        build_zip(
            &archive,
            &[
                ("config/settings.txt", b"hello"),
                ("mods/example.jar", b"content"),
            ],
        );
        let dest = dir.join("out");

        let count = safe_extract(&archive, &dest).unwrap();
        assert_eq!(count, 2);
        assert_eq!(
            std::fs::read_to_string(dest.join("config/settings.txt")).unwrap(),
            "hello"
        );
        assert_eq!(
            std::fs::read(dest.join("mods/example.jar")).unwrap(),
            b"content"
        );

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn install_mrpack_applies_overrides_without_download_files() {
        let dir = temp_dir("install-overrides");
        let archive = dir.join("pack.mrpack");
        let index = br#"{
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "1.0.0",
            "name": "Overrides Pack",
            "files": [],
            "dependencies": {"minecraft": "1.20.1", "fabric-loader": "0.15.0"}
        }"#;
        build_zip(
            &archive,
            &[
                ("index.json", index),
                ("overrides/config/test.txt", b"shared"),
                ("client-overrides/config/client.txt", b"client"),
            ],
        );
        let dest = dir.join("instance");
        let downloader = DownloadManager::with_client(reqwest::Client::new());

        let result = install_mrpack(&archive, &dest, &downloader).await.unwrap();
        assert_eq!(result.name, "Overrides Pack");
        assert_eq!(result.game_version, "1.20.1");
        assert_eq!(result.loader, "fabric");
        assert_eq!(result.version_id, "1.0.0");
        assert_eq!(result.files_installed, 0);
        assert!(result.overrides_applied);
        assert_eq!(
            std::fs::read_to_string(dest.join("config/test.txt")).unwrap(),
            "shared"
        );
        assert_eq!(
            std::fs::read_to_string(dest.join("config/client.txt")).unwrap(),
            "client"
        );

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn install_mrpack_rejects_traversal_in_overrides() {
        let dir = temp_dir("install-traversal");
        let archive = dir.join("pack.mrpack");
        let index = br#"{
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "1.0.0",
            "name": "Evil Pack",
            "files": [],
            "dependencies": {"minecraft": "1.20.1"}
        }"#;
        build_zip(
            &archive,
            &[
                ("index.json", index),
                ("overrides/../../escape.txt", b"bad"),
            ],
        );
        let dest = dir.join("instance");
        let downloader = DownloadManager::with_client(reqwest::Client::new());

        let err = install_mrpack(&archive, &dest, &downloader)
            .await
            .unwrap_err();
        assert!(matches!(err, ModpacksError::PathTraversal(_)));
        assert!(!dir.join("escape.txt").exists());

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn detect_conflicts_version_and_file_name_cases() {
        let installed = vec![
            mod_entry("modrinth:sodium", Some("v1"), "sodium.jar"),
            mod_entry("modrinth:lithium", Some("l1"), "lithium.jar"),
            mod_entry("modrinth:same", Some("s1"), "same.jar"),
        ];
        let incoming = vec![
            // Same project id, different version (also same file name: one conflict).
            mod_entry("modrinth:sodium", Some("v2"), "sodium.jar"),
            // Different project id targeting the same file name as lithium.
            mod_entry("modrinth:other", Some("o1"), "lithium.jar"),
            // Exact same project version and file: no conflict.
            mod_entry("modrinth:same", Some("s1"), "same.jar"),
        ];

        let conflicts = detect_conflicts(&installed, &incoming);
        assert_eq!(conflicts.len(), 2);
        assert!(conflicts.iter().any(|c| {
            c.a == "modrinth:sodium" && c.b == "modrinth:sodium" && c.reason.contains("version")
        }));
        assert!(conflicts.iter().any(|c| {
            c.a == "modrinth:lithium" && c.b == "modrinth:other" && c.reason.contains("lithium.jar")
        }));
    }

    #[tokio::test]
    async fn resolve_download_picks_newest_compatible_primary_file() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let body = r#"[
            {
                "id": "newer-incompatible",
                "name": "Newer",
                "version_number": "2.0.0",
                "game_versions": ["1.21.1"],
                "loaders": ["fabric"],
                "files": [
                    {
                        "url": "https://cdn.example/newer.jar",
                        "filename": "newer.jar",
                        "primary": true,
                        "hashes": {"sha1": "newer"}
                    }
                ]
            },
            {
                "id": "matched",
                "name": "Match",
                "version_number": "1.5.0",
                "game_versions": ["1.20.1"],
                "loaders": ["forge", "Fabric"],
                "files": [
                    {
                        "url": "https://cdn.example/secondary.jar",
                        "filename": "secondary.jar",
                        "primary": false,
                        "hashes": {"sha1": "secondary"}
                    },
                    {
                        "url": "https://cdn.example/primary.jar",
                        "filename": "primary.jar",
                        "primary": true,
                        "hashes": {"sha1": "deadbeef"}
                    }
                ]
            },
            {
                "id": "older-compatible",
                "name": "Older",
                "version_number": "1.0.0",
                "game_versions": ["1.20.1"],
                "loaders": ["fabric"],
                "files": [
                    {
                        "url": "https://cdn.example/older.jar",
                        "filename": "older.jar",
                        "primary": true,
                        "hashes": {"sha1": "older"}
                    }
                ]
            }
        ]"#;

        let body_len = body.len();
        let body_owned = body.to_string();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap();
            let request = String::from_utf8_lossy(&buf[..n]).into_owned();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {body_len}\r\nConnection: close\r\n\r\n{body_owned}"
            );
            stream.write_all(response.as_bytes()).unwrap();
            stream.flush().unwrap();
            request
        });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let modrinth = ModrinthClient::with_base_url(client, format!("http://{addr}"));
        let download = modrinth
            .resolve_download("sodium", "1.20.1", "fabric")
            .await
            .unwrap();
        let request = server.join().unwrap();

        assert!(request.starts_with("GET /project/sodium/version "));
        assert_eq!(download.slug, "sodium");
        assert_eq!(download.version_id, "matched");
        assert_eq!(download.version_number, "1.5.0");
        assert_eq!(download.file_name, "primary.jar");
        assert_eq!(download.url.as_str(), "https://cdn.example/primary.jar");
        assert_eq!(download.sha1.as_deref(), Some("deadbeef"));
        assert_eq!(download.game_versions, vec!["1.20.1".to_string()]);
        assert_eq!(
            download.loaders,
            vec!["forge".to_string(), "Fabric".to_string()]
        );
    }
}
