//! `minecraft` — version manifest, version JSON, library/asset resolution and
//! launch command construction. This crate only *computes* what to download and
//! how to launch; actual bytes come from the `downloads` crate.
//!
//! CONTRACT: public surface used by the app and `modpacks`. Keep signatures
//! stable; extend, don't break.

use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use reqwest::Client;
use rosty_core::model::Channel;
use serde::Deserialize;
use thiserror::Error;
use url::Url;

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
    #[error("invalid library name `{0}`")]
    InvalidLibraryName(String),
    #[error("invalid library path `{0}`")]
    InvalidLibraryPath(String),
    #[error("I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("archive error at {path}: {message}")]
    Archive { path: String, message: String },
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
        if self.kind == "snapshot" {
            Channel::Snapshot
        } else {
            Channel::Release
        }
    }
}

/// Parsed `version_manifest_v2.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct VersionManifest {
    pub versions: Vec<ManifestVersion>,
}

impl VersionManifest {
    pub async fn fetch(client: &Client) -> Result<Self> {
        let url = VERSION_MANIFEST_URL;
        let response = client
            .get(url)
            .send()
            .await
            .map_err(|source| MinecraftError::Request {
                url: url.to_string(),
                source,
            })?;
        let response = response
            .error_for_status()
            .map_err(|source| MinecraftError::Request {
                url: url.to_string(),
                source,
            })?;
        let bytes = response
            .bytes()
            .await
            .map_err(|source| MinecraftError::Request {
                url: url.to_string(),
                source,
            })?;
        serde_json::from_slice(&bytes).map_err(|source| MinecraftError::Json {
            url: url.to_string(),
            source,
        })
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
    #[serde(rename = "majorVersion", alias = "major_version")]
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
    pub natives: Option<HashMap<String, String>>,
    pub rules: Option<Vec<Rule>>,
    pub extract: Option<Extract>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LibraryDownloads {
    pub artifact: Option<Artifact>,
    pub classifiers: Option<HashMap<String, Artifact>>,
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
    #[serde(default)]
    pub game: Vec<serde_json::Value>,
    #[serde(default)]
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
    pub objects: HashMap<String, AssetObject>,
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
        let url = Url::parse(&manifest.url)?;
        let url_text = url.to_string();
        let response = client
            .get(url)
            .send()
            .await
            .map_err(|source| MinecraftError::Request {
                url: url_text.clone(),
                source,
            })?;
        let response = response
            .error_for_status()
            .map_err(|source| MinecraftError::Request {
                url: url_text.clone(),
                source,
            })?;
        let bytes = response
            .bytes()
            .await
            .map_err(|source| MinecraftError::Request {
                url: url_text.clone(),
                source,
            })?;
        let json: VersionJson =
            serde_json::from_slice(&bytes).map_err(|source| MinecraftError::Json {
                url: url_text,
                source,
            })?;
        let libraries = resolve_libraries(&json.libraries)?;
        Ok(Self { json, libraries })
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
        let os = current_os_key();
        let raw = if let Some(arguments) = &self.json.arguments {
            argument_values(&arguments.game, os)
        } else if let Some(legacy) = &self.json.minecraft_arguments {
            legacy.split_whitespace().map(str::to_string).collect()
        } else {
            Vec::new()
        };
        substitute_arguments(raw, &self.substitution_vars(ctx))
    }

    /// Resolved JVM arguments (before the user's extra args and memory flags).
    pub fn jvm_arguments(&self, ctx: &LaunchContext) -> Vec<String> {
        let raw = self
            .json
            .arguments
            .as_ref()
            .map(|arguments| argument_values(&arguments.jvm, current_os_key()))
            .unwrap_or_default();
        substitute_arguments(raw, &self.substitution_vars(ctx))
    }

    /// Extract all native classifier jars into `natives_dir`, honoring each
    /// library's exclude prefixes.
    pub fn extract_natives(&self, libraries_dir: &Path, natives_dir: &Path) -> Result<()> {
        let native_libs: Vec<&ResolvedLibrary> = self
            .libraries
            .iter()
            .filter(|library| library.natives.is_some())
            .collect();
        if native_libs.is_empty() {
            return Ok(());
        }
        std::fs::create_dir_all(natives_dir).map_err(|source| io_error(natives_dir, source))?;
        for library in native_libs {
            let jar_path = library_join(libraries_dir, &library.path)?;
            let file = File::open(&jar_path).map_err(|source| io_error(&jar_path, source))?;
            let mut archive =
                zip::ZipArchive::new(file).map_err(|err| archive_error(&jar_path, &err))?;
            let exclude = library
                .natives
                .as_ref()
                .map(|natives| natives.exclude.as_slice())
                .unwrap_or_default();
            for index in 0..archive.len() {
                let mut entry = archive
                    .by_index(index)
                    .map_err(|err| archive_error(&jar_path, &err))?;
                if entry.is_dir() {
                    continue;
                }
                let name = entry
                    .name()
                    .map_err(|err| archive_error(&jar_path, &err))?
                    .into_owned();
                if is_excluded(&name, exclude) {
                    continue;
                }
                let Some(relative) = entry.enclosed_name() else {
                    continue;
                };
                if is_excluded(&relative.to_string_lossy(), exclude) {
                    continue;
                }
                let out_path = natives_dir.join(relative);
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent).map_err(|source| io_error(parent, source))?;
                }
                let mut out_file =
                    File::create(&out_path).map_err(|source| io_error(&out_path, source))?;
                std::io::copy(&mut entry, &mut out_file)
                    .map_err(|source| io_error(&out_path, source))?;
            }
        }
        Ok(())
    }

    fn classpath(&self, ctx: &LaunchContext) -> String {
        let separator = if cfg!(windows) { ";" } else { ":" };
        let mut entries = Vec::with_capacity(self.libraries.len() + 1);
        entries.push(self.client_jar_path(ctx).display().to_string());
        for library in &self.libraries {
            entries.push(ctx.libraries_dir.join(&library.path).display().to_string());
        }
        entries.join(separator)
    }

    fn client_jar_path(&self, ctx: &LaunchContext) -> PathBuf {
        ctx.game_dir
            .join("versions")
            .join(self.id())
            .join(format!("{}.jar", self.id()))
    }

    fn substitution_vars(&self, ctx: &LaunchContext) -> Vec<(&'static str, String)> {
        vec![
            ("auth_player_name", ctx.username.clone()),
            ("auth_uuid", ctx.uuid.clone()),
            ("auth_access_token", ctx.access_token.clone()),
            ("game_directory", ctx.game_dir.display().to_string()),
            ("assets_root", ctx.assets_dir.display().to_string()),
            ("assets_index_name", self.json.asset_index.id.clone()),
            ("version_name", self.json.id.clone()),
            ("natives_directory", ctx.natives_dir.display().to_string()),
            ("classpath", self.classpath(ctx)),
            ("library_directory", ctx.libraries_dir.display().to_string()),
        ]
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
    for library in &version.libraries {
        validate_library_path(&library.path)?;
    }
    version.extract_natives(&ctx.libraries_dir, &ctx.natives_dir)?;

    let classpath = version.classpath(ctx);
    let jvm_arguments = version.jvm_arguments(ctx);
    let game_arguments = version.game_arguments(ctx);
    let has_classpath_flag = jvm_arguments
        .iter()
        .any(|arg| matches!(arg.as_str(), "-cp" | "-classpath" | "--class-path"));

    let mut command = Command::new(&ctx.java_executable);
    if !ctx.game_dir.as_os_str().is_empty() {
        command.current_dir(&ctx.game_dir);
    }
    command.arg(format!("-Xmx{}M", ctx.memory_mb));
    for arg in &jvm_arguments {
        command.arg(arg);
    }
    for arg in &ctx.extra_jvm_args {
        command.arg(arg);
    }
    if !has_classpath_flag {
        command.arg("-cp");
        command.arg(&classpath);
    }
    command.arg(version.main_class());
    for arg in &game_arguments {
        command.arg(arg);
    }
    Ok(command)
}

/// Compute the relative library path for a maven name (`group:artifact:version[:classifier]`).
pub fn library_path(name: &str) -> Result<PathBuf> {
    let parts: Vec<&str> = name.split(':').collect();
    if !(parts.len() == 3 || parts.len() == 4)
        || parts
            .iter()
            .any(|part| part.is_empty() || part.contains('/') || part.contains('\\'))
    {
        return Err(MinecraftError::InvalidLibraryName(name.to_string()));
    }
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let mut file_name = format!("{artifact}-{version}");
    if let Some(classifier) = parts.get(3) {
        file_name.push('-');
        file_name.push_str(classifier);
    }
    file_name.push_str(".jar");
    Ok(PathBuf::from(group)
        .join(artifact)
        .join(version)
        .join(file_name))
}

/// The OS classifier suffix used in native library selection (e.g. `natives-linux`).
pub fn natives_classifier(os: &str) -> &'static str {
    match os {
        "windows" => "natives-windows",
        "macos" | "osx" | "darwin" => "natives-macos",
        "linux" => "natives-linux",
        _ => "natives-linux",
    }
}

// ---------------------------------------------------------------------------
// Resolution helpers
// ---------------------------------------------------------------------------

fn current_os_key() -> &'static str {
    match std::env::consts::OS {
        "macos" => "osx",
        other => other,
    }
}

fn normalize_os(os: &str) -> &str {
    match os {
        "macos" | "darwin" => "osx",
        other => other,
    }
}

fn os_matches(rule_os: &str, os: &str) -> bool {
    normalize_os(rule_os) == normalize_os(os)
}

fn rules_allow(rules: Option<&[Rule]>, os: &str) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        let matches = rule
            .os
            .as_ref()
            .map(|rule_os| os_matches(&rule_os.name, os))
            .unwrap_or(true);
        if matches {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

fn resolve_libraries(libraries: &[Library]) -> Result<Vec<ResolvedLibrary>> {
    let os = current_os_key();
    let mut resolved = Vec::new();
    for library in libraries {
        if !rules_allow(library.rules.as_deref(), os) {
            continue;
        }
        let downloads = library.downloads.as_ref();
        let artifact = downloads.and_then(|downloads| downloads.artifact.as_ref());
        let classifier = native_classifier_for(library, os);

        if let Some(artifact) = artifact {
            resolved.push(resolved_from_artifact(library, artifact, None, None)?);
        } else if classifier.is_none() {
            let path = validate_library_path(&library_path(&library.name)?)?;
            let url = library_base_url(library, &path);
            resolved.push(ResolvedLibrary {
                name: library.name.clone(),
                path,
                url,
                sha1: None,
                natives: None,
            });
        }

        if let Some(classifier) = classifier {
            let exclude = library
                .extract
                .as_ref()
                .map(|extract| extract.exclude.clone())
                .unwrap_or_default();
            let natives = Some(NativesSpec {
                classifier: classifier.clone(),
                exclude,
            });
            let native_artifact = downloads
                .and_then(|downloads| downloads.classifiers.as_ref())
                .and_then(|classifiers| classifiers.get(&classifier));
            if let Some(artifact) = native_artifact {
                resolved.push(resolved_from_artifact(
                    library,
                    artifact,
                    natives,
                    Some(&classifier),
                )?);
            } else {
                let path =
                    validate_library_path(&maven_classifier_path(&library.name, &classifier)?)?;
                let url = library_base_url(library, &path);
                resolved.push(ResolvedLibrary {
                    name: library.name.clone(),
                    path,
                    url,
                    sha1: None,
                    natives,
                });
            }
        }
    }
    Ok(resolved)
}

fn native_classifier_for(library: &Library, os: &str) -> Option<String> {
    if let Some(natives) = &library.natives {
        if let Some(classifier) = natives.get(os) {
            return Some(classifier.clone());
        }
        for (key, classifier) in natives {
            if os_matches(key, os) {
                return Some(classifier.clone());
            }
        }
        return None;
    }
    let derived = natives_classifier(os);
    library
        .downloads
        .as_ref()
        .and_then(|downloads| downloads.classifiers.as_ref())
        .filter(|classifiers| classifiers.contains_key(derived))
        .map(|_| derived.to_string())
}

fn resolved_from_artifact(
    library: &Library,
    artifact: &Artifact,
    natives: Option<NativesSpec>,
    fallback_classifier: Option<&str>,
) -> Result<ResolvedLibrary> {
    let path = match artifact.path.as_deref().filter(|path| !path.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => match fallback_classifier {
            Some(classifier) => maven_classifier_path(&library.name, classifier)?,
            None => library_path(&library.name)?,
        },
    };
    let path = validate_library_path(&path)?;
    Ok(ResolvedLibrary {
        name: library.name.clone(),
        path,
        url: resolve_artifact_url(library, &artifact.url),
        sha1: Some(artifact.sha1.clone()).filter(|sha1| !sha1.is_empty()),
        natives,
    })
}

fn maven_classifier_path(name: &str, classifier: &str) -> Result<PathBuf> {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() == 3 {
        library_path(&format!("{name}:{classifier}"))
    } else {
        library_path(name)
    }
}

fn resolve_artifact_url(library: &Library, raw: &str) -> Option<Url> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(url) = Url::parse(trimmed) {
        return Some(url);
    }
    let base = Url::parse(library.url.as_deref()?).ok()?;
    base.join(trimmed).ok()
}

fn library_base_url(library: &Library, path: &Path) -> Option<Url> {
    let mut base_text = library.url.clone()?;
    if !base_text.ends_with('/') {
        base_text.push('/');
    }
    let base = Url::parse(&base_text).ok()?;
    let relative = path.to_string_lossy().replace('\\', "/");
    base.join(&relative).ok()
}

// ---------------------------------------------------------------------------
// Argument helpers
// ---------------------------------------------------------------------------

fn argument_values(values: &[serde_json::Value], os: &str) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        match value {
            serde_json::Value::String(text) => out.push(text.clone()),
            serde_json::Value::Object(map) => {
                let rules: Option<Vec<Rule>> = map
                    .get("rules")
                    .and_then(|rules| serde_json::from_value(rules.clone()).ok());
                if !rules_allow(rules.as_deref(), os) {
                    continue;
                }
                match map.get("value") {
                    Some(serde_json::Value::String(text)) => out.push(text.clone()),
                    Some(serde_json::Value::Array(items)) => {
                        for item in items {
                            if let Some(text) = item.as_str() {
                                out.push(text.to_string());
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}

fn substitute_arguments(raw: Vec<String>, vars: &[(&'static str, String)]) -> Vec<String> {
    raw.into_iter()
        .filter_map(|argument| {
            let mut result = argument;
            for (key, value) in vars {
                let token = format!("${{{key}}}");
                if result.contains(&token) {
                    result = result.replace(&token, value);
                }
            }
            if result.contains("${") {
                None
            } else {
                Some(result)
            }
        })
        .collect()
}

fn is_excluded(name: &str, excludes: &[String]) -> bool {
    excludes
        .iter()
        .any(|prefix| !prefix.is_empty() && name.starts_with(prefix))
}

/// Validate a library relative path and ensure it cannot escape the libraries dir.
fn validate_library_path(rel: &Path) -> Result<PathBuf> {
    let raw = rel.as_os_str().to_string_lossy();
    if raw.is_empty() || raw.contains('\0') {
        return Err(MinecraftError::InvalidLibraryPath(raw.into_owned()));
    }
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') || normalized.contains(':') {
        return Err(MinecraftError::InvalidLibraryPath(raw.into_owned()));
    }
    let mut clean = PathBuf::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(MinecraftError::InvalidLibraryPath(raw.into_owned()));
        }
        clean.push(part);
    }
    if clean.as_os_str().is_empty() {
        return Err(MinecraftError::InvalidLibraryPath(raw.into_owned()));
    }
    Ok(clean)
}

fn library_join(libraries_dir: &Path, rel: &Path) -> Result<PathBuf> {
    let clean = validate_library_path(rel)?;
    let joined = libraries_dir.join(&clean);
    if !joined.starts_with(libraries_dir) {
        return Err(MinecraftError::InvalidLibraryPath(
            rel.display().to_string(),
        ));
    }
    Ok(joined)
}

fn io_error(path: &Path, source: std::io::Error) -> MinecraftError {
    MinecraftError::Io {
        path: path.display().to_string(),
        source,
    }
}

fn archive_error(path: &Path, error: &zip::result::ZipError) -> MinecraftError {
    MinecraftError::Archive {
        path: path.display().to_string(),
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new() -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("rosty-minecraft-test-{}-{id}", std::process::id()));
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

    fn sample_version_json() -> VersionJson {
        serde_json::from_str(
            r#"{
                "id": "1.20.1",
                "type": "release",
                "mainClass": "net.minecraft.client.main.Main",
                "javaVersion": { "majorVersion": 17 },
                "assets": "5",
                "assetIndex": {
                    "id": "5",
                    "sha1": "0000000000000000000000000000000000000000",
                    "url": "https://example.invalid/assets.json"
                },
                "arguments": {
                    "game": [
                        "--username", "${auth_player_name}",
                        "--uuid", "${auth_uuid}",
                        "--accessToken", "${auth_access_token}",
                        "--gameDir", "${game_directory}",
                        "--assetsDir", "${assets_root}",
                        "--assetIndex", "${assets_index_name}",
                        "--version", "${version_name}",
                        "${version_type}"
                    ],
                    "jvm": [
                        "-Djava.library.path=${natives_directory}",
                        "-Dlibrary.dir=${library_directory}",
                        "-cp", "${classpath}"
                    ]
                },
                "libraries": [
                    {
                        "name": "com.example:alpha:1.0",
                        "downloads": {
                            "artifact": {
                                "path": "com/example/alpha/1.0/alpha-1.0.jar",
                                "sha1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                                "size": 10,
                                "url": "https://example.invalid/alpha.jar"
                            }
                        }
                    }
                ],
                "downloads": {
                    "client": {
                        "sha1": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                        "size": 100,
                        "url": "https://example.invalid/client.jar"
                    }
                }
            }"#,
        )
        .expect("parse fixture")
    }

    fn sample_context(root: &Path) -> LaunchContext {
        LaunchContext {
            access_token: "token-123".into(),
            uuid: "uuid-456".into(),
            username: "Steve".into(),
            java_executable: PathBuf::from("/usr/bin/java"),
            game_dir: root.join("game"),
            assets_dir: root.join("assets"),
            libraries_dir: root.join("libraries"),
            natives_dir: root.join("natives"),
            memory_mb: 2048,
            extra_jvm_args: vec!["-Drosty.extra=1".into()],
        }
    }

    #[test]
    fn manifest_fixture_parses_and_filters() {
        let manifest: VersionManifest = serde_json::from_str(
            r#"{
                "latest": { "release": "1.20.1", "snapshot": "24w01a" },
                "versions": [
                    {
                        "id": "24w01a",
                        "type": "snapshot",
                        "url": "https://example.invalid/snapshot.json",
                        "time": "2024-01-01T00:00:00+00:00",
                        "releaseTime": "2024-01-01T00:00:00+00:00",
                        "sha1": "1111111111111111111111111111111111111111",
                        "complianceLevel": 1
                    },
                    {
                        "id": "1.20.1",
                        "type": "release",
                        "url": "https://example.invalid/release.json",
                        "time": "2023-06-12T00:00:00+00:00",
                        "releaseTime": "2023-06-12T00:00:00+00:00",
                        "sha1": "2222222222222222222222222222222222222222",
                        "complianceLevel": 1
                    }
                ]
            }"#,
        )
        .expect("parse manifest");
        assert_eq!(manifest.versions.len(), 2);
        assert_eq!(manifest.by_channel(Channel::Release).len(), 1);
        assert_eq!(manifest.by_channel(Channel::Snapshot).len(), 1);
        assert_eq!(
            manifest.find("1.20.1").map(|v| v.kind.as_str()),
            Some("release")
        );
        assert!(manifest.find("missing").is_none());
    }

    #[test]
    fn library_path_maps_maven_coordinates() {
        assert_eq!(
            library_path("com.mojang:blocklist:1.0.10").expect("path"),
            PathBuf::from("com/mojang/blocklist/1.0.10/blocklist-1.0.10.jar")
        );
        assert_eq!(
            library_path("org.lwjgl:lwjgl:3.3.1:natives-linux").expect("classifier path"),
            PathBuf::from("org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-linux.jar")
        );
        assert!(library_path("bad").is_err());
        assert!(library_path("a::1.0").is_err());
        assert!(library_path("a:b:c:d:e").is_err());
    }

    #[test]
    fn natives_classifier_maps_platforms() {
        assert_eq!(natives_classifier("windows"), "natives-windows");
        assert_eq!(natives_classifier("linux"), "natives-linux");
        assert_eq!(natives_classifier("macos"), "natives-macos");
        assert_eq!(natives_classifier("osx"), "natives-macos");
    }

    #[test]
    fn library_resolution_applies_rules_and_natives() {
        let os = current_os_key();
        let classifier = natives_classifier(os);
        let opposite = if os == "windows" { "linux" } else { "windows" };
        let json_text = format!(
            r#"{{
                "id": "1.12.2",
                "type": "release",
                "mainClass": "net.minecraft.client.main.Main",
                "assetIndex": {{ "id": "1.12", "sha1": "00", "url": "https://example.invalid/a.json" }},
                "libraries": [
                    {{
                        "name": "com.example:base:1.0",
                        "downloads": {{
                            "artifact": {{
                                "path": "com/example/base/1.0/base-1.0.jar",
                                "sha1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                                "size": 1,
                                "url": "https://example.invalid/base.jar"
                            }}
                        }}
                    }},
                    {{
                        "name": "com.example:denied:1.0",
                        "rules": [{{"action":"allow","os":{{"name":"{os}"}}}},{{"action":"disallow","os":{{"name":"{os}"}}}}],
                        "downloads": {{
                            "artifact": {{
                                "path": "com/example/denied/1.0/denied-1.0.jar",
                                "sha1": "cccccccccccccccccccccccccccccccccccccccc",
                                "size": 1,
                                "url": "https://example.invalid/denied.jar"
                            }}
                        }}
                    }},
                    {{
                        "name": "com.example:other:1.0",
                        "rules": [{{"action":"allow","os":{{"name":"{opposite}"}}}}],
                        "downloads": {{
                            "artifact": {{
                                "path": "com/example/other/1.0/other-1.0.jar",
                                "sha1": "dddddddddddddddddddddddddddddddddddddddd",
                                "size": 1,
                                "url": "https://example.invalid/other.jar"
                            }}
                        }}
                    }},
                    {{
                        "name": "com.example:native:1.0",
                        "natives": {{ "{os}": "{classifier}" }},
                        "extract": {{ "exclude": ["META-INF/"] }},
                        "downloads": {{
                            "artifact": {{
                                "path": "com/example/native/1.0/native-1.0.jar",
                                "sha1": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
                                "size": 1,
                                "url": "https://example.invalid/native.jar"
                            }},
                            "classifiers": {{
                                "{classifier}": {{
                                    "path": "com/example/native/1.0/native-1.0-{classifier}.jar",
                                    "sha1": "ffffffffffffffffffffffffffffffffffffffff",
                                    "size": 1,
                                    "url": "https://example.invalid/native-natives.jar"
                                }}
                            }}
                        }}
                    }}
                ],
                "downloads": {{
                    "client": {{
                        "sha1": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                        "size": 1,
                        "url": "https://example.invalid/client.jar"
                    }}
                }}
            }}"#
        );
        let json: VersionJson = serde_json::from_str(&json_text).expect("parse version");
        let resolved = resolve_libraries(&json.libraries).expect("resolve");
        assert!(
            resolved
                .iter()
                .any(|lib| lib.name == "com.example:base:1.0")
        );
        assert!(
            !resolved
                .iter()
                .any(|lib| lib.name == "com.example:denied:1.0")
        );
        assert!(
            !resolved
                .iter()
                .any(|lib| lib.name == "com.example:other:1.0")
        );
        let native = resolved
            .iter()
            .find(|lib| lib.name == "com.example:native:1.0" && lib.natives.is_some())
            .expect("native entry");
        assert_eq!(
            native.natives.as_ref().map(|n| n.classifier.as_str()),
            Some(classifier)
        );
        assert_eq!(
            native.natives.as_ref().map(|n| n.exclude.clone()),
            Some(vec!["META-INF/".to_string()])
        );
        assert_eq!(
            native.path,
            PathBuf::from(format!(
                "com/example/native/1.0/native-1.0-{classifier}.jar"
            ))
        );
    }

    #[test]
    fn arguments_substitute_placeholders_and_skip_unknown() {
        let json = sample_version_json();
        let libraries = resolve_libraries(&json.libraries).expect("resolve");
        let version = VersionDetails { json, libraries };
        let dir = TempDir::new();
        let ctx = sample_context(dir.path());

        let game = version.game_arguments(&ctx);
        assert!(game.windows(2).any(|pair| pair == ["--username", "Steve"]));
        assert!(game.windows(2).any(|pair| pair == ["--uuid", "uuid-456"]));
        assert!(
            game.windows(2)
                .any(|pair| pair == ["--accessToken", "token-123"])
        );
        assert!(game.windows(2).any(|pair| pair == ["--assetIndex", "5"]));
        assert!(game.windows(2).any(|pair| pair == ["--version", "1.20.1"]));
        assert!(game.iter().all(|arg| !arg.contains("${")));
        assert!(!game.iter().any(|arg| arg == "${version_type}"));

        let jvm = version.jvm_arguments(&ctx);
        assert!(jvm.contains(&format!(
            "-Djava.library.path={}",
            ctx.natives_dir.display()
        )));
        assert!(jvm.contains(&format!("-Dlibrary.dir={}", ctx.libraries_dir.display())));
        let classpath = jvm
            .iter()
            .position(|arg| arg == "-cp")
            .and_then(|idx| jvm.get(idx + 1))
            .expect("classpath substituted");
        assert!(classpath.contains(&format!("{}.jar", version.id())));
        assert!(classpath.contains("alpha-1.0.jar"));
    }

    #[test]
    fn build_command_contains_launch_arguments() {
        let json = sample_version_json();
        let libraries = resolve_libraries(&json.libraries).expect("resolve");
        let version = VersionDetails { json, libraries };
        let dir = TempDir::new();
        let ctx = sample_context(dir.path());
        let command = build_launch_command(&ctx, &version).expect("command");
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(command.get_program().to_string_lossy(), "/usr/bin/java");
        assert_eq!(args.first().map(String::as_str), Some("-Xmx2048M"));
        assert!(args.contains(&"-Drosty.extra=1".to_string()));
        assert_eq!(args.iter().filter(|arg| arg.as_str() == "-cp").count(), 1);
        let cp_index = args.iter().position(|arg| arg == "-cp").expect("-cp");
        let classpath = args[cp_index + 1].replace('\\', "/");
        assert!(classpath.contains("versions/1.20.1/1.20.1.jar"));
        assert!(classpath.contains("alpha-1.0.jar"));
        let main_index = args
            .iter()
            .position(|arg| arg == "net.minecraft.client.main.Main")
            .expect("main class");
        assert!(args[main_index..].contains(&"--username".to_string()));
        assert!(args[main_index..].contains(&"Steve".to_string()));
    }

    #[test]
    fn library_paths_reject_traversal_and_absolute_components() {
        assert!(validate_library_path(Path::new("com/example/a.jar")).is_ok());
        for bad in [
            "",
            "/etc/passwd",
            "../escape.jar",
            "com/../../escape.jar",
            "C:\\Windows\\evil.jar",
            "\\\\server\\share\\evil.jar",
        ] {
            assert!(
                matches!(
                    validate_library_path(Path::new(bad)),
                    Err(MinecraftError::InvalidLibraryPath(_))
                ),
                "expected `{bad}` to be rejected"
            );
        }
        let root = TempDir::new();
        let libraries_dir = root.path().join("libraries");
        assert!(library_join(&libraries_dir, Path::new("com/example/a.jar")).is_ok());
        assert!(library_join(&libraries_dir, Path::new("../a.jar")).is_err());
    }

    #[test]
    fn library_resolution_rejects_traversal_in_artifact_path() {
        let json: Library = serde_json::from_str(
            r#"{
                "name": "com.example:evil:1.0",
                "downloads": {
                    "artifact": {
                        "path": "../../evil.jar",
                        "sha1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                        "size": 1,
                        "url": "https://example.invalid/evil.jar"
                    }
                }
            }"#,
        )
        .expect("parse library");
        let err = resolve_libraries(&[json]).unwrap_err();
        assert!(matches!(err, MinecraftError::InvalidLibraryPath(_)));
    }

    #[test]
    fn extract_natives_skips_excluded_entries() {
        let dir = TempDir::new();
        let libraries_dir = dir.path().join("libraries");
        let natives_dir = dir.path().join("natives");
        let jar_path = libraries_dir.join("com/example/native/1.0/native-1.0-natives-linux.jar");
        std::fs::create_dir_all(jar_path.parent().expect("parent")).expect("mkdir");
        {
            let file = File::create(&jar_path).expect("create jar");
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zip.start_file("libexample.so", options).expect("start");
            std::io::Write::write_all(&mut zip, b"native-bytes").expect("write");
            zip.start_file("META-INF/MANIFEST.MF", options)
                .expect("start");
            std::io::Write::write_all(&mut zip, b"manifest").expect("write");
            zip.finish().expect("finish zip");
        }
        let json = sample_version_json();
        let version = VersionDetails {
            json,
            libraries: vec![ResolvedLibrary {
                name: "com.example:native:1.0".into(),
                path: PathBuf::from("com/example/native/1.0/native-1.0-natives-linux.jar"),
                url: None,
                sha1: None,
                natives: Some(NativesSpec {
                    classifier: "natives-linux".into(),
                    exclude: vec!["META-INF/".into()],
                }),
            }],
        };
        version
            .extract_natives(&libraries_dir, &natives_dir)
            .expect("extract");
        assert_eq!(
            std::fs::read(natives_dir.join("libexample.so")).expect("extracted"),
            b"native-bytes"
        );
        assert!(!natives_dir.join("META-INF/MANIFEST.MF").exists());
    }
}
