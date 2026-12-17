//! Application state, persisted launcher preferences, shared async state and
//! the background command worker.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use auth::{
    Account, AuthManager, AuthPhase, FileTokenStore, LOOPBACK_CODE_TTL, LoopbackCapture,
    TokenStore,
};
use chrono::{DateTime, Utc};
use downloads::{Checksum, DownloadManager, DownloadProgress, DownloadRequest};
use minecraft::VersionManifest;
use modpacks::{ModConflict, ModrinthClient, ModrinthSearchResult, MrpackIndex};
use platform::{DataDirMode, Paths};
use profiles::{ProfileManager, bundle};
use rosty_core::model::{
    Channel, JavaSource, LoaderConfig, LoaderKind, ModEntry, ModSource, Profile,
};
use rosty_core::sync::Writer;
use rosty_core::theme as core_theme;
use serde::{Deserialize, Serialize};
use storage::settings::KEY_LAUNCHER;
use storage::{Database, ProfileStore, SettingsStore};
use thiserror::Error;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use uuid::Uuid;

use crate::launch;
use crate::skin_render::SkinViewerState;
use crate::skins::{
    SkinEntry, SkinStore, SkinTexture, SkinVariant, decode_png, default_steve_shared,
    front_thumbnail, grey_fallback_shared, upload_skin,
};
use crate::theme::{Theme, import_theme_json, validate_core_theme};
use crate::ui::anim::Animations;

/// SettingsStore key holding the id of the active theme.
const KEY_THEME_ACTIVE: &str = "theme_active";
/// SettingsStore key holding the user-created themes list.
const KEY_CUSTOM_THEMES: &str = "custom_themes";

/// Startup/open failures before the app can run.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("platform error: {0}")]
    Platform(#[from] platform::PlatformError),
    #[error("storage error: {0}")]
    Storage(#[from] storage::StorageError),
    #[error("profiles error: {0}")]
    Profiles(#[from] profiles::ProfilesError),
    #[error("downloads error: {0}")]
    Downloads(#[from] downloads::DownloadError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Serialized form of the data-directory mode for launcher preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DataDirPref {
    #[default]
    Portable,
    Standard,
    Custom(String),
}

impl DataDirPref {
    pub fn to_mode(&self) -> DataDirMode {
        match self {
            DataDirPref::Portable => DataDirMode::Portable,
            DataDirPref::Standard => DataDirMode::Standard,
            DataDirPref::Custom(path) => DataDirMode::Custom(PathBuf::from(path)),
        }
    }
}

/// Launcher-level preferences persisted in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherPrefs {
    pub data_dir: DataDirPref,
    pub default_memory_mb: u32,
    pub default_java: JavaSource,
    pub default_jvm_args: Vec<String>,
    /// Disable UI animations, transitions, smooth scrolling and shimmer.
    pub reduce_motion: bool,
}

impl Default for LauncherPrefs {
    fn default() -> Self {
        Self {
            data_dir: DataDirPref::Portable,
            default_memory_mb: 4096,
            default_java: JavaSource::Auto,
            default_jvm_args: Vec::new(),
            reduce_motion: false,
        }
    }
}

/// Menu pages reachable from the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Skins,
    Profiles,
    Mods,
    Modpacks,
    Accounts,
    Downloads,
    Logs,
    Settings,
}

impl Page {
    pub const ALL: &'static [(Page, &'static str)] = &[
        (Page::Home, "Home"),
        (Page::Skins, "Skins"),
        (Page::Profiles, "Profiles"),
        (Page::Mods, "Mods"),
        (Page::Modpacks, "Modpacks"),
        (Page::Accounts, "Accounts"),
        (Page::Downloads, "Downloads"),
        (Page::Logs, "Logs"),
        (Page::Settings, "Settings"),
    ];
}

/// Severity/type of a status banner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerKind {
    Info,
    Success,
    Downloading,
    Running,
    Failed,
}

/// Status banner payload queued as a toast notification.
#[derive(Debug, Clone)]
pub struct Banner {
    pub kind: BannerKind,
    pub title: String,
    pub detail: Option<String>,
}

/// A transient toast notification rendered in the foreground and dismissed
/// automatically after a short delay.
#[derive(Debug, Clone)]
pub struct Toast {
    pub id: u64,
    pub kind: BannerKind,
    pub title: String,
    pub detail: Option<String>,
    pub expires: Instant,
    pub closing: Option<Instant>,
}

/// One entry in the recent status log.
#[derive(Debug, Clone)]
pub struct StatusEntry {
    pub at: DateTime<Utc>,
    pub kind: BannerKind,
    pub message: String,
}

/// State of a download job displayed on the downloads page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobState {
    Running,
    Done,
    Failed(String),
    Canceled,
}

/// A UI-visible download job.
#[derive(Clone)]
pub struct DownloadJob {
    pub id: u64,
    pub label: String,
    pub dest: PathBuf,
    pub progress: DownloadProgress,
    pub state: JobState,
    pub abort: Option<AbortHandle>,
}

/// Summary of an inspected `.mrpack`.
#[derive(Debug, Clone)]
pub struct ModpackInfo {
    pub archive: PathBuf,
    pub name: String,
    pub version_id: String,
    pub game_version: String,
    pub loader: String,
    pub summary: Option<String>,
    pub file_count: usize,
    pub conflicts: Vec<ModConflict>,
}

/// Microsoft OAuth Authorization Code + PKCE sign-in progress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthFlowStatus {
    /// Building the authorize URL and opening the browser.
    OpeningBrowser,
    /// Browser sign-in in progress; waiting for the loopback redirect or a
    /// pasted redirected URL.
    WaitingForRedirect,
    /// Exchanging the authorization code for Microsoft tokens.
    ExchangingCode,
    /// Completing Xbox Live, XSTS and Minecraft sign-in.
    CompletingXbox,
    Succeeded,
    Failed(String),
    Canceled,
}

/// Result of an asynchronous skin upload attempt.
#[derive(Debug, Clone)]
pub struct SkinApplyOutcome {
    pub skin_id: String,
    pub account_uuid: String,
    pub ok: bool,
    pub error: Option<String>,
}

/// In-flight sign-in flow displayed on the accounts page. Volatile only:
/// `code_verifier` is never persisted or logged.
#[derive(Clone)]
pub struct AuthFlowState {
    /// Authorization URL opened in the browser.
    pub auth_url: Option<String>,
    /// PKCE code verifier kept in memory until the code is exchanged.
    pub code_verifier: Option<String>,
    pub status: AuthFlowStatus,
    pub started: Instant,
    pub message: Option<String>,
    pub cancel_requested: bool,
}

impl std::fmt::Debug for AuthFlowState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthFlowState")
            .field("auth_url", &self.auth_url)
            .field("code_verifier", &"<redacted>")
            .field("status", &self.status)
            .field("started", &self.started)
            .field("message", &self.message)
            .field("cancel_requested", &self.cancel_requested)
            .finish()
    }
}

/// State shared between the egui thread and background tokio tasks.
#[derive(Clone, Default)]
pub struct SharedState {
    /// Notifications queued for the UI thread to turn into toasts.
    pub pending_toasts: Vec<Banner>,
    pub status_log: Vec<StatusEntry>,
    pub download_jobs: Vec<DownloadJob>,
    pub manifest: Option<VersionManifest>,
    pub manifest_loading: bool,
    pub manifest_error: Option<String>,
    pub mod_results: Vec<ModrinthSearchResult>,
    pub mod_loading: bool,
    pub mod_error: Option<String>,
    pub mod_install_busy: bool,
    pub mod_install_slug: Option<String>,
    pub mod_message: Option<String>,
    pub modpack_inspecting: bool,
    pub modpack_info: Option<ModpackInfo>,
    pub modpack_error: Option<String>,
    pub modpack_installing: bool,
    pub modpack_message: Option<String>,
    pub auth_starting: bool,
    pub auth_cancel: bool,
    pub auth_flow: Option<AuthFlowState>,
    pub auth_error: Option<String>,
    pub accounts_loading: bool,
    pub accounts: Vec<Account>,
    pub active_uuid: Option<String>,
    pub accounts_error: Option<String>,
    pub launch_running: bool,
    pub profiles_dirty: bool,
    pub skin_applying: bool,
    pub skin_apply_outcome: Option<SkinApplyOutcome>,
}

impl SharedState {
    pub fn set_banner(
        &mut self,
        kind: BannerKind,
        title: impl Into<String>,
        detail: Option<String>,
    ) {
        let banner = Banner {
            kind,
            title: title.into(),
            detail,
        };
        self.pending_toasts.push(banner);
        if self.pending_toasts.len() > 16 {
            let drain = self.pending_toasts.len() - 16;
            self.pending_toasts.drain(0..drain);
        }
    }

    pub fn push_status(&mut self, kind: BannerKind, message: impl Into<String>) {
        self.status_log.push(StatusEntry {
            at: Utc::now(),
            kind,
            message: message.into(),
        });
        if self.status_log.len() > 200 {
            let drain = self.status_log.len() - 150;
            self.status_log.drain(0..drain);
        }
    }
}

/// Commands sent from the UI thread to the async worker.
#[derive(Clone)]
pub enum AppCommand {
    FetchManifest,
    Launch {
        profile_id: Uuid,
    },
    SearchMods {
        query: String,
    },
    InstallMod {
        profile_id: Uuid,
        slug: String,
    },
    InspectModpack {
        archive: PathBuf,
        profile_id: Option<Uuid>,
    },
    InstallModpack {
        archive: PathBuf,
        profile_id: Uuid,
    },
    RefreshAccounts,
    RestoreSession,
    BeginAuthCode,
    CompleteAuthCode {
        code: String,
        verifier: String,
    },
    SetActiveAccount {
        uuid: String,
    },
    RemoveAccount {
        uuid: String,
    },
    ApplySkin {
        skin_id: String,
        variant: SkinVariant,
        account_uuid: String,
        png: Vec<u8>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CommandKind {
    FetchManifest,
    Launch,
    SearchMods,
    InstallMod,
    InspectModpack,
    InstallModpack,
    RefreshAccounts,
    RestoreSession,
    BeginAuthCode,
    CompleteAuthCode,
    SetActiveAccount,
    RemoveAccount,
    ApplySkin,
}

impl AppCommand {
    fn kind(&self) -> CommandKind {
        match self {
            AppCommand::FetchManifest => CommandKind::FetchManifest,
            AppCommand::Launch { .. } => CommandKind::Launch,
            AppCommand::SearchMods { .. } => CommandKind::SearchMods,
            AppCommand::InstallMod { .. } => CommandKind::InstallMod,
            AppCommand::InspectModpack { .. } => CommandKind::InspectModpack,
            AppCommand::InstallModpack { .. } => CommandKind::InstallModpack,
            AppCommand::RefreshAccounts => CommandKind::RefreshAccounts,
            AppCommand::RestoreSession => CommandKind::RestoreSession,
            AppCommand::BeginAuthCode => CommandKind::BeginAuthCode,
            AppCommand::CompleteAuthCode { .. } => CommandKind::CompleteAuthCode,
            AppCommand::SetActiveAccount { .. } => CommandKind::SetActiveAccount,
            AppCommand::RemoveAccount { .. } => CommandKind::RemoveAccount,
            AppCommand::ApplySkin { .. } => CommandKind::ApplySkin,
        }
    }
}

/// Details of an in-flight skin upload, used to roll back the local applied
/// marker if the request fails.
struct PendingSkinApply {
    previous_applied_skin_id: Option<String>,
}

/// Live backend handles shared with the command worker.
pub struct Backend {
    pub paths: Paths,
    pub profiles: Arc<ProfileManager>,
    pub settings: SettingsStore,
    pub auth: Arc<AuthManager>,
    pub token_store: Arc<FileTokenStore>,
    pub downloader: DownloadManager,
}

/// Cloneable snapshot of backend handles captured per command.
#[derive(Clone)]
pub struct BackendHandle {
    pub paths: Paths,
    pub profiles: Arc<ProfileManager>,
    pub auth: Arc<AuthManager>,
    pub token_store: Arc<FileTokenStore>,
    pub downloader: DownloadManager,
}

impl Backend {
    fn open(paths: Paths, downloader: DownloadManager) -> Result<Self, AppError> {
        paths.ensure()?;
        let profiles_db = Database::open(&paths.db_path)?;
        let settings_db = Database::open(&paths.db_path)?;
        let profiles = Arc::new(ProfileManager::new(ProfileStore::new(profiles_db)));
        let settings = SettingsStore::new(settings_db);
        let token_store = Arc::new(FileTokenStore::new(paths.data_dir.join("accounts.enc")));
        let auth = Arc::new(AuthManager::new(
            downloader.client().clone(),
            token_store.clone(),
            None,
        ));
        Ok(Self {
            paths,
            profiles,
            settings,
            auth,
            token_store,
            downloader,
        })
    }

    pub fn handle(&self) -> BackendHandle {
        BackendHandle {
            paths: self.paths.clone(),
            profiles: Arc::clone(&self.profiles),
            auth: Arc::clone(&self.auth),
            token_store: Arc::clone(&self.token_store),
            downloader: self.downloader.clone(),
        }
    }
}

fn lock_backend(backend: &Arc<Mutex<Backend>>) -> MutexGuard<'_, Backend> {
    backend
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn lock_shared(shared: &Arc<Mutex<SharedState>>) -> MutexGuard<'_, SharedState> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Form backing profile creation and editing.
#[derive(Debug, Clone)]
pub struct ProfileForm {
    pub name: String,
    pub game_version: String,
    pub channel: Channel,
    pub loader_kind: LoaderKind,
    pub loader_version: String,
    pub java_kind: JavaKind,
    pub java_major: u32,
    pub java_executable: String,
    pub memory_mb: u32,
    pub jvm_args: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaKind {
    Auto,
    Managed,
    Manual,
}

impl ProfileForm {
    pub fn from_profile(profile: &Profile) -> Self {
        let (java_kind, java_major, java_executable) = match &profile.java {
            JavaSource::Auto => (JavaKind::Auto, 21, String::new()),
            JavaSource::Managed { major } => (JavaKind::Managed, *major, String::new()),
            JavaSource::Manual { executable } => (JavaKind::Manual, 21, executable.clone()),
        };
        Self {
            name: profile.name.clone(),
            game_version: profile.game_version.clone(),
            channel: profile.channel,
            loader_kind: profile.loader.kind,
            loader_version: profile.loader.version.clone().unwrap_or_default(),
            java_kind,
            java_major,
            java_executable,
            memory_mb: profile.memory_mb,
            jvm_args: profile.jvm_args.join("\n"),
        }
    }

    pub fn new_default(prefs: &LauncherPrefs) -> Self {
        let (java_kind, java_major, java_executable) = match &prefs.default_java {
            JavaSource::Auto => (JavaKind::Auto, 21, String::new()),
            JavaSource::Managed { major } => (JavaKind::Managed, *major, String::new()),
            JavaSource::Manual { executable } => (JavaKind::Manual, 21, executable.clone()),
        };
        Self {
            name: "New Profile".to_string(),
            game_version: String::new(),
            channel: Channel::Release,
            loader_kind: LoaderKind::Vanilla,
            loader_version: String::new(),
            java_kind,
            java_major,
            java_executable,
            memory_mb: prefs.default_memory_mb.max(256),
            jvm_args: prefs.default_jvm_args.join("\n"),
        }
    }

    pub fn apply_to(&self, profile: &mut Profile) {
        profile.name = self.name.trim().to_string();
        profile.game_version = self.game_version.trim().to_string();
        profile.channel = self.channel;
        let loader_version = self.loader_version.trim();
        profile.loader = LoaderConfig {
            kind: self.loader_kind,
            version: if self.loader_kind == LoaderKind::Vanilla || loader_version.is_empty() {
                None
            } else {
                Some(loader_version.to_string())
            },
        };
        profile.java = match self.java_kind {
            JavaKind::Auto => JavaSource::Auto,
            JavaKind::Managed => JavaSource::Managed {
                major: self.java_major.max(1),
            },
            JavaKind::Manual => JavaSource::Manual {
                executable: self.java_executable.trim().to_string(),
            },
        };
        profile.memory_mb = self.memory_mb.max(256);
        profile.jvm_args = self
            .jvm_args
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect();
    }
}

/// Form backing the home page version/loader selector.
#[derive(Debug, Clone)]
pub struct HomeForm {
    pub game_version: String,
    pub loader_kind: LoaderKind,
    pub loader_version: String,
}

impl HomeForm {
    fn from_profile(profile: &Profile) -> Self {
        Self {
            game_version: profile.game_version.clone(),
            loader_kind: profile.loader.kind,
            loader_version: profile.loader.version.clone().unwrap_or_default(),
        }
    }
}

/// A `.mrpack` file found in the local modpack library.
#[derive(Debug, Clone)]
pub struct LocalModpack {
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
}

/// Where the 3D preview model's texture came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewSkinKind {
    /// Active account's applied library skin.
    Account,
    /// Locally selected skin preview.
    Selected,
    /// Procedurally generated default Steve model.
    DefaultSteve,
    /// Procedural grey model used when an expected PNG is missing or corrupt.
    GreyFallback,
}

/// Always-renderable 3D preview selection: geometry must never collapse to a
/// message, so every variant carries a concrete texture.
#[derive(Debug, Clone)]
pub struct PreviewSkin {
    pub id: String,
    pub texture: Arc<SkinTexture>,
    pub variant: SkinVariant,
    pub kind: PreviewSkinKind,
    pub entry_id: Option<String>,
}

/// Mutable egui-side application state.
pub struct AppState {
    pub theme: Theme,
    backend: Arc<Mutex<Backend>>,
    pub paths: Paths,
    pub prefs: LauncherPrefs,
    pub profiles: Vec<Profile>,
    pub selected_profile: Option<Uuid>,
    pub active_page: Page,
    pub sidebar_collapsed: bool,
    pub rendered_page: Option<Page>,
    pub page_anim_generation: u64,
    pub page_anim_primed: bool,

    pub toasts: Vec<Toast>,
    next_toast_id: u64,
    pub status_log: Vec<StatusEntry>,
    pub download_jobs: Vec<DownloadJob>,
    pub manifest: Option<VersionManifest>,
    pub manifest_loading: bool,
    pub manifest_error: Option<String>,
    pub mod_results: Vec<ModrinthSearchResult>,
    pub mod_loading: bool,
    pub mod_error: Option<String>,
    pub mod_install_busy: bool,
    pub mod_install_slug: Option<String>,
    pub mod_message: Option<String>,
    pub modpack_inspecting: bool,
    pub modpack_info: Option<ModpackInfo>,
    pub modpack_error: Option<String>,
    pub modpack_installing: bool,
    pub modpack_message: Option<String>,
    pub auth_starting: bool,
    pub auth_flow: Option<AuthFlowState>,
    pub auth_error: Option<String>,
    /// Pasted redirected URL for the PKCE auth-code flow (never persisted).
    pub auth_redirect_url: String,
    pub accounts_loading: bool,
    pub accounts: Vec<Account>,
    pub active_uuid: Option<String>,
    pub accounts_error: Option<String>,
    pub launch_running: bool,
    pub skin_applying: bool,
    pub skin_apply_error: Option<String>,
    pub skin_store: SkinStore,
    pub selected_skin: Option<String>,
    pub skin_name_edit: String,
    pub skin_import_path: String,
    pub skin_import_error: Option<String>,
    pub skin_delete_confirm: Option<String>,
    pub skin_show_layers: bool,
    pub skin_viewer: SkinViewerState,
    skin_textures: HashMap<String, Arc<SkinTexture>>,
    skin_thumbnails: HashMap<String, egui::TextureHandle>,
    pending_skin_apply: Option<PendingSkinApply>,

    pub profile_create: ProfileForm,
    pub profile_edit: ProfileForm,
    pub edit_loaded_for: Option<Uuid>,
    pub duplicate_name: String,
    pub delete_confirm: Option<Uuid>,
    pub import_path: String,
    pub export_path: String,
    pub home_form: HomeForm,
    pub home_loaded_for: Option<Uuid>,
    pub home_show_snapshots: bool,
    pub mods_query: String,
    pub modpack_path: String,
    pub local_modpacks: Vec<LocalModpack>,
    pub settings_data_dir: DataDirPref,
    pub settings_custom_dir: String,
    pub settings_default_memory: u32,
    pub settings_default_java: JavaSource,
    pub settings_default_jvm_args: String,
    pub client_theme: core_theme::Theme,
    pub custom_themes: Vec<core_theme::Theme>,
    pub theme_io: String,
    pub logs_content: String,
    pub logs_error: Option<String>,
    pub logs_modified: Option<SystemTime>,
    pub logs_loaded_for: Option<PathBuf>,
    pub logs_auto_refresh: bool,

    shared: Arc<Mutex<SharedState>>,
    cmd_tx: mpsc::UnboundedSender<AppCommand>,
}

impl AppState {
    /// Open the data directory, database, profile manager, auth and worker.
    pub fn new(runtime: &tokio::runtime::Handle, ctx: &egui::Context) -> Result<Self, AppError> {
        let downloader = DownloadManager::new()?;

        let bootstrap_paths = Paths::resolve(DataDirMode::Portable, None)?;
        let bootstrap_db = Database::open(&bootstrap_paths.db_path)?;
        let bootstrap_settings = SettingsStore::new(bootstrap_db);
        let prefs: LauncherPrefs = bootstrap_settings
            .get_json(KEY_LAUNCHER)?
            .unwrap_or_default();

        let mode = prefs.data_dir.to_mode();
        let active_paths = if mode == DataDirMode::Portable {
            bootstrap_paths.clone()
        } else {
            Paths::resolve(mode, None)?
        };
        let backend = Backend::open(active_paths.clone(), downloader)?;
        backend.settings.set_json(KEY_LAUNCHER, &prefs)?;
        let backend = Arc::new(Mutex::new(backend));

        let profiles = {
            let guard = lock_backend(&backend);
            guard.profiles.list().map_err(AppError::Profiles)?
        };
        let selected_profile = profiles.first().map(|p| p.id);

        let shared = Arc::new(Mutex::new(SharedState::default()));
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let next_job_id = Arc::new(AtomicU64::new(1));
        spawn_worker(
            runtime,
            cmd_rx,
            Arc::clone(&backend),
            Arc::clone(&shared),
            Arc::clone(&next_job_id),
            ctx.clone(),
        );
        {
            let mut state = lock_shared(&shared);
            state.manifest_loading = true;
            state.accounts_loading = true;
        }
        let _ = cmd_tx.send(AppCommand::FetchManifest);
        let _ = cmd_tx.send(AppCommand::RestoreSession);

        let profile_create = ProfileForm::new_default(&prefs);
        let profile_edit = selected_profile
            .and_then(|id| profiles.iter().find(|p| p.id == id))
            .map(ProfileForm::from_profile)
            .unwrap_or_else(|| ProfileForm::new_default(&prefs));
        let home_form = selected_profile
            .and_then(|id| profiles.iter().find(|p| p.id == id))
            .map(HomeForm::from_profile)
            .unwrap_or(HomeForm {
                game_version: String::new(),
                loader_kind: LoaderKind::Vanilla,
                loader_version: String::new(),
            });
        let (client_theme, custom_themes) = {
            let guard = lock_backend(&backend);
            let custom_themes: Vec<core_theme::Theme> = guard
                .settings
                .get_json(KEY_CUSTOM_THEMES)
                .map_err(AppError::Storage)?
                .unwrap_or_default();
            let active_id: Option<String> = guard
                .settings
                .get_json(KEY_THEME_ACTIVE)
                .map_err(AppError::Storage)?;
            let client_theme = active_id
                .as_deref()
                .and_then(|id| {
                    custom_themes
                        .iter()
                        .find(|theme| theme.id == id)
                        .cloned()
                        .or_else(|| core_theme::builtin(id))
                })
                .unwrap_or_else(core_theme::classic);
            (client_theme, custom_themes)
        };
        let theme = Theme::from_core(&client_theme);
        let custom_dir = match &prefs.data_dir {
            DataDirPref::Custom(path) => path.clone(),
            _ => String::new(),
        };
        let skin_store = SkinStore::load(&active_paths.data_dir).unwrap_or_else(|err| {
            tracing::warn!("skin library unavailable: {err}");
            SkinStore::empty(&active_paths.data_dir)
        });
        let selected_skin = skin_store.entries().first().map(|entry| entry.id.clone());
        let skin_name_edit = selected_skin
            .as_deref()
            .and_then(|id| skin_store.entry(id))
            .map(|entry| entry.name.clone())
            .unwrap_or_default();
        let mut app = Self {
            theme,
            backend,
            paths: active_paths,
            settings_data_dir: prefs.data_dir.clone(),
            settings_custom_dir: custom_dir,
            settings_default_memory: prefs.default_memory_mb,
            settings_default_java: prefs.default_java.clone(),
            settings_default_jvm_args: prefs.default_jvm_args.join("\n"),
            profile_create,
            profile_edit,
            edit_loaded_for: selected_profile,
            duplicate_name: selected_profile
                .and_then(|id| profiles.iter().find(|p| p.id == id))
                .map(|p| format!("{} Copy", p.name))
                .unwrap_or_default(),
            delete_confirm: None,
            import_path: String::new(),
            export_path: String::new(),
            home_form,
            home_loaded_for: selected_profile,
            client_theme,
            custom_themes,
            theme_io: String::new(),
            prefs,
            active_page: Page::Home,
            sidebar_collapsed: false,
            rendered_page: None,
            page_anim_generation: 0,
            page_anim_primed: false,
            profiles,
            selected_profile,
            toasts: Vec::new(),
            next_toast_id: 1,
            status_log: Vec::new(),
            download_jobs: Vec::new(),
            manifest: None,
            manifest_loading: true,
            manifest_error: None,
            mod_results: Vec::new(),
            mod_loading: false,
            mod_error: None,
            mod_install_busy: false,
            mod_install_slug: None,
            mod_message: None,
            modpack_inspecting: false,
            modpack_info: None,
            modpack_error: None,
            modpack_installing: false,
            modpack_message: None,
            auth_starting: false,
            auth_flow: None,
            auth_error: None,
            auth_redirect_url: String::new(),
            accounts_loading: true,
            accounts: Vec::new(),
            active_uuid: None,
            accounts_error: None,
            launch_running: false,
            skin_applying: false,
            skin_apply_error: None,
            skin_store,
            selected_skin,
            skin_name_edit,
            skin_import_path: String::new(),
            skin_import_error: None,
            skin_delete_confirm: None,
            skin_show_layers: true,
            skin_viewer: SkinViewerState::default(),
            skin_textures: HashMap::new(),
            skin_thumbnails: HashMap::new(),
            pending_skin_apply: None,
            home_show_snapshots: false,
            mods_query: String::new(),
            modpack_path: String::new(),
            local_modpacks: Vec::new(),
            logs_content: String::new(),
            logs_error: None,
            logs_modified: None,
            logs_loaded_for: None,
            logs_auto_refresh: true,
            shared,
            cmd_tx,
        };
        app.scan_local_modpacks();
        Ok(app)
    }

    /// Pull async results into the egui-side state once per frame.
    pub fn poll_shared(&mut self) {
        let (snapshot, dirty, pending_toasts, skin_outcome) = {
            let mut guard = lock_shared(&self.shared);
            let snapshot = guard.clone();
            let dirty = std::mem::take(&mut guard.profiles_dirty);
            let pending_toasts = std::mem::take(&mut guard.pending_toasts);
            let skin_outcome = guard.skin_apply_outcome.take();
            (snapshot, dirty, pending_toasts, skin_outcome)
        };
        self.status_log = snapshot.status_log;
        self.download_jobs = snapshot.download_jobs;
        self.manifest = snapshot.manifest;
        self.manifest_loading = snapshot.manifest_loading;
        self.manifest_error = snapshot.manifest_error;
        self.mod_results = snapshot.mod_results;
        self.mod_loading = snapshot.mod_loading;
        self.mod_error = snapshot.mod_error;
        self.mod_install_busy = snapshot.mod_install_busy;
        self.mod_install_slug = snapshot.mod_install_slug;
        self.mod_message = snapshot.mod_message;
        self.modpack_inspecting = snapshot.modpack_inspecting;
        self.modpack_info = snapshot.modpack_info;
        self.modpack_error = snapshot.modpack_error;
        self.modpack_installing = snapshot.modpack_installing;
        self.modpack_message = snapshot.modpack_message;
        self.auth_starting = snapshot.auth_starting;
        self.auth_flow = snapshot.auth_flow;
        self.auth_error = snapshot.auth_error;
        self.accounts_loading = snapshot.accounts_loading;
        self.accounts = snapshot.accounts;
        self.active_uuid = snapshot.active_uuid;
        self.accounts_error = snapshot.accounts_error;
        self.launch_running = snapshot.launch_running;
        self.skin_applying = snapshot.skin_applying;

        for notice in pending_toasts {
            self.push_toast(notice.kind, notice.title, notice.detail);
        }

        if dirty && let Err(err) = self.reload_profiles() {
            self.notify_error("Failed to reload profiles", err);
        }
        if let Some(outcome) = skin_outcome {
            self.handle_skin_apply_outcome(outcome);
        }
        self.sync_forms();
    }

    fn sync_forms(&mut self) {
        let selected = self
            .selected_profile
            .and_then(|id| self.profiles.iter().find(|p| p.id == id))
            .cloned();
        match &selected {
            Some(profile) => {
                if self.edit_loaded_for != Some(profile.id) {
                    self.profile_edit = ProfileForm::from_profile(profile);
                    self.edit_loaded_for = Some(profile.id);
                    self.duplicate_name = format!("{} Copy", profile.name);
                    self.delete_confirm = None;
                }
                if self.home_loaded_for != Some(profile.id) {
                    self.home_form = HomeForm::from_profile(profile);
                    self.home_loaded_for = Some(profile.id);
                }
            }
            None => {
                if self.edit_loaded_for.is_some() {
                    self.edit_loaded_for = None;
                    self.home_loaded_for = None;
                }
            }
        }
        if self.profile_create.game_version.trim().is_empty()
            && let Some(manifest) = &self.manifest
        {
            if let Some(latest) = manifest.by_channel(Channel::Release).first() {
                self.profile_create.game_version = latest.id.clone();
                self.profile_create.channel = Channel::Release;
            } else if let Some(latest) = manifest.versions.first() {
                self.profile_create.game_version = latest.id.clone();
                self.profile_create.channel = latest.channel();
            }
        }
    }

    pub fn selected_profile(&self) -> Option<&Profile> {
        self.selected_profile
            .and_then(|id| self.profiles.iter().find(|p| p.id == id))
    }

    pub fn selected_profile_clone(&self) -> Option<Profile> {
        self.selected_profile().cloned()
    }

    pub fn select_profile(&mut self, id: Option<Uuid>) {
        if self.selected_profile != id {
            self.selected_profile = id;
            self.edit_loaded_for = None;
            self.home_loaded_for = None;
            self.delete_confirm = None;
        }
        self.sync_forms();
    }

    fn backend_handle(&self) -> Result<BackendHandle, String> {
        let guard = lock_backend(&self.backend);
        Ok(guard.handle())
    }

    pub fn reload_profiles(&mut self) -> Result<(), String> {
        let handle = self.backend_handle()?;
        let profiles = handle.profiles.list().map_err(|e| e.to_string())?;
        self.profiles = profiles;
        if let Some(selected) = self.selected_profile {
            if !self.profiles.iter().any(|p| p.id == selected) {
                self.selected_profile = self.profiles.first().map(|p| p.id);
                self.edit_loaded_for = None;
                self.home_loaded_for = None;
            }
        } else if let Some(first) = self.profiles.first() {
            self.selected_profile = Some(first.id);
        }
        Ok(())
    }

    /// Register a banner, queue a toast and append the same message to the
    /// recent status log.
    pub fn report(&mut self, kind: BannerKind, title: impl Into<String>, detail: Option<String>) {
        let title = title.into();
        let message = match &detail {
            Some(detail) if !detail.is_empty() => format!("{title}: {detail}"),
            _ => title.clone(),
        };
        let mut shared = lock_shared(&self.shared);
        shared.set_banner(kind, title, detail);
        shared.push_status(kind, message);
    }

    fn push_toast(&mut self, kind: BannerKind, title: String, detail: Option<String>) {
        let now = Instant::now();
        let lifetime = match kind {
            BannerKind::Failed => Duration::from_secs(5),
            _ => Duration::from_secs(4),
        };
        let id = self.next_toast_id;
        self.next_toast_id = self.next_toast_id.wrapping_add(1);
        self.toasts.push(Toast {
            id,
            kind,
            title,
            detail,
            expires: now + lifetime,
            closing: None,
        });
        if self.toasts.len() > 5 {
            let drain = self.toasts.len() - 5;
            self.toasts.drain(0..drain);
        }
    }

    /// Whether motion is currently enabled.
    pub fn animations(&self) -> Animations {
        Animations::new(self.prefs.reduce_motion)
    }

    /// Persist and apply the reduced-motion toggle immediately.
    pub fn set_reduce_motion(&mut self, reduced: bool) -> Result<(), String> {
        if self.prefs.reduce_motion == reduced {
            return Ok(());
        }
        let mut prefs = self.prefs.clone();
        prefs.reduce_motion = reduced;
        self.persist_prefs(&prefs)?;
        self.prefs = prefs;
        Ok(())
    }

    pub fn notify_error(&mut self, title: impl Into<String>, detail: impl Into<String>) {
        self.report(BannerKind::Failed, title, Some(detail.into()));
    }

    pub fn notify_success(&mut self, title: impl Into<String>, detail: Option<String>) {
        self.report(BannerKind::Success, title, detail);
    }

    /// Remove a toast (for example after the user clicks it).
    pub fn dismiss_toast(&mut self, id: u64) {
        self.toasts.retain(|toast| toast.id != id);
    }

    pub fn cancel_auth(&mut self) {
        let mut shared = lock_shared(&self.shared);
        shared.auth_cancel = true;
        if let Some(flow) = shared.auth_flow.as_mut() {
            flow.cancel_requested = true;
        }
    }

    pub fn dismiss_auth(&mut self) {
        let mut shared = lock_shared(&self.shared);
        shared.auth_flow = None;
        shared.auth_error = None;
        shared.auth_cancel = false;
        self.auth_redirect_url.clear();
    }

    /// Surface a local sign-in validation error in the accounts UI.
    pub fn set_auth_error(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.auth_error = Some(message.clone());
        lock_shared(&self.shared).auth_error = Some(message);
    }

    /// Whether the operator's Azure AD client id is configured.
    pub fn client_id_configured(&self) -> bool {
        lock_backend(&self.backend).auth.client_id_configured()
    }

    pub fn cancel_job(&mut self, id: u64) {
        let mut shared = lock_shared(&self.shared);
        if let Some(job) = shared.download_jobs.iter_mut().find(|j| j.id == id)
            && matches!(job.state, JobState::Running)
        {
            if let Some(abort) = &job.abort {
                abort.abort();
            }
            job.abort = None;
            job.state = JobState::Canceled;
        }
    }

    pub fn clear_finished_jobs(&mut self) {
        let mut shared = lock_shared(&self.shared);
        shared
            .download_jobs
            .retain(|job| matches!(job.state, JobState::Running));
    }

    pub fn send(&mut self, command: AppCommand) -> bool {
        if self.cmd_tx.send(command).is_err() {
            self.notify_error("Background worker unavailable", "command channel closed");
            false
        } else {
            true
        }
    }

    pub fn has_active_work(&self) -> bool {
        let auth_pending = self.auth_flow.as_ref().is_some_and(|flow| {
            matches!(
                flow.status,
                AuthFlowStatus::OpeningBrowser
                    | AuthFlowStatus::WaitingForRedirect
                    | AuthFlowStatus::ExchangingCode
                    | AuthFlowStatus::CompletingXbox
            )
        });
        self.manifest_loading
            || self.mod_loading
            || self.mod_install_busy
            || self.modpack_inspecting
            || self.modpack_installing
            || self.auth_starting
            || auth_pending
            || self.accounts_loading
            || self.launch_running
            || self.skin_applying
            || self
                .download_jobs
                .iter()
                .any(|job| matches!(job.state, JobState::Running))
    }

    pub fn request_manifest(&mut self) {
        self.manifest_loading = true;
        self.manifest_error = None;
        {
            let mut shared = lock_shared(&self.shared);
            shared.manifest_loading = true;
            shared.manifest_error = None;
        }
        self.send(AppCommand::FetchManifest);
    }

    pub fn request_accounts_refresh(&mut self) {
        self.accounts_loading = true;
        self.accounts_error = None;
        {
            let mut shared = lock_shared(&self.shared);
            shared.accounts_loading = true;
            shared.accounts_error = None;
        }
        self.send(AppCommand::RefreshAccounts);
    }

    /// Persist launcher preferences to both the active and portable stores.
    fn persist_prefs(&self, prefs: &LauncherPrefs) -> Result<(), String> {
        let paths = {
            let guard = lock_backend(&self.backend);
            guard
                .settings
                .set_json(KEY_LAUNCHER, prefs)
                .map_err(|e| e.to_string())?;
            guard.paths.clone()
        };
        if let Ok(portable) = Paths::resolve(DataDirMode::Portable, None)
            && portable != paths
        {
            let db = Database::open(&portable.db_path).map_err(|e| e.to_string())?;
            let settings = SettingsStore::new(db);
            settings
                .set_json(KEY_LAUNCHER, prefs)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn save_prefs(&mut self, prefs: LauncherPrefs) -> Result<(), String> {
        self.persist_prefs(&prefs)?;
        self.prefs = prefs;
        Ok(())
    }

    /// Switch the active data directory, reopening the database and handles.
    pub fn switch_data_dir(&mut self, pref: DataDirPref) -> Result<(), String> {
        let mode = pref.to_mode();
        let paths = Paths::resolve(mode, None).map_err(|e| e.to_string())?;
        let downloader = self.backend_handle()?.downloader;
        let new_backend = Backend::open(paths.clone(), downloader).map_err(|e| e.to_string())?;

        let mut prefs = self.prefs.clone();
        prefs.data_dir = pref.clone();
        new_backend
            .settings
            .set_json(KEY_LAUNCHER, &prefs)
            .map_err(|e| e.to_string())?;
        if let Ok(portable) = Paths::resolve(DataDirMode::Portable, None)
            && portable != paths
        {
            let db = Database::open(&portable.db_path).map_err(|e| e.to_string())?;
            let settings = SettingsStore::new(db);
            settings
                .set_json(KEY_LAUNCHER, &prefs)
                .map_err(|e| e.to_string())?;
        }
        let profiles = new_backend.profiles.list().map_err(|e| e.to_string())?;
        {
            let mut guard = lock_backend(&self.backend);
            *guard = new_backend;
        }
        self.paths = paths;
        self.prefs = prefs.clone();
        self.profiles = profiles;
        self.selected_profile = self.profiles.first().map(|p| p.id);
        self.edit_loaded_for = None;
        self.home_loaded_for = None;
        self.delete_confirm = None;
        self.local_modpacks.clear();
        self.logs_content.clear();
        self.logs_loaded_for = None;
        self.logs_modified = None;
        self.accounts.clear();
        self.active_uuid = None;
        self.accounts_error = None;
        self.reload_skin_store();
        {
            let mut shared = lock_shared(&self.shared);
            shared.profiles_dirty = false;
            shared.accounts.clear();
            shared.active_uuid = None;
            shared.accounts_error = None;
            shared.accounts_loading = true;
            shared.skin_applying = false;
            shared.skin_apply_outcome = None;
        }
        self.settings_data_dir = pref.clone();
        if let DataDirPref::Custom(path) = &pref {
            self.settings_custom_dir = path.clone();
        }
        self.settings_default_memory = prefs.default_memory_mb;
        self.settings_default_java = prefs.default_java.clone();
        self.settings_default_jvm_args = prefs.default_jvm_args.join("\n");
        self.scan_local_modpacks();
        self.send(AppCommand::RefreshAccounts);
        let data_dir = self.paths.data_dir.display().to_string();
        self.notify_success("Data directory changed", Some(data_dir));
        Ok(())
    }

    pub fn reset_profile_create_form(&mut self) {
        self.profile_create = ProfileForm::new_default(&self.prefs);
        if let Some(manifest) = &self.manifest
            && let Some(latest) = manifest.by_channel(Channel::Release).first()
        {
            self.profile_create.game_version = latest.id.clone();
            self.profile_create.channel = Channel::Release;
        }
    }

    fn reload_skin_store(&mut self) {
        self.skin_store = SkinStore::load(&self.paths.data_dir).unwrap_or_else(|err| {
            tracing::warn!("skin library unavailable: {err}");
            SkinStore::empty(&self.paths.data_dir)
        });
        self.skin_textures.clear();
        self.skin_thumbnails.clear();
        self.skin_viewer.reset();
        self.selected_skin = self
            .skin_store
            .entries()
            .first()
            .map(|entry| entry.id.clone());
        self.skin_name_edit = self
            .selected_skin
            .as_deref()
            .and_then(|id| self.skin_store.entry(id))
            .map(|entry| entry.name.clone())
            .unwrap_or_default();
        self.skin_delete_confirm = None;
        self.skin_import_error = None;
        self.skin_apply_error = None;
        self.pending_skin_apply = None;
        self.skin_applying = false;
    }

    /// Select a skin for preview/apply and sync the rename buffer.
    pub fn select_skin(&mut self, id: Option<&str>) {
        self.selected_skin = id.map(str::to_string);
        self.skin_delete_confirm = None;
        self.skin_import_error = None;
        self.skin_name_edit = self
            .selected_skin
            .as_deref()
            .and_then(|skin_id| self.skin_store.entry(skin_id))
            .map(|entry| entry.name.clone())
            .unwrap_or_default();
    }

    /// Import a PNG skin from a path into the local library.
    pub fn import_skin_from_path(&mut self, path: &str) -> Result<(), String> {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            let message = "enter a path to a 64x64 or 64x32 PNG skin".to_string();
            self.skin_import_error = Some(message.clone());
            return Err(message);
        }
        match self.skin_store.import_path(Path::new(trimmed)) {
            Ok(entry) => {
                let id = entry.id.clone();
                let name = entry.name.clone();
                let _ = self.ensure_skin_texture(&id);
                self.skin_import_path.clear();
                self.skin_import_error = None;
                self.select_skin(Some(&id));
                self.notify_success(
                    "Skin imported",
                    Some(format!("`{name}` added to the local library")),
                );
                Ok(())
            }
            Err(err) => {
                self.skin_import_error = Some(err.clone());
                Err(err)
            }
        }
    }

    pub fn rename_selected_skin(&mut self) -> Result<(), String> {
        let Some(id) = self.selected_skin.clone() else {
            return Err("select a skin first".to_string());
        };
        let name = self.skin_name_edit.clone();
        self.skin_store.rename(&id, &name)?;
        self.skin_name_edit = name.trim().to_string();
        Ok(())
    }

    pub fn set_selected_skin_variant(&mut self, variant: SkinVariant) -> Result<(), String> {
        let Some(id) = self.selected_skin.clone() else {
            return Err("select a skin first".to_string());
        };
        self.skin_store.set_variant(&id, variant)
    }

    pub fn toggle_skin_favorite(&mut self, id: &str) -> Result<(), String> {
        self.skin_store.toggle_favorite(id).map(|_| ())
    }

    pub fn delete_skin(&mut self, id: &str) -> Result<(), String> {
        self.skin_store.remove(id)?;
        self.skin_textures.remove(id);
        let prefix = format!("{id}:");
        self.skin_thumbnails
            .retain(|key, _| !key.starts_with(&prefix));
        if self.selected_skin.as_deref() == Some(id) {
            self.selected_skin = self
                .skin_store
                .entries()
                .first()
                .map(|entry| entry.id.clone());
            self.skin_name_edit = self
                .selected_skin
                .as_deref()
                .and_then(|skin_id| self.skin_store.entry(skin_id))
                .map(|entry| entry.name.clone())
                .unwrap_or_default();
        }
        self.skin_delete_confirm = None;
        Ok(())
    }

    fn ensure_skin_texture(&mut self, id: &str) -> Result<Arc<SkinTexture>, String> {
        if let Some(texture) = self.skin_textures.get(id) {
            return Ok(Arc::clone(texture));
        }
        let bytes = self.skin_store.png_bytes(id)?;
        let texture = Arc::new(decode_png(&bytes)?);
        self.skin_textures
            .insert(id.to_string(), Arc::clone(&texture));
        Ok(texture)
    }

    /// Decoded skin texture, cached by skin id.
    pub fn skin_texture(&mut self, id: &str) -> Option<Arc<SkinTexture>> {
        match self.ensure_skin_texture(id) {
            Ok(texture) => Some(texture),
            Err(err) => {
                tracing::warn!("decode skin `{id}`: {err}");
                None
            }
        }
    }

    /// Cached 2D front thumbnail texture for a library entry.
    pub fn skin_thumbnail(&mut self, ctx: &egui::Context, id: &str) -> Option<egui::TextureHandle> {
        let entry = self.skin_store.entry(id)?.clone();
        let key = format!("{}:{}", entry.id, entry.variant.api_value());
        if let Some(handle) = self.skin_thumbnails.get(&key) {
            return Some(handle.clone());
        }
        let texture = self.skin_texture(id)?;
        let image = front_thumbnail(&texture, entry.variant);
        let handle = ctx.load_texture(
            format!("skin_thumb_{key}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        self.skin_thumbnails.insert(key, handle.clone());
        Some(handle)
    }

    fn resolve_library_preview(
        &mut self,
        entry: SkinEntry,
        kind: PreviewSkinKind,
    ) -> PreviewSkin {
        let texture = self.skin_texture(&entry.id);
        build_preview_skin(entry, kind, texture)
    }

    /// Resolve the 3D model texture shown in a preview card. Never returns
    /// `None`: a missing/corrupt PNG falls back to the procedural grey model,
    /// and no account/local skin falls back to the generated default Steve.
    ///
    /// Priority: `preferred_local` (an explicit selection such as the Skins
    /// page), then the signed-in account's applied skin, then the locally
    /// selected skin, then default Steve, with grey as the corrupt-PNG fallback.
    pub fn resolve_preview_skin(&mut self, preferred_local: Option<&str>) -> PreviewSkin {
        if let Some(id) = preferred_local {
            let entry = self.skin_store.entry(id).cloned();
            return match entry {
                Some(entry) => self.resolve_library_preview(entry, PreviewSkinKind::Selected),
                None => PreviewSkin {
                    id: "builtin:grey".to_string(),
                    texture: grey_fallback_shared(),
                    variant: SkinVariant::Classic,
                    kind: PreviewSkinKind::GreyFallback,
                    entry_id: None,
                },
            };
        }
        let account_entry = self
            .active_uuid
            .clone()
            .and_then(|account| self.skin_store.applied_for(&account).cloned());
        if let Some(entry) = account_entry {
            return self.resolve_library_preview(entry, PreviewSkinKind::Account);
        }
        let selected_entry = self
            .selected_skin
            .as_deref()
            .and_then(|id| self.skin_store.entry(id))
            .cloned();
        if let Some(entry) = selected_entry {
            return self.resolve_library_preview(entry, PreviewSkinKind::Selected);
        }
        PreviewSkin {
            id: "builtin:steve".to_string(),
            texture: default_steve_shared(),
            variant: SkinVariant::Classic,
            kind: PreviewSkinKind::DefaultSteve,
            entry_id: None,
        }
    }

    /// Validate local prerequisites and queue an upload of the selected skin.
    pub fn request_apply_skin(&mut self) -> Result<(), String> {
        if self.skin_applying {
            return Err("a skin upload is already in progress".to_string());
        }
        let skin_id = self
            .selected_skin
            .clone()
            .ok_or_else(|| "select a skin to apply".to_string())?;
        let entry = self
            .skin_store
            .entry(&skin_id)
            .cloned()
            .ok_or_else(|| "selected skin is not in the library".to_string())?;
        let account_uuid = self.active_uuid.clone().ok_or_else(|| {
            "No signed-in Minecraft account. Sign in on the Accounts page first.".to_string()
        })?;
        let account = self
            .accounts
            .iter()
            .find(|account| account.uuid == account_uuid)
            .ok_or_else(|| {
                "Active account details are not loaded; refresh Accounts.".to_string()
            })?;
        if account.access_token.trim().is_empty() {
            return Err(
                "The signed-in account has no Minecraft access token; sign in again.".to_string(),
            );
        }
        let png = self.skin_store.png_bytes(&skin_id)?;
        let previous_applied_skin_id = self
            .skin_store
            .applied_for(&account_uuid)
            .map(|entry| entry.id.clone());
        self.pending_skin_apply = Some(PendingSkinApply {
            previous_applied_skin_id,
        });
        self.skin_apply_error = None;
        self.skin_applying = true;
        {
            let mut shared = lock_shared(&self.shared);
            shared.skin_applying = true;
            shared.skin_apply_outcome = None;
        }
        if !self.send(AppCommand::ApplySkin {
            skin_id,
            variant: entry.variant,
            account_uuid,
            png,
        }) {
            self.skin_applying = false;
            self.pending_skin_apply = None;
            lock_shared(&self.shared).skin_applying = false;
            return Err("background worker unavailable".to_string());
        }
        Ok(())
    }

    fn handle_skin_apply_outcome(&mut self, outcome: SkinApplyOutcome) {
        self.skin_applying = false;
        let pending = self.pending_skin_apply.take();
        if outcome.ok {
            let skin_name = self
                .skin_store
                .entry(&outcome.skin_id)
                .map(|entry| entry.name.clone())
                .unwrap_or_else(|| outcome.skin_id.clone());
            match self
                .skin_store
                .mark_applied(&outcome.skin_id, &outcome.account_uuid)
            {
                Ok(()) => {
                    self.skin_apply_error = None;
                    self.notify_success(
                        "Skin applied",
                        Some(format!("`{skin_name}` is now applied to the account")),
                    );
                }
                Err(err) => {
                    self.notify_error("Skin applied but library update failed", err);
                }
            }
        } else {
            let error = outcome
                .error
                .unwrap_or_else(|| "unknown skin upload error".to_string());
            let previous = pending
                .as_ref()
                .and_then(|pending| pending.previous_applied_skin_id.as_deref());
            if let Err(err) = self
                .skin_store
                .restore_applied(&outcome.account_uuid, previous)
            {
                tracing::warn!("restore skin applied marker failed: {err}");
            }
            self.skin_apply_error = Some(error.clone());
            self.notify_error("Skin apply failed", error);
        }
    }

    pub fn scan_local_modpacks(&mut self) {
        let dir = self.paths.data_dir.join("modpacks");
        let mut found = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) != Some("mrpack") {
                    continue;
                }
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("modpack.mrpack")
                    .to_string();
                let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                found.push(LocalModpack { name, path, bytes });
            }
        }
        found.sort_by(|a, b| a.name.cmp(&b.name));
        self.local_modpacks = found;
    }

    pub fn refresh_logs(&mut self, force: bool) {
        const MAX_TAIL_BYTES: u64 = 64 * 1024;
        let path = self.paths.logs_dir.join("latest.log");
        if self.logs_loaded_for.as_ref() != Some(&path) {
            self.logs_content.clear();
            self.logs_modified = None;
            self.logs_error = None;
        }
        let metadata = match std::fs::metadata(&path) {
            Ok(metadata) => metadata,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                self.logs_loaded_for = Some(path);
                self.logs_modified = None;
                self.logs_content.clear();
                self.logs_error = None;
                return;
            }
            Err(err) => {
                self.logs_error = Some(format!("read log metadata {}: {err}", path.display()));
                self.logs_loaded_for = Some(path);
                return;
            }
        };
        let modified = metadata.modified().ok();
        let unchanged = !force
            && self.logs_loaded_for.as_ref() == Some(&path)
            && self.logs_modified == modified
            && self.logs_error.is_none();
        if unchanged {
            return;
        }
        self.logs_loaded_for = Some(path.clone());
        self.logs_modified = modified;
        match read_file_tail(&path, MAX_TAIL_BYTES) {
            Ok(text) => {
                self.logs_content = text;
                self.logs_error = None;
            }
            Err(err) => {
                self.logs_error = Some(format!("read {}: {err}", path.display()));
            }
        }
    }

    // ----- profile operations -------------------------------------------------

    pub fn create_profile_from_form(&mut self, form: &ProfileForm) -> Result<Uuid, String> {
        if form.name.trim().is_empty() {
            return Err("profile name is required".into());
        }
        if form.game_version.trim().is_empty() {
            return Err("game version is required".into());
        }
        let handle = self.backend_handle()?;
        let loader = LoaderConfig {
            kind: form.loader_kind,
            version: if form.loader_kind == LoaderKind::Vanilla
                || form.loader_version.trim().is_empty()
            {
                None
            } else {
                Some(form.loader_version.trim().to_string())
            },
        };
        let created = handle
            .profiles
            .create(&form.name, &form.game_version, loader)
            .map_err(|e| e.to_string())?;
        let mut profile = created.clone();
        form.apply_to(&mut profile);
        handle
            .profiles
            .update(&profile)
            .map_err(|e| e.to_string())?;
        self.reload_profiles()?;
        self.select_profile(Some(profile.id));
        Ok(profile.id)
    }

    pub fn update_selected_from_form(&mut self, form: &ProfileForm) -> Result<(), String> {
        let id = self
            .selected_profile
            .ok_or_else(|| "select a profile first".to_string())?;
        let handle = self.backend_handle()?;
        let mut profile = handle.profiles.get(id).map_err(|e| e.to_string())?;
        if profile.locked {
            return Err(format!(
                "profile `{}` is locked — unlock it to edit",
                profile.name
            ));
        }
        if form.name.trim().is_empty() {
            return Err("profile name is required".into());
        }
        if form.game_version.trim().is_empty() {
            return Err("game version is required".into());
        }
        form.apply_to(&mut profile);
        handle
            .profiles
            .update(&profile)
            .map_err(|e| e.to_string())?;
        self.reload_profiles()?;
        self.edit_loaded_for = None;
        self.home_loaded_for = None;
        self.sync_forms();
        Ok(())
    }

    pub fn set_profile_locked(&mut self, id: Uuid, locked: bool) -> Result<(), String> {
        let handle = self.backend_handle()?;
        handle
            .profiles
            .set_locked(id, locked)
            .map_err(|e| e.to_string())?;
        self.reload_profiles()?;
        if self.selected_profile == Some(id) {
            self.edit_loaded_for = None;
            self.home_loaded_for = None;
            self.sync_forms();
        }
        Ok(())
    }

    pub fn duplicate_profile(&mut self, id: Uuid, new_name: &str) -> Result<Uuid, String> {
        if new_name.trim().is_empty() {
            return Err("duplicate name is required".into());
        }
        let handle = self.backend_handle()?;
        let copy = handle
            .profiles
            .duplicate(id, new_name)
            .map_err(|e| e.to_string())?;
        self.reload_profiles()?;
        self.select_profile(Some(copy.id));
        Ok(copy.id)
    }

    pub fn delete_profile(&mut self, id: Uuid) -> Result<(), String> {
        let handle = self.backend_handle()?;
        handle.profiles.delete(id).map_err(|e| e.to_string())?;
        self.reload_profiles()?;
        self.delete_confirm = None;
        self.edit_loaded_for = None;
        self.home_loaded_for = None;
        self.sync_forms();
        Ok(())
    }

    pub fn import_profile_from(&mut self, path: &str) -> Result<Uuid, String> {
        let path = path.trim();
        if path.is_empty() {
            return Err("enter a profile bundle path".into());
        }
        let imported = bundle::import_from_file(Path::new(path)).map_err(|e| e.to_string())?;
        let handle = self.backend_handle()?;
        let created = handle
            .profiles
            .create(
                &imported.name,
                &imported.game_version,
                imported.loader.clone(),
            )
            .map_err(|e| e.to_string())?;
        let mut profile = imported;
        profile.id = created.id;
        profile.instance_dir = created.instance_dir;
        profile.created_at = created.created_at;
        profile.locked = false;
        handle
            .profiles
            .update(&profile)
            .map_err(|e| e.to_string())?;
        self.reload_profiles()?;
        self.select_profile(Some(profile.id));
        Ok(profile.id)
    }

    pub fn export_profile_to(&self, id: Uuid, path: &str) -> Result<(), String> {
        let path = path.trim();
        if path.is_empty() {
            return Err("enter an export file path".into());
        }
        let profile = self
            .profiles
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .ok_or_else(|| "select a profile to export".to_string())?;
        bundle::export_to_file(&profile, Path::new(path)).map_err(|e| e.to_string())
    }

    pub fn apply_home_changes(&mut self) -> Result<(), String> {
        let id = self
            .selected_profile
            .ok_or_else(|| "select a profile first".to_string())?;
        let handle = self.backend_handle()?;
        let mut profile = handle.profiles.get(id).map_err(|e| e.to_string())?;
        if profile.locked {
            return Err(format!(
                "profile `{}` is locked — unlock it to edit",
                profile.name
            ));
        }
        let version = self.home_form.game_version.trim();
        if version.is_empty() {
            return Err("game version is required".into());
        }
        profile.game_version = version.to_string();
        if let Some(manifest) = &self.manifest
            && let Some(found) = manifest.find(version)
        {
            profile.channel = found.channel();
        }
        let loader_version = self.home_form.loader_version.trim();
        profile.loader = LoaderConfig {
            kind: self.home_form.loader_kind,
            version: if self.home_form.loader_kind == LoaderKind::Vanilla
                || loader_version.is_empty()
            {
                None
            } else {
                Some(loader_version.to_string())
            },
        };
        handle
            .profiles
            .update(&profile)
            .map_err(|e| e.to_string())?;
        self.reload_profiles()?;
        self.home_loaded_for = None;
        self.edit_loaded_for = None;
        self.sync_forms();
        Ok(())
    }

    fn persist_theme_settings(&self, active_id: &str) -> Result<(), String> {
        let guard = lock_backend(&self.backend);
        guard
            .settings
            .set_json(KEY_THEME_ACTIVE, &active_id)
            .map_err(|e| e.to_string())?;
        guard
            .settings
            .set_json(KEY_CUSTOM_THEMES, &self.custom_themes)
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn unique_custom_id(&self, base: &str) -> String {
        let trimmed = base.trim();
        let seed = if trimmed.is_empty() { "theme" } else { trimmed };
        let candidate = format!("custom-{seed}");
        if core_theme::builtin(&candidate).is_none()
            && !self.custom_themes.iter().any(|theme| theme.id == candidate)
        {
            return candidate;
        }
        loop {
            let id = format!("custom-{}", Uuid::new_v4());
            if core_theme::builtin(&id).is_none()
                && !self.custom_themes.iter().any(|theme| theme.id == id)
            {
                return id;
            }
        }
    }

    /// Resolve `client_theme` into the egui design tokens used this frame.
    pub fn refresh_ui_theme(&mut self) {
        self.theme = Theme::from_core(&self.client_theme);
    }

    /// Select a theme immediately and persist the active theme id.
    pub fn select_theme(&mut self, theme: core_theme::Theme) -> Result<(), String> {
        self.client_theme = theme;
        self.theme = Theme::from_core(&self.client_theme);
        self.persist_theme_settings(&self.client_theme.id)
    }

    /// Start a new custom theme by copying the active theme.
    pub fn create_custom_theme(&mut self) {
        let mut next = self.client_theme.clone();
        let base_name = next.name.trim();
        next.id = self.unique_custom_id(&next.id);
        next.name = if base_name.is_empty() {
            "Custom theme".to_string()
        } else {
            format!("{base_name} Custom")
        };
        next.preset = None;
        self.client_theme = next;
        self.theme = Theme::from_core(&self.client_theme);
    }

    /// Validate, persist and sync the active theme to the selected profile.
    pub fn save_theme(&mut self) -> Result<(), String> {
        validate_core_theme(&self.client_theme)?;
        let mut theme = self.client_theme.clone();
        if theme.name.trim().is_empty() {
            return Err("theme name cannot be empty".to_string());
        }
        let modified_builtin = theme.is_builtin()
            && core_theme::builtin(theme.id.as_str()).is_some_and(|builtin| {
                builtin.colors != theme.colors || builtin.name != theme.name
            });
        if modified_builtin {
            if let Some(builtin) = core_theme::builtin(theme.id.as_str())
                && builtin.name == theme.name
            {
                theme.name = format!("{} Custom", theme.name);
            }
            theme.id = self.unique_custom_id(&theme.id);
            theme.preset = None;
        }
        if theme.preset.is_none() {
            if theme.id.trim().is_empty() || core_theme::builtin(theme.id.as_str()).is_some() {
                theme.id = self.unique_custom_id(&theme.id);
            }
            if let Some(existing) = self.custom_themes.iter_mut().find(|t| t.id == theme.id) {
                *existing = theme.clone();
            } else {
                self.custom_themes.push(theme.clone());
            }
        }
        self.client_theme = theme;
        self.persist_theme_settings(&self.client_theme.id)?;
        self.theme = Theme::from_core(&self.client_theme);
        if self.selected_profile.is_some() {
            let active = self.client_theme.clone();
            self.save_client_theme(&active)?;
        }
        Ok(())
    }

    /// Import a `rosty-theme` JSON document as a custom theme.
    pub fn import_theme(&mut self, json: &str) -> Result<(), String> {
        let mut theme = import_theme_json(json)?;
        theme.preset = None;
        if theme.name.trim().is_empty() {
            theme.name = "Imported theme".to_string();
        }
        if theme.id.trim().is_empty() || core_theme::builtin(theme.id.as_str()).is_some() {
            theme.id = self.unique_custom_id(&theme.id);
        }
        if let Some(existing) = self.custom_themes.iter_mut().find(|t| t.id == theme.id) {
            *existing = theme.clone();
        } else {
            self.custom_themes.push(theme.clone());
        }
        self.client_theme = theme;
        self.theme = Theme::from_core(&self.client_theme);
        self.persist_theme_settings(&self.client_theme.id)
    }

    pub fn save_client_theme(&mut self, theme: &core_theme::Theme) -> Result<(), String> {
        let id = self
            .selected_profile
            .ok_or_else(|| "select a profile first".to_string())?;
        let handle = self.backend_handle()?;
        let profile = handle.profiles.get(id).map_err(|e| e.to_string())?;
        if profile.locked {
            return Err(format!(
                "profile `{}` is locked — unlock it to edit",
                profile.name
            ));
        }
        let mut payload = profile.client_settings.clone();
        payload.theme = theme.clone();
        payload.written_by = Writer::Launcher;
        payload.updated_at = rosty_core::sync::now_rfc3339();
        handle
            .profiles
            .update_client_settings(id, payload)
            .map_err(|e| e.to_string())?;
        self.reload_profiles()?;
        self.sync_forms();
        Ok(())
    }

    pub fn toggle_mod_enabled(&mut self, mod_id: &str, enabled: bool) -> Result<(), String> {
        let id = self
            .selected_profile
            .ok_or_else(|| "select a profile first".to_string())?;
        let handle = self.backend_handle()?;
        let mut profile = handle.profiles.get(id).map_err(|e| e.to_string())?;
        if profile.locked {
            return Err(format!(
                "profile `{}` is locked — unlock it to edit",
                profile.name
            ));
        }
        let Some(entry) = profile.mods.iter_mut().find(|m| m.id == mod_id) else {
            return Err(format!("mod `{mod_id}` is not installed in this profile"));
        };
        entry.enabled = enabled;
        handle
            .profiles
            .update(&profile)
            .map_err(|e| e.to_string())?;
        self.reload_profiles()?;
        Ok(())
    }
}

fn read_file_tail(path: &Path, max_bytes: u64) -> std::io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    let start = len.saturating_sub(max_bytes);
    if start > 0 {
        file.seek(SeekFrom::Start(start))?;
    }
    let mut bytes = Vec::with_capacity((len - start) as usize);
    file.read_to_end(&mut bytes)?;
    if start > 0
        && let Some(pos) = bytes.iter().position(|&b| b == b'\n')
    {
        bytes.drain(0..=pos);
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

// ----- async worker ---------------------------------------------------------

fn spawn_worker(
    runtime: &tokio::runtime::Handle,
    mut cmd_rx: mpsc::UnboundedReceiver<AppCommand>,
    backend: Arc<Mutex<Backend>>,
    shared: Arc<Mutex<SharedState>>,
    next_job_id: Arc<AtomicU64>,
    ctx: egui::Context,
) {
    runtime.spawn(async move {
        while let Some(command) = cmd_rx.recv().await {
            let kind = command.kind();
            let backend = Arc::clone(&backend);
            let shared = Arc::clone(&shared);
            let next_job_id = Arc::clone(&next_job_id);
            let ctx_task = ctx.clone();
            tokio::spawn(async move {
                let handle = {
                    let guard = lock_backend(&backend);
                    guard.handle()
                };
                let inner = tokio::spawn(run_command(
                    command,
                    handle,
                    Arc::clone(&shared),
                    next_job_id,
                    ctx_task.clone(),
                ))
                .await;
                match inner {
                    Ok(Ok(())) => {}
                    Ok(Err(err)) => report_command_error(kind, &err, &shared),
                    Err(join_err) => {
                        let message = if join_err.is_panic() {
                            "backend call panicked (is the backend implementation available?)"
                                .to_string()
                        } else {
                            format!("background task failed: {join_err}")
                        };
                        report_command_error(kind, &message, &shared);
                    }
                }
                ctx_task.request_repaint();
            });
        }
    });
}

async fn run_command(
    command: AppCommand,
    handle: BackendHandle,
    shared: Arc<Mutex<SharedState>>,
    next_job_id: Arc<AtomicU64>,
    ctx: egui::Context,
) -> Result<(), String> {
    match command {
        AppCommand::FetchManifest => {
            {
                let mut state = lock_shared(&shared);
                state.manifest_loading = true;
                state.manifest_error = None;
            }
            ctx.request_repaint();
            let manifest = VersionManifest::fetch(handle.downloader.client())
                .await
                .map_err(|e| e.to_string())?;
            {
                let mut state = lock_shared(&shared);
                state.push_status(
                    BannerKind::Info,
                    format!(
                        "Loaded {} Minecraft versions from Mojang",
                        manifest.versions.len()
                    ),
                );
                state.manifest = Some(manifest);
                state.manifest_loading = false;
                state.manifest_error = None;
            }
            ctx.request_repaint();
            Ok(())
        }
        AppCommand::Launch { profile_id } => {
            {
                let mut state = lock_shared(&shared);
                if state.launch_running {
                    return Ok(());
                }
                state.launch_running = true;
                state.set_banner(
                    BannerKind::Info,
                    "Preparing launch",
                    Some("Resolving version, Java and game files".to_string()),
                );
            }
            ctx.request_repaint();
            let result = launch::launch_profile(
                profile_id,
                handle.profiles,
                handle.paths,
                handle.downloader,
                handle.auth,
                Arc::clone(&shared),
                next_job_id,
                ctx.clone(),
            )
            .await;
            lock_shared(&shared).launch_running = false;
            ctx.request_repaint();
            result.map_err(|e| e.to_string())
        }
        AppCommand::SearchMods { query } => {
            let query = query.trim().to_string();
            {
                let mut state = lock_shared(&shared);
                state.mod_loading = true;
                state.mod_error = None;
            }
            ctx.request_repaint();
            let client = ModrinthClient::new(handle.downloader.client().clone());
            let results = client.search(&query, 20).await.map_err(|e| e.to_string())?;
            {
                let mut state = lock_shared(&shared);
                state.mod_results = results;
                state.mod_loading = false;
                state.mod_error = None;
            }
            ctx.request_repaint();
            Ok(())
        }
        AppCommand::InstallMod { profile_id, slug } => {
            {
                let mut state = lock_shared(&shared);
                state.mod_install_busy = true;
                state.mod_install_slug = Some(slug.clone());
                state.mod_message = None;
            }
            ctx.request_repaint();
            let profile = handle.profiles.get(profile_id).map_err(|e| e.to_string())?;
            if profile.locked {
                return Err(format!(
                    "profile `{}` is locked — unlock it to install mods",
                    profile.name
                ));
            }
            if !profile.loader.kind.supports_in_game_features() {
                return Err(
                    "mods require a non-Vanilla loader; edit the profile loader first".into(),
                );
            }
            let client = ModrinthClient::new(handle.downloader.client().clone());
            let download = client
                .resolve_download(&slug, &profile.game_version, profile.loader.kind.as_str())
                .await
                .map_err(|e| e.to_string())?;
            let mut entry = download.to_mod_entry();
            let conflicts = modpacks::detect_conflicts(&profile.mods, &[entry.clone()]);
            if !conflicts.is_empty() {
                return Err(format!(
                    "conflicts with installed mods: {}",
                    conflict_summary(&conflicts)
                ));
            }
            let safe_name = safe_file_name(&download.file_name);
            entry.file_name = safe_name.clone();
            let mods_dir = handle
                .paths
                .instance_dir(&profile.instance_dir)
                .join("mods");
            std::fs::create_dir_all(&mods_dir)
                .map_err(|e| format!("create {}: {e}", mods_dir.display()))?;
            let request = DownloadRequest {
                url: download.url.clone(),
                dest: mods_dir.join(&safe_name),
                checksum: download.sha1.clone().map(Checksum::Sha1),
                resume: true,
            };
            let label = format!("{} {}", download.title, download.version_number);
            launch::download_with_job(
                &handle.downloader,
                &request,
                &label,
                &shared,
                &next_job_id,
                &ctx,
            )
            .await?;
            let mut profile = handle.profiles.get(profile_id).map_err(|e| e.to_string())?;
            if profile.locked {
                return Err(format!(
                    "profile `{}` was locked during installation",
                    profile.name
                ));
            }
            profile.mods.retain(|m| m.id != entry.id);
            profile.mods.push(entry);
            handle
                .profiles
                .update(&profile)
                .map_err(|e| e.to_string())?;
            let message = format!(
                "Installed {} {} into {}",
                download.title, download.version_number, profile.name
            );
            {
                let mut state = lock_shared(&shared);
                state.mod_install_busy = false;
                state.mod_install_slug = None;
                state.mod_message = Some(message.clone());
                state.profiles_dirty = true;
                state.push_status(BannerKind::Success, message);
            }
            ctx.request_repaint();
            Ok(())
        }
        AppCommand::InspectModpack {
            archive,
            profile_id,
        } => {
            {
                let mut state = lock_shared(&shared);
                state.modpack_inspecting = true;
                state.modpack_error = None;
                state.modpack_info = None;
            }
            ctx.request_repaint();
            let index = modpacks::parse_mrpack_index(&archive).map_err(|e| e.to_string())?;
            let profile = match profile_id {
                Some(id) => Some(handle.profiles.get(id).map_err(|e| e.to_string())?),
                None => None,
            };
            let incoming = mrpack_entries(&index);
            let conflicts = profile
                .as_ref()
                .map(|p| modpacks::detect_conflicts(&p.mods, &incoming))
                .unwrap_or_default();
            let info = ModpackInfo {
                archive,
                name: index.name.clone(),
                version_id: index.version_id.clone(),
                game_version: index
                    .dependencies
                    .get("minecraft")
                    .cloned()
                    .unwrap_or_default(),
                loader: mrpack_loader(&index.dependencies),
                summary: index.summary.clone(),
                file_count: index.files.len(),
                conflicts,
            };
            {
                let mut state = lock_shared(&shared);
                state.modpack_info = Some(info);
                state.modpack_inspecting = false;
                state.modpack_error = None;
            }
            ctx.request_repaint();
            Ok(())
        }
        AppCommand::InstallModpack {
            archive,
            profile_id,
        } => {
            {
                let mut state = lock_shared(&shared);
                state.modpack_installing = true;
                state.modpack_message = None;
                state.modpack_error = None;
            }
            ctx.request_repaint();
            if !archive.is_file() {
                return Err(format!("modpack archive not found: {}", archive.display()));
            }
            let index = modpacks::parse_mrpack_index(&archive).map_err(|e| e.to_string())?;
            let mut profile = handle.profiles.get(profile_id).map_err(|e| e.to_string())?;
            if profile.locked {
                return Err(format!(
                    "profile `{}` is locked — unlock it to install modpacks",
                    profile.name
                ));
            }
            let entries = mrpack_entries(&index);
            let conflicts = modpacks::detect_conflicts(&profile.mods, &entries);
            if !conflicts.is_empty() {
                return Err(format!(
                    "conflicts with installed mods: {}",
                    conflict_summary(&conflicts)
                ));
            }
            let game_dir = handle.paths.instance_dir(&profile.instance_dir);
            std::fs::create_dir_all(&game_dir)
                .map_err(|e| format!("create {}: {e}", game_dir.display()))?;
            let result = modpacks::install_mrpack(&archive, &game_dir, &handle.downloader)
                .await
                .map_err(|e| e.to_string())?;
            for entry in entries {
                profile.mods.retain(|m| m.id != entry.id);
                profile.mods.push(entry);
            }
            handle
                .profiles
                .update(&profile)
                .map_err(|e| e.to_string())?;

            let library = handle.paths.data_dir.join("modpacks");
            std::fs::create_dir_all(&library)
                .map_err(|e| format!("create {}: {e}", library.display()))?;
            if let Some(file_name) = archive.file_name() {
                let dest = library.join(file_name);
                let same = match (
                    std::fs::canonicalize(&archive),
                    std::fs::canonicalize(&dest),
                ) {
                    (Ok(a), Ok(b)) => a == b,
                    _ => false,
                };
                if !same {
                    copy_file_atomic(&archive, &dest)?;
                }
            }
            let message = format!(
                "Installed modpack `{}` v{} for {} ({}) — {} files, overrides applied: {}",
                result.name,
                result.version_id,
                result.game_version,
                result.loader,
                result.files_installed,
                if result.overrides_applied {
                    "yes"
                } else {
                    "no"
                }
            );
            {
                let mut state = lock_shared(&shared);
                state.modpack_installing = false;
                state.modpack_message = Some(message.clone());
                state.profiles_dirty = true;
                state.push_status(BannerKind::Success, message);
            }
            ctx.request_repaint();
            Ok(())
        }
        AppCommand::RefreshAccounts => {
            {
                let mut state = lock_shared(&shared);
                state.accounts_loading = true;
                state.accounts_error = None;
            }
            ctx.request_repaint();
            let store = handle.token_store.load().map_err(|e| e.user_message())?;
            {
                let mut state = lock_shared(&shared);
                state.accounts = store.accounts;
                state.active_uuid = store.active;
                state.accounts_loading = false;
                state.accounts_error = None;
            }
            ctx.request_repaint();
            Ok(())
        }
        AppCommand::RestoreSession => {
            {
                let mut state = lock_shared(&shared);
                state.accounts_loading = true;
                state.accounts_error = None;
            }
            ctx.request_repaint();
            let restored = handle.auth.restore_session().await;
            let store = handle.token_store.load();
            {
                let mut state = lock_shared(&shared);
                state.accounts_loading = false;
                match store {
                    Ok(store) => {
                        state.accounts = store.accounts;
                        state.active_uuid = store.active;
                        match restored {
                            Ok(Some(account)) => {
                                state.active_uuid = Some(account.uuid.clone());
                                if let Some(existing) =
                                    state.accounts.iter_mut().find(|a| a.uuid == account.uuid)
                                {
                                    *existing = account.clone();
                                }
                                state.accounts_error = None;
                                state.push_status(
                                    BannerKind::Info,
                                    format!("Restored session for {}", account.username),
                                );
                            }
                            Ok(None) => {
                                state.accounts_error = None;
                            }
                            Err(err) => {
                                state.accounts_error = Some(err.user_message());
                            }
                        }
                    }
                    Err(err) => {
                        state.accounts_error = Some(err.user_message());
                    }
                }
            }
            ctx.request_repaint();
            Ok(())
        }
        AppCommand::BeginAuthCode => {
            {
                let mut state = lock_shared(&shared);
                state.auth_starting = true;
                state.auth_cancel = false;
                state.auth_error = None;
                state.auth_flow = Some(AuthFlowState {
                    auth_url: None,
                    code_verifier: None,
                    status: AuthFlowStatus::OpeningBrowser,
                    started: Instant::now(),
                    message: Some("Preparing Microsoft sign-in…".to_string()),
                    cancel_requested: false,
                });
            }
            ctx.request_repaint();
            let start = handle
                .auth
                .begin_auth_code()
                .await
                .map_err(|e| e.user_message())?;
            let capture = match LoopbackCapture::bind().await {
                Ok(capture) => Some(capture),
                Err(err) => {
                    tracing::warn!("loopback listener unavailable: {err}");
                    None
                }
            };
            let open_result = open_in_browser(&start.authorize_url);
            {
                let mut state = lock_shared(&shared);
                state.auth_starting = false;
                if let Err(err) = &open_result {
                    state.auth_error =
                        Some(format!("{err}. Copy the sign-in URL below into your browser."));
                }
                let message = if capture.is_some() {
                    "Complete sign-in in your browser. This window updates automatically after the redirect; if it does not, paste the redirected URL below."
                } else {
                    "Loopback listener unavailable. Complete sign-in in your browser, then paste the redirected URL below."
                };
                if let Some(flow) = state.auth_flow.as_mut() {
                    flow.auth_url = Some(start.authorize_url.clone());
                    flow.code_verifier = Some(start.code_verifier.clone());
                    flow.status = AuthFlowStatus::WaitingForRedirect;
                    flow.message = Some(message.to_string());
                }
            }
            ctx.request_repaint();

            let Some(capture) = capture else {
                loop {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    let (canceled, moved_on) = {
                        let state = lock_shared(&shared);
                        let flow = state.auth_flow.as_ref();
                        let canceled =
                            state.auth_cancel || flow.is_some_and(|flow| flow.cancel_requested);
                        let moved_on = flow
                            .is_none_or(|flow| flow.status != AuthFlowStatus::WaitingForRedirect);
                        (canceled, moved_on)
                    };
                    if canceled {
                        let mut state = lock_shared(&shared);
                        state.auth_cancel = false;
                        if let Some(flow) = state.auth_flow.as_mut() {
                            flow.status = AuthFlowStatus::Canceled;
                            flow.message = Some("Sign-in canceled".to_string());
                            flow.code_verifier = None;
                        }
                        ctx.request_repaint();
                        return Ok(());
                    }
                    if moved_on {
                        return Ok(());
                    }
                }
            };
            let wait = capture.wait_for_code();
            tokio::pin!(wait);
            let deadline = tokio::time::Instant::now() + LOOPBACK_CODE_TTL;
            loop {
                let (canceled, moved_on) = {
                    let state = lock_shared(&shared);
                    let flow = state.auth_flow.as_ref();
                    let canceled = state.auth_cancel || flow.is_some_and(|f| f.cancel_requested);
                    let moved_on =
                        flow.is_none_or(|f| f.status != AuthFlowStatus::WaitingForRedirect);
                    (canceled, moved_on)
                };
                if canceled {
                    let mut state = lock_shared(&shared);
                    state.auth_cancel = false;
                    if let Some(flow) = state.auth_flow.as_mut() {
                        flow.status = AuthFlowStatus::Canceled;
                        flow.message = Some("Sign-in canceled".to_string());
                        flow.code_verifier = None;
                    }
                    ctx.request_repaint();
                    return Ok(());
                }
                if moved_on {
                    return Ok(());
                }
                tokio::select! {
                    result = &mut wait => {
                        match result {
                            Ok(code) => {
                                let verifier = {
                                    let state = lock_shared(&shared);
                                    if state.auth_cancel {
                                        None
                                    } else {
                                        state
                                            .auth_flow
                                            .as_ref()
                                            .filter(|flow| flow.status == AuthFlowStatus::WaitingForRedirect)
                                            .and_then(|flow| flow.code_verifier.clone())
                                    }
                                };
                                if let Some(verifier) = verifier {
                                    return complete_auth_flow(&handle, &shared, &ctx, code, verifier).await;
                                }
                                return Ok(());
                            }
                            Err(err) => {
                                let message = err.user_message();
                                let mut state = lock_shared(&shared);
                                state.auth_error = Some(message.clone());
                                if let Some(flow) = state.auth_flow.as_mut() {
                                    flow.status = AuthFlowStatus::Failed(message.clone());
                                    flow.message = Some(message.clone());
                                    flow.code_verifier = None;
                                }
                                state.push_status(BannerKind::Failed, format!("Sign-in failed: {message}"));
                                ctx.request_repaint();
                                return Ok(());
                            }
                        }
                    }
                    _ = tokio::time::sleep(Duration::from_millis(100)) => {
                        if tokio::time::Instant::now() >= deadline {
                            let message = "Sign-in timed out waiting for the browser redirect. Retry or paste the redirected URL.".to_string();
                            let mut state = lock_shared(&shared);
                            state.auth_error = Some(message.clone());
                            if let Some(flow) = state.auth_flow.as_mut() {
                                flow.status = AuthFlowStatus::Failed(message.clone());
                                flow.message = Some(message.clone());
                                flow.code_verifier = None;
                            }
                            state.push_status(BannerKind::Failed, format!("Sign-in failed: {message}"));
                            ctx.request_repaint();
                            return Ok(());
                        }
                    }
                }
            }
        }
        AppCommand::CompleteAuthCode { code, verifier } => {
            {
                let mut state = lock_shared(&shared);
                state.auth_error = None;
                if let Some(flow) = state.auth_flow.as_mut() {
                    if flow.status != AuthFlowStatus::WaitingForRedirect {
                        return Ok(());
                    }
                    flow.status = AuthFlowStatus::ExchangingCode;
                    flow.message = Some("Exchanging authorization code for tokens…".to_string());
                }
            }
            ctx.request_repaint();
            complete_auth_flow(&handle, &shared, &ctx, code, verifier).await?;
            Ok(())
        }
        AppCommand::SetActiveAccount { uuid } => {
            handle.auth.set_active(&uuid).map_err(|e| e.to_string())?;
            {
                let mut state = lock_shared(&shared);
                state.active_uuid = Some(uuid);
                state.accounts_error = None;
            }
            ctx.request_repaint();
            Ok(())
        }
        AppCommand::RemoveAccount { uuid } => {
            handle
                .auth
                .remove_account(&uuid)
                .map_err(|e| e.to_string())?;
            let store = handle.token_store.load().map_err(|e| e.to_string())?;
            {
                let mut state = lock_shared(&shared);
                state.accounts = store.accounts;
                state.active_uuid = store.active;
                state.accounts_error = None;
            }
            ctx.request_repaint();
            Ok(())
        }
        AppCommand::ApplySkin {
            skin_id,
            variant,
            account_uuid,
            png,
        } => {
            {
                let mut state = lock_shared(&shared);
                state.skin_applying = true;
                state.skin_apply_outcome = None;
            }
            ctx.request_repaint();
            let result = apply_skin_upload(&handle, &account_uuid, variant, &png).await;
            let (ok, error) = match result {
                Ok(()) => (true, None),
                Err(err) => (false, Some(err)),
            };
            {
                let mut state = lock_shared(&shared);
                state.skin_applying = false;
                state.skin_apply_outcome = Some(SkinApplyOutcome {
                    skin_id,
                    account_uuid,
                    ok,
                    error,
                });
            }
            ctx.request_repaint();
            Ok(())
        }
    }
}

async fn apply_skin_upload(
    handle: &BackendHandle,
    expected_uuid: &str,
    variant: SkinVariant,
    png: &[u8],
) -> Result<(), String> {
    let store = handle
        .token_store
        .load()
        .map_err(|e| format!("load account store: {e}"))?;
    let active_uuid = store.active.as_deref().ok_or_else(|| {
        "No signed-in Minecraft account. Sign in on the Accounts page first.".to_string()
    })?;
    let account = store
        .accounts
        .iter()
        .find(|account| account.uuid == active_uuid)
        .cloned()
        .ok_or_else(|| "Active account not found in token store; refresh Accounts.".to_string())?;
    if account.uuid != expected_uuid {
        return Err("active account changed while applying the skin; retry".to_string());
    }
    let account = if account.needs_relogin || account.is_expired() {
        handle
            .auth
            .refresh(&account)
            .await
            .map_err(|e| {
                format!(
                    "Minecraft session expired and could not be refreshed: {}",
                    e.user_message()
                )
            })?
    } else {
        account
    };
    if account.access_token.trim().is_empty() {
        return Err(
            "The signed-in account has no Minecraft access token; sign in again.".to_string(),
        );
    }
    upload_skin(
        handle.downloader.client(),
        &account.access_token,
        variant,
        png,
    )
    .await
}

async fn complete_auth_flow(
    handle: &BackendHandle,
    shared: &Arc<Mutex<SharedState>>,
    ctx: &egui::Context,
    code: String,
    verifier: String,
) -> Result<(), String> {
    {
        let mut state = lock_shared(shared);
        let canceled =
            state.auth_cancel || state.auth_flow.as_ref().is_some_and(|flow| flow.cancel_requested);
        if canceled {
            state.auth_cancel = false;
            if let Some(flow) = state.auth_flow.as_mut() {
                flow.status = AuthFlowStatus::Canceled;
                flow.message = Some("Sign-in canceled".to_string());
                flow.code_verifier = None;
            }
            drop(state);
            ctx.request_repaint();
            return Ok(());
        }
        state.auth_error = None;
        if let Some(flow) = state.auth_flow.as_mut() {
            flow.status = AuthFlowStatus::ExchangingCode;
            flow.message = Some("Exchanging authorization code for tokens…".to_string());
            flow.code_verifier = Some(verifier.clone());
        }
    }
    ctx.request_repaint();
    let shared_ref = Arc::clone(shared);
    let ctx_ref = ctx.clone();
    let result = handle
        .auth
        .complete_auth_code_with_progress(&code, &verifier, move |phase| {
            let (status, message) = match phase {
                AuthPhase::ExchangingCode => (
                    AuthFlowStatus::ExchangingCode,
                    "Exchanging authorization code for tokens…",
                ),
                AuthPhase::CompletingXbox => (
                    AuthFlowStatus::CompletingXbox,
                    "Completing Xbox Live and Minecraft sign-in…",
                ),
            };
            {
                let mut state = lock_shared(&shared_ref);
                if let Some(flow) = state.auth_flow.as_mut() {
                    flow.status = status;
                    flow.message = Some(message.to_string());
                }
            }
            ctx_ref.request_repaint();
        })
        .await;
    match result {
        Ok(account) => {
            let (accounts, active) = persist_account(handle, account.clone())?;
            let message = format!("Signed in as {}", account.username);
            {
                let mut state = lock_shared(shared);
                state.auth_starting = false;
                state.auth_error = None;
                state.accounts = accounts;
                state.active_uuid = active;
                state.accounts_error = None;
                if let Some(flow) = state.auth_flow.as_mut() {
                    flow.status = AuthFlowStatus::Succeeded;
                    flow.message = Some(message.clone());
                    flow.code_verifier = None;
                }
                state.push_status(BannerKind::Success, message);
            }
        }
        Err(err) => {
            let message = err.user_message();
            {
                let mut state = lock_shared(shared);
                state.auth_starting = false;
                state.auth_error = Some(message.clone());
                if let Some(flow) = state.auth_flow.as_mut() {
                    flow.status = AuthFlowStatus::Failed(message.clone());
                    flow.message = Some(message.clone());
                    flow.code_verifier = None;
                }
                state.push_status(BannerKind::Failed, format!("Sign-in failed: {message}"));
            }
        }
    }
    ctx.request_repaint();
    Ok(())
}

fn persist_account(
    handle: &BackendHandle,
    account: Account,
) -> Result<(Vec<Account>, Option<String>), String> {
    let mut store = handle.token_store.load().map_err(|e| e.to_string())?;
    store.accounts.retain(|a| a.uuid != account.uuid);
    store.accounts.push(account.clone());
    if store.active.is_none() {
        store.active = Some(account.uuid);
    }
    handle.token_store.save(&store).map_err(|e| e.to_string())?;
    Ok((store.accounts, store.active))
}

fn mrpack_entries(index: &MrpackIndex) -> Vec<ModEntry> {
    let mut entries = Vec::with_capacity(index.files.len());
    for file in &index.files {
        if let Some(env) = &file.env
            && env.client.eq_ignore_ascii_case("unsupported")
        {
            continue;
        }
        let file_name = file
            .path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&file.path)
            .to_string();
        entries.push(ModEntry {
            id: format!("file:{}", file.path),
            name: file_name.clone(),
            version_id: None,
            file_name,
            source: ModSource::Local,
            enabled: true,
        });
    }
    entries
}

fn mrpack_loader(dependencies: &std::collections::BTreeMap<String, String>) -> String {
    if dependencies.contains_key("neoforge") {
        "neoforge".to_string()
    } else if dependencies.contains_key("forge") {
        "forge".to_string()
    } else if dependencies.contains_key("fabric-loader") {
        "fabric".to_string()
    } else if dependencies.contains_key("quilt-loader") {
        "quilt".to_string()
    } else {
        "vanilla".to_string()
    }
}

fn safe_file_name(name: &str) -> String {
    let file = name
        .rsplit(['/', '\\'])
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("mod.jar");
    let sanitized: String = file
        .chars()
        .map(|c| if c.is_control() { '_' } else { c })
        .collect();
    if sanitized.is_empty() {
        "mod.jar".to_string()
    } else {
        sanitized
    }
}

fn conflict_summary(conflicts: &[ModConflict]) -> String {
    conflicts
        .iter()
        .map(|conflict| format!("{} ↔ {}: {}", conflict.a, conflict.b, conflict.reason))
        .collect::<Vec<_>>()
        .join("; ")
}

fn copy_file_atomic(src: &Path, dest: &Path) -> Result<(), String> {
    let parent = dest
        .parent()
        .ok_or_else(|| format!("invalid destination {}", dest.display()))?;
    std::fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    let file_name = dest.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = parent.join(format!(
        ".{file_name}.tmp-{}-{}",
        std::process::id(),
        Utc::now().timestamp_millis()
    ));
    std::fs::copy(src, &tmp).map_err(|e| format!("copy {}: {e}", src.display()))?;
    std::fs::rename(&tmp, dest).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("rename {}: {e}", dest.display())
    })
}

/// Extract the OAuth `code` parameter from a pasted redirect URL. Checks the
/// query string and fragment, percent-decodes the value, and returns `None`
/// when no code is present.
pub fn parse_code_from_url(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed = url::Url::parse(trimmed)
        .or_else(|_| url::Url::parse(&format!("https://{trimmed}")))
        .ok()?;
    if let Some(code) = parsed.query().and_then(code_from_pairs) {
        return Some(code);
    }
    parsed.fragment().and_then(code_from_pairs)
}

fn code_from_pairs(pairs: &str) -> Option<String> {
    for pair in pairs.split('&') {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        if key == "code" {
            let decoded = percent_decode(value);
            if !decoded.is_empty() {
                return Some(decoded);
            }
        }
    }
    None
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_value(bytes[i + 1]), hex_value(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| input.to_string())
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn open_in_browser(url: &str) -> Result<(), String> {
    let mut command = {
        #[cfg(target_os = "windows")]
        {
            let mut command = std::process::Command::new("cmd");
            command.args(["/C", "start", "", url]);
            command
        }
        #[cfg(target_os = "macos")]
        {
            let mut command = std::process::Command::new("open");
            command.arg(url);
            command
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let mut command = std::process::Command::new("xdg-open");
            command.arg(url);
            command
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
        {
            return Err("opening a browser is not supported on this platform".to_string());
        }
    };
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("failed to open browser: {e}"))
}

fn report_command_error(kind: CommandKind, err: &str, shared: &Arc<Mutex<SharedState>>) {
    let mut state = lock_shared(shared);
    match kind {
        CommandKind::FetchManifest => {
            state.manifest_loading = false;
            state.manifest_error = Some(err.to_string());
        }
        CommandKind::Launch => {
            state.launch_running = false;
            state.set_banner(BannerKind::Failed, "Launch failed", Some(err.to_string()));
            state.push_status(BannerKind::Failed, format!("Launch failed: {err}"));
        }
        CommandKind::SearchMods => {
            state.mod_loading = false;
            state.mod_error = Some(err.to_string());
        }
        CommandKind::InstallMod => {
            state.mod_install_busy = false;
            state.mod_install_slug = None;
            state.mod_message = Some(format!("Install failed: {err}"));
            state.push_status(BannerKind::Failed, format!("Mod install failed: {err}"));
        }
        CommandKind::InspectModpack => {
            state.modpack_inspecting = false;
            state.modpack_error = Some(err.to_string());
        }
        CommandKind::InstallModpack => {
            state.modpack_installing = false;
            state.modpack_message = Some(format!("Install failed: {err}"));
            state.push_status(BannerKind::Failed, format!("Modpack install failed: {err}"));
        }
        CommandKind::RefreshAccounts | CommandKind::RestoreSession => {
            state.accounts_loading = false;
            state.accounts_error = Some(err.to_string());
        }
        CommandKind::BeginAuthCode => {
            state.auth_starting = false;
            state.auth_error = Some(err.to_string());
            state.auth_flow = Some(AuthFlowState {
                auth_url: None,
                code_verifier: None,
                status: AuthFlowStatus::Failed(err.to_string()),
                started: Instant::now(),
                message: Some(err.to_string()),
                cancel_requested: false,
            });
        }
        CommandKind::CompleteAuthCode => {
            state.auth_error = Some(err.to_string());
            if let Some(flow) = state.auth_flow.as_mut()
                && matches!(
                    flow.status,
                    AuthFlowStatus::ExchangingCode | AuthFlowStatus::CompletingXbox
                )
            {
                flow.status = AuthFlowStatus::Failed(err.to_string());
                flow.message = Some(err.to_string());
                flow.code_verifier = None;
            }
        }
        CommandKind::SetActiveAccount | CommandKind::RemoveAccount => {
            state.accounts_error = Some(err.to_string());
        }
        CommandKind::ApplySkin => {
            state.skin_applying = false;
            state.set_banner(
                BannerKind::Failed,
                "Skin apply failed",
                Some(err.to_string()),
            );
            state.push_status(BannerKind::Failed, format!("Skin apply failed: {err}"));
        }
    }
}

/// Query whether a download job carries an abort handle.
pub fn job_abortable(job: &DownloadJob) -> bool {
    matches!(job.state, JobState::Running) && job.abort.is_some()
}

/// Fraction completed for a download job, if the total size is known.
pub fn job_fraction(job: &DownloadJob) -> Option<f32> {
    job.progress.fraction()
}

/// Build the preview model result for a library entry. A missing/corrupt
/// texture yields the procedural grey fallback instead of an error message.
fn build_preview_skin(
    entry: SkinEntry,
    kind: PreviewSkinKind,
    texture: Option<Arc<SkinTexture>>,
) -> PreviewSkin {
    match texture {
        Some(texture) => PreviewSkin {
            id: entry.id.clone(),
            texture,
            variant: entry.variant,
            kind,
            entry_id: Some(entry.id),
        },
        None => PreviewSkin {
            id: "builtin:grey".to_string(),
            texture: grey_fallback_shared(),
            variant: entry.variant,
            kind: PreviewSkinKind::GreyFallback,
            entry_id: Some(entry.id),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{build_preview_skin, parse_code_from_url, PreviewSkinKind, SkinEntry, SkinVariant};

    #[test]
    fn missing_or_corrupt_texture_uses_grey_fallback() {
        let entry = SkinEntry {
            id: "missing-skin".to_string(),
            name: "Missing".to_string(),
            variant: SkinVariant::Slim,
            favorite: false,
            applied_to: Vec::new(),
            created_at: "2026-01-01T00:00:00Z".to_string(),
        };
        let preview = build_preview_skin(entry.clone(), PreviewSkinKind::Account, None);
        assert_eq!(preview.kind, PreviewSkinKind::GreyFallback);
        assert_eq!(preview.id, "builtin:grey");
        assert_eq!(preview.variant, SkinVariant::Slim);
        assert_eq!(preview.entry_id.as_deref(), Some("missing-skin"));
        assert_eq!(preview.texture.pixels().len(), 64 * 64 * 4);
        assert!(preview.texture.pixels().chunks(4).any(|p| p[3] > 0));

        let texture = crate::skins::grey_fallback_shared();
        let preview = build_preview_skin(entry, PreviewSkinKind::Selected, Some(texture));
        assert_eq!(preview.kind, PreviewSkinKind::Selected);
        assert_eq!(preview.id, "missing-skin");
    }

    #[test]
    fn parse_code_from_url_handles_query_fragment_and_percent_encoding() {
        let query = "http://localhost:53917/?code=M.C107_BAY.2%2Babc%2Fdef&lc=1033";
        assert_eq!(
            parse_code_from_url(query).as_deref(),
            Some("M.C107_BAY.2+abc/def")
        );
        let fragment = "http://localhost:53917/#code=M.C107_BAY.xyz%3D&state=1";
        assert_eq!(
            parse_code_from_url(fragment).as_deref(),
            Some("M.C107_BAY.xyz=")
        );
        assert_eq!(parse_code_from_url("  "), None);
        assert_eq!(parse_code_from_url("http://localhost:53917/"), None);
        assert_eq!(
            parse_code_from_url("http://localhost:53917/?error=access_denied"),
            None
        );
        assert_eq!(
            parse_code_from_url("localhost:53917/?code=M.C107_BAY.raw").as_deref(),
            Some("M.C107_BAY.raw")
        );
    }
}
