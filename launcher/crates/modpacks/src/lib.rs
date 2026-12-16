//! `modpacks` — Modrinth search/install, `.mrpack` import, safe ZIP extraction
//! and dependency/conflict detection.
//!
//! CONTRACT: public surface used by the app. Downloads go through the
//! `downloads` crate. No universal mod compatibility is claimed; conflicts are
//! detected and reported, never silently resolved.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::path::PathBuf;

use downloads::DownloadManager;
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

pub struct ModrinthClient {
    client: reqwest::Client,
}

impl ModrinthClient {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }

    /// Search Modrinth for projects (facets: project types mod/modpack).
    pub async fn search(&self, query: &str, limit: usize) -> Result<Vec<ModrinthSearchResult>> {
        // IMPLEMENT(agent: modpacks)
        let _ = (query, limit);
        unimplemented!("search")
    }

    /// List versions of a project, newest first.
    pub async fn versions(&self, slug: &str) -> Result<Vec<ModrinthVersion>> {
        // IMPLEMENT(agent: modpacks)
        let _ = slug;
        unimplemented!("versions")
    }

    /// Pick the latest version compatible with a game version + loader, and
    /// resolve its primary file into a [`ModrinthDownload`].
    pub async fn resolve_download(
        &self,
        slug: &str,
        game_version: &str,
        loader: &str,
    ) -> Result<ModrinthDownload> {
        // IMPLEMENT(agent: modpacks)
        let _ = (slug, game_version, loader);
        unimplemented!("resolve_download")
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
    // IMPLEMENT(agent: modpacks)
    let _ = archive;
    unimplemented!("parse_mrpack_index")
}

/// Install a `.mrpack` into `dest`: extract `overrides/`, download declared
/// files into `dest/mods/` (client env only), verify hashes.
pub async fn install_mrpack(
    archive: &Path,
    dest: &Path,
    downloader: &DownloadManager,
) -> Result<MrpackImportResult> {
    // IMPLEMENT(agent: modpacks)
    let _ = (archive, dest, downloader);
    unimplemented!("install_mrpack")
}

// ---------------------------------------------------------------------------
// Safe extraction & conflict detection
// ---------------------------------------------------------------------------

/// Extract a ZIP archive safely into `dest`, rejecting path traversal. Returns
/// the number of files written.
pub fn safe_extract(archive: &Path, dest: &Path) -> Result<usize> {
    // IMPLEMENT(agent: modpacks)
    let _ = (archive, dest);
    unimplemented!("safe_extract")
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
    // IMPLEMENT(agent: modpacks)
    let _ = (installed, incoming);
    unimplemented!("detect_conflicts")
}
