//! Real launch flow: manifest/version resolution, downloads with UI progress,
//! Java resolution, sync-file reconciliation, command construction and spawn.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use auth::{AuthError, AuthManager};
use downloads::{Checksum, DownloadManager, DownloadProgress, DownloadRequest};
use minecraft::{AssetIndexFile, LaunchContext, VersionDetails, VersionManifest};
use platform::{Paths, PlatformError};
use profiles::{ProfileManager, ProfilesError};
use rosty_core::model::{JavaSource, Profile};
use thiserror::Error;
use url::Url;
use uuid::Uuid;

use crate::state::{BannerKind, DownloadJob, JobState, SharedState, lock_shared};

/// Errors surfaced by the launch flow with real backend detail.
#[derive(Debug, Error)]
pub enum LaunchError {
    #[error("no account is signed in; add one on the Accounts page")]
    NoAccount,
    #[error("version `{0}` was not found in the Mojang version manifest")]
    VersionNotFound(String),
    #[error("I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid URL `{url}`: {source}")]
    Url {
        url: String,
        #[source]
        source: url::ParseError,
    },
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("minecraft: {0}")]
    Minecraft(#[from] minecraft::MinecraftError),
    #[error("downloads: {0}")]
    Download(#[from] downloads::DownloadError),
    #[error("platform: {0}")]
    Platform(#[from] PlatformError),
    #[error("profiles: {0}")]
    Profiles(#[from] ProfilesError),
    #[error("auth: {0}")]
    Auth(#[from] AuthError),
    #[error("{0}")]
    Other(String),
}

fn io_error(path: &Path, source: std::io::Error) -> LaunchError {
    LaunchError::Io {
        path: path.display().to_string(),
        source,
    }
}

fn url_error(url: &str, source: url::ParseError) -> LaunchError {
    LaunchError::Url {
        url: url.to_string(),
        source,
    }
}

/// Download one request while publishing live progress to the UI. Existing
/// files are checked with the backend verifier before being downloaded again.
// wired: downloads::DownloadManager — progress streams into shared download jobs.
pub async fn download_with_job(
    downloader: &DownloadManager,
    request: &DownloadRequest,
    label: &str,
    shared: &Arc<Mutex<SharedState>>,
    next_job_id: &Arc<AtomicU64>,
    ctx: &egui::Context,
) -> Result<(), String> {
    if request.dest.exists() {
        let already_valid = match &request.checksum {
            Some(checksum) => matches!(
                DownloadManager::verify_checksum(&request.dest, checksum),
                Ok(true)
            ),
            None => true,
        };
        if already_valid {
            return Ok(());
        }
    }
    if let Some(parent) = request.dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create directory {}: {e}", parent.display()))?;
    }

    let job_id = next_job_id.fetch_add(1, Ordering::Relaxed);
    {
        let mut state = lock_shared(shared);
        state.download_jobs.push(DownloadJob {
            id: job_id,
            label: label.to_string(),
            dest: request.dest.clone(),
            progress: DownloadProgress::default(),
            state: JobState::Running,
            abort: None,
        });
    }
    ctx.request_repaint();

    let req = request.clone();
    let dm = downloader.clone();
    let shared_task = Arc::clone(shared);
    let ctx_task = ctx.clone();
    let task = tokio::spawn(async move {
        dm.download(&req, |progress| {
            if let Ok(mut state) = shared_task.lock()
                && let Some(job) = state.download_jobs.iter_mut().find(|j| j.id == job_id)
            {
                job.progress = progress;
            }
            ctx_task.request_repaint();
        })
        .await
    });
    let abort = task.abort_handle();
    {
        let mut state = lock_shared(shared);
        if let Some(job) = state.download_jobs.iter_mut().find(|j| j.id == job_id)
            && matches!(job.state, JobState::Running)
        {
            job.abort = Some(abort);
        }
    }

    match task.await {
        Ok(Ok(())) => {
            let mut state = lock_shared(shared);
            if let Some(job) = state.download_jobs.iter_mut().find(|j| j.id == job_id) {
                job.state = JobState::Done;
                job.abort = None;
                if let Some(total) = job.progress.total
                    && total > 0
                {
                    job.progress.downloaded = total;
                }
            }
            ctx.request_repaint();
            Ok(())
        }
        Ok(Err(err)) => {
            let message = err.to_string();
            let mut state = lock_shared(shared);
            if let Some(job) = state.download_jobs.iter_mut().find(|j| j.id == job_id) {
                if matches!(job.state, JobState::Running) {
                    job.state = JobState::Failed(message.clone());
                }
                job.abort = None;
            }
            ctx.request_repaint();
            Err(format!("{label}: {message}"))
        }
        Err(join_err) => {
            let canceled = join_err.is_cancelled();
            let message = if canceled {
                "download canceled".to_string()
            } else {
                format!("download task failed: {join_err}")
            };
            let mut state = lock_shared(shared);
            if let Some(job) = state.download_jobs.iter_mut().find(|j| j.id == job_id) {
                if matches!(job.state, JobState::Running) {
                    job.state = if canceled {
                        JobState::Canceled
                    } else {
                        JobState::Failed(message.clone())
                    };
                }
                job.abort = None;
            }
            ctx.request_repaint();
            Err(format!("{label}: {message}"))
        }
    }
}

/// Result of resolving a Java executable for a profile.
pub fn resolve_java(
    source: &JavaSource,
    required_major: u32,
    paths: &Paths,
) -> Result<PathBuf, LaunchError> {
    let os = platform::current_os();
    let exe = os.java_exe();
    match source {
        JavaSource::Manual { executable } => {
            let raw = executable.trim();
            if raw.is_empty() {
                return Err(LaunchError::Other(
                    "manual Java is selected but no executable path is configured".into(),
                ));
            }
            let path = PathBuf::from(raw);
            let candidate = if path.is_dir() {
                path.join("bin").join(exe)
            } else {
                path
            };
            if candidate.is_file() {
                Ok(candidate)
            } else {
                Err(LaunchError::Other(format!(
                    "Java executable not found: {}",
                    candidate.display()
                )))
            }
        }
        JavaSource::Managed { major } => resolve_managed_java(*major, paths, os).ok_or_else(
            || {
                LaunchError::Other(format!(
                    "Managed Java {major} runtime not found under {}; install one or select manual Java",
                    paths.runtimes_dir.display()
                ))
            },
        ),
        JavaSource::Auto => resolve_managed_java(required_major, paths, os)
            .or_else(|| find_system_java(os))
            .ok_or_else(|| {
                LaunchError::Other(format!(
                    "No Java {required_major} runtime found under {} or on PATH/JAVA_HOME",
                    paths.runtimes_dir.display()
                ))
            }),
    }
}

fn resolve_managed_java(major: u32, paths: &Paths, os: platform::Os) -> Option<PathBuf> {
    let exe = os.java_exe();
    let candidates = [
        paths
            .runtimes_dir
            .join(format!("java-{major}"))
            .join("bin")
            .join(exe),
        paths
            .runtimes_dir
            .join(format!("temurin-{major}"))
            .join("bin")
            .join(exe),
        paths
            .runtimes_dir
            .join(format!("jdk-{major}"))
            .join("bin")
            .join(exe),
        paths
            .runtimes_dir
            .join("java")
            .join(major.to_string())
            .join("bin")
            .join(exe),
    ];
    for candidate in candidates {
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let entries = std::fs::read_dir(&paths.runtimes_dir).ok()?;
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let candidate = dir.join("bin").join(exe);
        if candidate.is_file() && runtime_matches_major(&dir, major) {
            return Some(candidate);
        }
    }
    None
}

fn runtime_matches_major(dir: &Path, major: u32) -> bool {
    let Ok(text) = std::fs::read_to_string(dir.join("release")) else {
        return false;
    };
    for line in text.lines() {
        let Some(value) = line.strip_prefix("JAVA_VERSION=") else {
            continue;
        };
        let value = value.trim().trim_matches('"');
        if major == 8 && value.starts_with("1.8") {
            return true;
        }
        let first = value
            .split(['.', '-', '+', '_'])
            .next()
            .and_then(|part| part.parse::<u32>().ok());
        if first == Some(major) {
            return true;
        }
    }
    false
}

fn find_system_java(os: platform::Os) -> Option<PathBuf> {
    let exe = os.java_exe();
    if let Some(java_home) = std::env::var_os("JAVA_HOME") {
        let candidate = PathBuf::from(java_home).join("bin").join(exe);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(exe);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Determine the Java major required by a Minecraft version. Mirrors
/// `docs/compatibility/matrix.md` when version metadata omits `javaVersion`.
pub fn java_major_for_game_version(version: &str) -> u32 {
    let nums: Vec<u32> = version
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<u32>().ok())
        .take(3)
        .collect();
    if nums.first() == Some(&1) {
        let minor = nums.get(1).copied().unwrap_or(0);
        let patch = nums.get(2).copied().unwrap_or(0);
        if minor <= 16 {
            return 8;
        }
        if minor == 17 {
            return 16;
        }
        if minor < 20 || (minor == 20 && patch < 5) {
            return 17;
        }
        return 21;
    }
    21
}

fn extract_natives(jar: &Path, natives_dir: &Path, exclude: &[String]) -> Result<(), LaunchError> {
    if !jar.is_file() {
        return Err(LaunchError::Other(format!(
            "native library jar missing: {}",
            jar.display()
        )));
    }
    std::fs::create_dir_all(natives_dir).map_err(|e| io_error(natives_dir, e))?;
    let file = std::fs::File::open(jar).map_err(|e| io_error(jar, e))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| LaunchError::Other(format!("invalid native jar {}: {e}", jar.display())))?;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| LaunchError::Other(format!("read native jar {}: {e}", jar.display())))?;
        if entry.is_dir() {
            continue;
        }
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let normalized = name.to_string_lossy().replace('\\', "/");
        if normalized.starts_with("META-INF/")
            || exclude
                .iter()
                .any(|pattern| normalized.starts_with(pattern))
        {
            continue;
        }
        let dest = natives_dir.join(&name);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io_error(parent, e))?;
        }
        let mut out = std::fs::File::create(&dest).map_err(|e| io_error(&dest, e))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| io_error(&dest, e))?;
    }
    Ok(())
}

fn set_banner(
    shared: &Arc<Mutex<SharedState>>,
    kind: BannerKind,
    title: &str,
    detail: Option<String>,
) {
    lock_shared(shared).set_banner(kind, title, detail);
}

/// Execute the complete launch flow for one profile.
#[allow(clippy::too_many_arguments)]
pub async fn launch_profile(
    profile_id: Uuid,
    profiles: Arc<ProfileManager>,
    paths: Paths,
    downloader: DownloadManager,
    auth: Arc<AuthManager>,
    shared: Arc<Mutex<SharedState>>,
    next_job_id: Arc<AtomicU64>,
    ctx: egui::Context,
) -> Result<(), LaunchError> {
    let mut profile: Profile = profiles.get(profile_id)?;
    set_banner(
        &shared,
        BannerKind::Info,
        "Preparing launch",
        Some(format!("{} ({})", profile.name, profile.game_version)),
    );
    ctx.request_repaint();

    let game_dir = paths.instance_dir(&profile.instance_dir);
    std::fs::create_dir_all(&game_dir).map_err(|e| io_error(&game_dir, e))?;

    // Use the cached manifest when available; otherwise fetch and cache it.
    let cached = { lock_shared(&shared).manifest.clone() };
    let manifest = match cached {
        Some(manifest) => manifest,
        None => {
            let manifest = VersionManifest::fetch(downloader.client()).await?;
            {
                let mut state = lock_shared(&shared);
                state.manifest = Some(manifest.clone());
                state.manifest_loading = false;
                state.manifest_error = None;
            }
            manifest
        }
    };
    let manifest_version = manifest
        .find(&profile.game_version)
        .ok_or_else(|| LaunchError::VersionNotFound(profile.game_version.clone()))?;

    let account = auth.active()?.ok_or(LaunchError::NoAccount)?;
    let account = if account.needs_relogin || account.is_expired() {
        auth.refresh(&account).await?
    } else {
        account
    };

    let details = VersionDetails::fetch(downloader.client(), manifest_version).await?;
    let required_major = details
        .required_java_major()
        .unwrap_or_else(|| java_major_for_game_version(&profile.game_version));
    let java = resolve_java(&profile.java, required_major, &paths)?;

    // Reconcile the sync file before the game starts so the mod sees the
    // launcher's latest hotkeys/HUD/settings.
    let reconcile = profiles::file_sync::reconcile(&mut profile, &game_dir)?;
    if matches!(reconcile, profiles::file_sync::Reconcile::IngestedMod) {
        let _ = profiles.ingest_mod_sync(profile.id, &profile.client_settings);
    }

    // Build the download set: client jar, libraries, asset index, assets.
    let mut requests: Vec<(String, DownloadRequest)> = Vec::new();
    let client = details.client_download();
    if !client.url.is_empty() {
        let url = Url::parse(&client.url).map_err(|e| url_error(&client.url, e))?;
        let dest = game_dir.join(format!("{}.jar", details.id()));
        requests.push((
            format!("Minecraft client {}", details.id()),
            DownloadRequest {
                url,
                dest,
                checksum: Some(Checksum::Sha1(client.sha1.clone())),
                resume: true,
            },
        ));
    }
    for library in &details.libraries {
        let Some(url) = &library.url else {
            continue;
        };
        let dest = paths.libraries_dir.join(&library.path);
        let checksum = library.sha1.clone().map(Checksum::Sha1);
        requests.push((
            format!("Library {}", library.name),
            DownloadRequest {
                url: url.clone(),
                dest,
                checksum,
                resume: true,
            },
        ));
    }
    let asset_index = details.asset_index();
    let index_dest = paths
        .assets_dir
        .join("indexes")
        .join(format!("{}.json", asset_index.id));
    if let Some(parent) = index_dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| io_error(parent, e))?;
    }
    let index_url = Url::parse(&asset_index.url).map_err(|e| url_error(&asset_index.url, e))?;
    requests.push((
        format!("Asset index {}", asset_index.id),
        DownloadRequest {
            url: index_url,
            dest: index_dest.clone(),
            checksum: Some(Checksum::Sha1(asset_index.sha1.clone())),
            resume: true,
        },
    ));

    let total = requests.len();
    set_banner(
        &shared,
        BannerKind::Downloading,
        "Downloading game files",
        Some(format!("0 / {total} files")),
    );
    ctx.request_repaint();
    for (index, (label, request)) in requests.into_iter().enumerate() {
        set_banner(
            &shared,
            BannerKind::Downloading,
            "Downloading game files",
            Some(format!("{} / {} · {}", index + 1, total, label)),
        );
        download_with_job(&downloader, &request, &label, &shared, &next_job_id, &ctx)
            .await
            .map_err(LaunchError::Other)?;
    }

    let index_bytes = std::fs::read(&index_dest).map_err(|e| io_error(&index_dest, e))?;
    let index_file: AssetIndexFile = serde_json::from_slice(&index_bytes)?;
    let asset_total = index_file.objects.len();
    for (index, object) in index_file.objects.values().enumerate() {
        if index % 25 == 0 || index + 1 == asset_total {
            set_banner(
                &shared,
                BannerKind::Downloading,
                "Downloading game assets",
                Some(format!("{} / {asset_total} objects", index + 1)),
            );
        }
        let prefix = object.hash.get(0..2).unwrap_or("");
        let dest = paths
            .assets_dir
            .join("objects")
            .join(prefix)
            .join(&object.hash);
        let raw_url = format!(
            "https://resources.download.minecraft.net/{prefix}/{}",
            object.hash
        );
        let url = Url::parse(&raw_url).map_err(|e| url_error(&raw_url, e))?;
        let request = DownloadRequest {
            url,
            dest,
            checksum: Some(Checksum::Sha1(object.hash.clone())),
            resume: true,
        };
        download_with_job(
            &downloader,
            &request,
            &format!("Asset {}", &object.hash[..object.hash.len().min(12)]),
            &shared,
            &next_job_id,
            &ctx,
        )
        .await
        .map_err(LaunchError::Other)?;
    }

    let natives_dir = game_dir.join("natives");
    std::fs::create_dir_all(&natives_dir).map_err(|e| io_error(&natives_dir, e))?;
    for library in &details.libraries {
        if let Some(spec) = &library.natives {
            let jar = paths.libraries_dir.join(&library.path);
            extract_natives(&jar, &natives_dir, &spec.exclude)?;
        }
    }

    let launch_context = LaunchContext {
        access_token: account.access_token.clone(),
        uuid: account.uuid.clone(),
        username: account.username.clone(),
        java_executable: java,
        game_dir: game_dir.clone(),
        assets_dir: paths.assets_dir.clone(),
        libraries_dir: paths.libraries_dir.clone(),
        natives_dir,
        memory_mb: profile.memory_mb,
        extra_jvm_args: profile.jvm_args.clone(),
    };
    let mut command: Command = minecraft::build_launch_command(&launch_context, &details)?;
    std::fs::create_dir_all(&paths.logs_dir).map_err(|e| io_error(&paths.logs_dir, e))?;
    let log_path = paths.logs_dir.join("latest.log");
    platform::redirect_to_log(&mut command, &log_path)?;
    let child = platform::spawn_detached(&mut command)?;
    let pid = child.id();

    profiles.touch_played(profile.id)?;
    {
        let mut state = lock_shared(&shared);
        state.profiles_dirty = true;
        state.set_banner(
            BannerKind::Running,
            "Game running",
            Some(format!(
                "{} · PID {} · log {}",
                profile.name,
                pid,
                log_path.display()
            )),
        );
        state.push_status(
            BannerKind::Running,
            format!("Launched {} (PID {})", profile.name, pid),
        );
    }
    ctx.request_repaint();

    let watch_shared = Arc::clone(&shared);
    let watch_ctx = ctx.clone();
    let profile_name = profile.name.clone();
    let log_display = log_path.display().to_string();
    let _watcher = tokio::task::spawn_blocking(move || {
        let mut child = child;
        let result = child.wait();
        let mut state = lock_shared(&watch_shared);
        match result {
            Ok(status) => {
                let kind = if status.success() {
                    BannerKind::Info
                } else {
                    BannerKind::Failed
                };
                let detail = format!("{profile_name} exited with {status} · log {log_display}");
                state.set_banner(kind, "Game exited", Some(detail.clone()));
                state.push_status(kind, detail);
            }
            Err(err) => {
                let detail = format!("failed to wait for {profile_name}: {err}");
                state.set_banner(
                    BannerKind::Failed,
                    "Game process error",
                    Some(detail.clone()),
                );
                state.push_status(BannerKind::Failed, detail);
            }
        }
        drop(state);
        watch_ctx.request_repaint();
    });

    Ok(())
}
