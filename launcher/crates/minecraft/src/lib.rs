//! `minecraft` — version manifest, version JSON, library/asset resolution and
//! launch command construction. This crate only *computes* what to download and
//! how to launch; actual bytes come from the `downloads` crate.
//!
//! CONTRACT: public surface used by the app and `modpacks`. Keep signatures
//! stable; extend, don't break.

use std::path::PathBuf;
use std::process::Command;

use reqwest::Client;
use serde::Deserialize;
use thiserror::Error;
use url::Url;
use vesper_core::model::Channel;

pub type Result<T, E = MinecraftError> = std::result::Result<T, E>;

/// Mojang launcher meta endpoint for the version manifest.
pub const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Error)]
pub enum MinecraftError {
    #[error("request failed for {url}: {source}")]
    Request {
        url: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("invalid JSON from {url}: {source}")]
    Json {
        url: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("version `{0}` not found in manifest")]
    VersionNotFound(String),
    #[error("version `{0}` has no client download")]
    NoClientDownload(String),
    #[error("missing field `{0}` in version metadata")]
    MissingField(&'static str),
    #[error("invalid URL: {0}")]
    Url(#[from] url::ParseError),
}

// ---------------------------------------------------------------------------
// Version manifest
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct ManifestVersion {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
}

impl ManifestVersion {
    pub fn channel(&self) -> Channel {
        if self.kind == "snapshot" { Channel::Snapshot } else { Channel::Release }
    }
}

/// Parsed `version_manifest_v2.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct VersionManifest {
    pub versions: Vec<ManifestVersion>,
}

impl VersionManifest {
    pub async fn fetch(client: &Client) -> Result<Self> {
        // IMPLEMENT(agent: minecraft)
        let _ = client;
        unimplemented!("VersionManifest::fetch")
    }

    /// Versions of a given channel, newest first (manifest is already ordered).
    pub fn by_channel(&self, channel: Channel) -> Vec<&ManifestVersion> {
        self.versions
            .iter()
            .filter(|v| v.channel() == channel)
            .collect()
    }

    pub fn find(&self, id: &str) -> Option<&ManifestVersion> {
        self.versions.iter().find(|v| v.id == id)
    }
}

// ---------------------------------------------------------------------------
// Version JSON (Mojang schema subset)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub main_class: String,
    pub java_version: Option<JavaVersion>,
    pub assets: Option<String>,
    pub asset_index: AssetIndex,
    pub libraries: Vec<Library>,
    pub arguments: Option<Arguments>,
    pub minecraft_arguments: Option<String>,
    pub downloads: VersionDownloads,
}

#[derive(Debug, Clone, Deserialize)]
pub struct JavaVersion {
    pub major_version: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndex {
    pub id: String,
    pub sha1: String,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub name: String,
    pub downloads: Option<LibraryDownloads>,
    pub natives: Option<std::collections::HashMap<String, String>>,
    pub rules: Option<Vec<Rule>>,
    pub extract: Option<Extract>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LibraryDownloads {
    pub artifact: Option<Artifact>,
    pub classifiers: Option<std::collections::HashMap<String, Artifact>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Artifact {
    pub path: Option<String>,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    pub action: String,
    pub os: Option<OsRule>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OsRule {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Extract {
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Arguments {
    pub game: Vec<serde_json::Value>,
    pub jvm: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VersionDownloads {
    pub client: Artifact,
}

// ---------------------------------------------------------------------------
// Resolved model
// ---------------------------------------------------------------------------

/// A library after applying OS rules and native classification.
#[derive(Debug, Clone)]
pub struct ResolvedLibrary {
    /// Maven-ish name, e.g. `com.mojang:blocklist:1.0.10`.
    pub name: String,
    /// Relative path under the libraries directory.
    pub path: PathBuf,
    pub url: Option<Url>,
    pub sha1: Option<String>,
    /// When present, the library must be extracted into the natives dir.
    pub natives: Option<NativesSpec>,
}

#[derive(Debug, Clone)]
pub struct NativesSpec {
    pub classifier: String,
    pub exclude: Vec<String>,
}

/// An asset object from the (downloaded) asset index.
#[derive(Debug, Clone, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

/// The parsed asset index (`assets/indexes/<id>.json`).
#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndexFile {
    pub objects: std::collections::HashMap<String, AssetObject>,
}

/// Everything needed to launch, resolved from a `VersionJson`.
#[derive(Debug, Clone)]
pub struct VersionDetails {
    pub json: VersionJson,
    /// Resolved libraries for the current OS.
    pub libraries: Vec<ResolvedLibrary>,
}

impl VersionDetails {
    pub async fn fetch(client: &Client, manifest: &ManifestVersion) -> Result<Self> {
        // IMPLEMENT(agent: minecraft)
        let _ = (client, manifest);
        unimplemented!("VersionDetails::fetch")
    }

    pub fn id(&self) -> &str {
        &self.json.id
    }

    pub fn main_class(&self) -> &str {
        &self.json.main_class
    }

    /// Java major version required by this Minecraft version, if declared.
    pub fn required_java_major(&self) -> Option<u32> {
        self.json.java_version.as_ref().map(|j| j.major_version)
    }

    pub fn asset_index(&self) -> &AssetIndex {
        &self.json.asset_index
    }

    /// Download artifact for the client jar.
    pub fn client_download(&self) -> &Artifact {
        &self.json.downloads.client
    }

    /// Resolved game arguments with `${placeholders}` substituted.
    pub fn game_arguments(&self, ctx: &LaunchContext) -> Vec<String> {
        // IMPLEMENT(agent: minecraft)
        let _ = ctx;
        unimplemented!("game_arguments")
    }

    /// Resolved JVM arguments (before the user's extra args and memory flags).
    pub fn jvm_arguments(&self, ctx: &LaunchContext) -> Vec<String> {
        // IMPLEMENT(agent: minecraft)
        let _ = ctx;
        unimplemented!("jvm_arguments")
    }
}

/// Launch inputs assembled by the app and passed into [`build_launch_command`].
#[derive(Debug, Clone)]
pub struct LaunchContext {
    pub access_token: String,
    pub uuid: String,
    pub username: String,
    pub java_executable: PathBuf,
    pub game_dir: PathBuf,
    pub assets_dir: PathBuf,
    pub libraries_dir: PathBuf,
    pub natives_dir: PathBuf,
    pub memory_mb: u32,
    pub extra_jvm_args: Vec<String>,
}

/// Build the `java` command that starts the game. Callers spawn it via
/// `platform::spawn_detached`.
pub fn build_launch_command(ctx: &LaunchContext, version: &VersionDetails) -> Result<Command> {
    // IMPLEMENT(agent: minecraft)
    let _ = (ctx, version);
    unimplemented!("build_launch_command")
}

/// Compute the relative library path for a maven name (`group:artifact:version[:classifier]`).
pub fn library_path(name: &str) -> Result<PathBuf> {
    // IMPLEMENT(agent: minecraft)
    let _ = name;
    unimplemented!("library_path")
}

/// The OS classifier suffix used in native library selection (e.g. `natives-linux`).
pub fn natives_classifier(os: &str) -> &'static str {
    // IMPLEMENT(agent: minecraft)
    let _ = os;
    unimplemented!("natives_classifier")
}
