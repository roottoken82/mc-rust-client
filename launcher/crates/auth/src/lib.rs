//! `auth` — Microsoft/Minecraft authentication via the live.com auth-code
//! flow (default, no app registration) or the Azure AD device-code flow when a
//! client id is configured, with token refresh and encrypted at-rest token
//! storage.
//!
//! CONTRACT: public surface used by the app. Tokens are never logged; the
//! store encrypts with a machine key or an optional passphrase.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use chrono::{DateTime, Duration as ChronoDuration, Utc};
use reqwest::{Client, StatusCode};
use ring::aead::{self, AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub type Result<T, E = AuthError> = std::result::Result<T, E>;

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("request failed: {0}")]
    Request(#[from] reqwest::Error),
    #[error("Microsoft/Minecraft API returned error `{error}`: {description}")]
    Api { error: String, description: String },
    #[error("device code flow expired; start again")]
    Expired,
    #[error("authorization declined by user")]
    Declined,
    #[error("account does not own Minecraft (purchase check failed)")]
    NoOwnership,
    #[error("token store error: {0}")]
    Store(String),
    #[error("I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("account not found: {0}")]
    AccountNotFound(String),
    #[error("Microsoft client id is not configured (set ROSTY_MS_CLIENT_ID)")]
    NoClientId,
}

/// Which Microsoft OAuth endpoint issued an account's refresh token. Determines
/// which token endpoint `refresh` must call.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TokenSource {
    /// Azure AD device-code flow (`login.microsoftonline.com`).
    #[default]
    Azure,
    /// Legacy live.com auth-code flow (`login.live.com`).
    Live,
}

/// A completed login for one Minecraft account.
#[derive(Clone, Serialize, Deserialize)]
pub struct Account {
    /// Minecraft UUID (no dashes).
    pub uuid: String,
    pub username: String,
    /// Minecraft access token (short-lived; refreshable).
    pub access_token: String,
    pub refresh_token: String,
    pub xuid: String,
    pub expires_at: DateTime<Utc>,
    /// Endpoint family that issued the refresh token (defaults to Azure for
    /// stores written before the live.com flow existed).
    #[serde(default)]
    pub token_source: TokenSource,
}

impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Account")
            .field("uuid", &self.uuid)
            .field("username", &self.username)
            .field("access_token", &"<redacted>")
            .field("refresh_token", &"<redacted>")
            .field("xuid", &self.xuid)
            .field("expires_at", &self.expires_at)
            .field("token_source", &self.token_source)
            .finish()
    }
}

impl Account {
    pub fn is_expired(&self) -> bool {
        Utc::now() >= self.expires_at
    }
}

/// The result of starting a device-code flow; show `user_code`/`verification_uri`.
#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCodeResponse {
    pub user_code: String,
    pub device_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    #[serde(default)]
    pub message: Option<String>,
}

/// Outcome of a single poll tick.
#[derive(Debug, Clone)]
pub enum PollResult {
    /// Still waiting for the user.
    Pending,
    Succeeded(Account),
    Expired,
    Declined,
}

/// Persisted account state (accounts + which one is active).
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct AccountStore {
    pub accounts: Vec<Account>,
    pub active: Option<String>,
}

impl fmt::Debug for AccountStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountStore")
            .field("accounts", &self.accounts)
            .field("active", &self.active)
            .finish()
    }
}

/// Storage abstraction for accounts. Implementations encrypt at rest.
pub trait TokenStore: Send + Sync {
    fn load(&self) -> Result<AccountStore>;
    fn save(&self, store: &AccountStore) -> Result<()>;
}

/// File-backed store. Encrypts the payload with AES-256-GCM; the key comes
/// from a machine-local secret file, or a passphrase when `with_passphrase`.
pub struct FileTokenStore {
    path: PathBuf,
    key_source: StoreKeySource,
}

enum StoreKeySource {
    Machine,
    Passphrase(Vec<u8>),
}

const STORE_MAGIC: &[u8; 8] = b"VSPRAUTH";
const STORE_VERSION: u8 = 2;
const STORE_VERSION_LEGACY: u8 = 1;
const MODE_MACHINE: u8 = 0;
const MODE_PASSPHRASE: u8 = 1;
const KEY_LEN: usize = 32;
const SALT_LEN: usize = 16;
const KDF_PARAMS_LEN: usize = 4;
const PBKDF2_ITERATIONS: u32 = 600_000;
const LEGACY_PBKDF2_ITERATIONS: u32 = 100_000;
const MACHINE_KEY_FILE: &str = ".rosty-auth.key";
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

impl FileTokenStore {
    /// Machine-keyed store (creates/uses a 0600 key file next to the data dir).
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            key_source: StoreKeySource::Machine,
        }
    }

    /// Passphrase-keyed store (optional portable-mode encryption).
    pub fn with_passphrase(path: PathBuf, passphrase: &str) -> Result<Self> {
        Ok(Self {
            path,
            key_source: StoreKeySource::Passphrase(passphrase.as_bytes().to_vec()),
        })
    }

    fn machine_key_path(&self) -> PathBuf {
        let parent = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        parent.join(MACHINE_KEY_FILE)
    }

    fn load_machine_key(&self) -> Result<[u8; KEY_LEN]> {
        let key_path = self.machine_key_path();
        let bytes = match fs::read(&key_path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(AuthError::Store(format!(
                    "machine key file {} is missing",
                    key_path.display()
                )));
            }
            Err(source) => {
                return Err(AuthError::Io {
                    path: key_path.display().to_string(),
                    source,
                });
            }
        };
        key_from_bytes(&bytes, &key_path)
    }

    fn load_or_create_machine_key(&self) -> Result<[u8; KEY_LEN]> {
        let key_path = self.machine_key_path();
        match fs::read(&key_path) {
            Ok(bytes) => return key_from_bytes(&bytes, &key_path),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(AuthError::Io {
                    path: key_path.display().to_string(),
                    source,
                });
            }
        }

        let parent = key_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent).map_err(|source| AuthError::Io {
            path: parent.display().to_string(),
            source,
        })?;

        let mut key = [0u8; KEY_LEN];
        random_bytes(&mut key)?;

        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }

        match opts.open(&key_path) {
            Ok(mut file) => {
                let write_result = file.write_all(&key).and_then(|_| file.sync_all());
                drop(file);
                if let Err(source) = write_result {
                    let _ = fs::remove_file(&key_path);
                    return Err(AuthError::Io {
                        path: key_path.display().to_string(),
                        source,
                    });
                }
                set_private_permissions(&key_path)?;
                Ok(key)
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                // Another process created the key concurrently.
                let bytes = fs::read(&key_path).map_err(|source| AuthError::Io {
                    path: key_path.display().to_string(),
                    source,
                })?;
                key_from_bytes(&bytes, &key_path)
            }
            Err(source) => Err(AuthError::Io {
                path: key_path.display().to_string(),
                source,
            }),
        }
    }
}

fn key_from_bytes(bytes: &[u8], path: &Path) -> Result<[u8; KEY_LEN]> {
    if bytes.len() != KEY_LEN {
        return Err(AuthError::Store(format!(
            "invalid machine key file at {} (expected {} bytes)",
            path.display(),
            KEY_LEN
        )));
    }
    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(bytes);
    Ok(key)
}

fn random_bytes(buf: &mut [u8]) -> Result<()> {
    SystemRandom::new()
        .fill(buf)
        .map_err(|_| AuthError::Store("failed to obtain random bytes".to_string()))
}

fn make_aead_key(key_bytes: [u8; KEY_LEN]) -> Result<LessSafeKey> {
    let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes)
        .map_err(|_| AuthError::Store("failed to initialize AES-256-GCM key".to_string()))?;
    Ok(LessSafeKey::new(unbound))
}

fn derive_passphrase_key(
    passphrase: &[u8],
    salt: &[u8; SALT_LEN],
    iterations: u32,
) -> Result<LessSafeKey> {
    let mut key_bytes = [0u8; KEY_LEN];
    let iterations = NonZeroU32::new(iterations)
        .ok_or_else(|| AuthError::Store("invalid PBKDF2 iteration count 0".to_string()))?;
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        iterations,
        salt,
        passphrase,
        &mut key_bytes,
    );
    make_aead_key(key_bytes)
}

#[cfg(unix)]
fn set_private_permissions(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|source| AuthError::Io {
        path: path.display().to_string(),
        source,
    })
}

#[cfg(not(unix))]
fn set_private_permissions(_path: &Path) -> Result<()> {
    Ok(())
}

fn write_private_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| AuthError::Io {
        path: parent.display().to_string(),
        source,
    })?;

    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("token-store");
    let tmp = parent.join(format!(
        ".{file_name}.tmp.{}.{}",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }

    let mut file = opts.open(&tmp).map_err(|source| AuthError::Io {
        path: tmp.display().to_string(),
        source,
    })?;
    let write_result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    if let Err(source) = write_result {
        let _ = fs::remove_file(&tmp);
        return Err(AuthError::Io {
            path: tmp.display().to_string(),
            source,
        });
    }
    if let Err(source) = set_private_permissions(&tmp) {
        let _ = fs::remove_file(&tmp);
        return Err(source);
    }
    if let Err(source) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(AuthError::Io {
            path: path.display().to_string(),
            source,
        });
    }
    Ok(())
}

impl TokenStore for FileTokenStore {
    fn load(&self) -> Result<AccountStore> {
        let data = match fs::read(&self.path) {
            Ok(data) => data,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Ok(AccountStore::default());
            }
            Err(source) => {
                return Err(AuthError::Io {
                    path: self.path.display().to_string(),
                    source,
                });
            }
        };

        let header_len = STORE_MAGIC.len() + 2;
        if data.len() < header_len {
            return Err(AuthError::Store(
                "token store file is truncated".to_string(),
            ));
        }
        if &data[..STORE_MAGIC.len()] != STORE_MAGIC {
            return Err(AuthError::Store(
                "token store file has an invalid header".to_string(),
            ));
        }
        let version = data[STORE_MAGIC.len()];
        if version != STORE_VERSION && version != STORE_VERSION_LEGACY {
            return Err(AuthError::Store(format!(
                "unsupported token store version {version}"
            )));
        }
        let mode = data[STORE_MAGIC.len() + 1];
        let mut pos = header_len;
        let iterations = if version >= STORE_VERSION {
            if data.len() < pos + KDF_PARAMS_LEN {
                return Err(AuthError::Store(
                    "token store file is truncated".to_string(),
                ));
            }
            let raw = u32::from_be_bytes([
                data[pos],
                data[pos + 1],
                data[pos + 2],
                data[pos + 3],
            ]);
            pos += KDF_PARAMS_LEN;
            raw
        } else {
            LEGACY_PBKDF2_ITERATIONS
        };

        let key = match mode {
            MODE_MACHINE => {
                if !matches!(self.key_source, StoreKeySource::Machine) {
                    return Err(AuthError::Store(
                        "token store is machine-keyed but was opened with a passphrase".to_string(),
                    ));
                }
                make_aead_key(self.load_machine_key()?)?
            }
            MODE_PASSPHRASE => {
                let StoreKeySource::Passphrase(passphrase) = &self.key_source else {
                    return Err(AuthError::Store(
                        "token store is passphrase-protected; pass a passphrase".to_string(),
                    ));
                };
                if data.len() < pos + SALT_LEN {
                    return Err(AuthError::Store(
                        "token store file is truncated".to_string(),
                    ));
                }
                let mut salt = [0u8; SALT_LEN];
                salt.copy_from_slice(&data[pos..pos + SALT_LEN]);
                pos += SALT_LEN;
                derive_passphrase_key(passphrase, &salt, iterations)?
            }
            other => {
                return Err(AuthError::Store(format!(
                    "unknown token store encryption mode {other}"
                )));
            }
        };

        if data.len() < pos + aead::NONCE_LEN + aead::AES_256_GCM.tag_len() {
            return Err(AuthError::Store(
                "token store file is truncated".to_string(),
            ));
        }
        let header = data[..pos].to_vec();
        let mut nonce_bytes = [0u8; aead::NONCE_LEN];
        nonce_bytes.copy_from_slice(&data[pos..pos + aead::NONCE_LEN]);
        pos += aead::NONCE_LEN;
        let mut ciphertext = data[pos..].to_vec();

        let nonce = Nonce::assume_unique_for_key(nonce_bytes);
        let plaintext = key
            .open_in_place(nonce, Aad::from(&header), &mut ciphertext)
            .map_err(|_| {
                AuthError::Store(
                    "failed to decrypt token store (wrong passphrase or corrupted file)"
                        .to_string(),
                )
            })?;
        Ok(serde_json::from_slice(plaintext)?)
    }

    fn save(&self, store: &AccountStore) -> Result<()> {
        let plaintext = serde_json::to_vec(store)?;
        let mut header =
            Vec::with_capacity(STORE_MAGIC.len() + 2 + KDF_PARAMS_LEN + SALT_LEN);
        header.extend_from_slice(STORE_MAGIC);
        header.push(STORE_VERSION);

        let key = match &self.key_source {
            StoreKeySource::Machine => {
                header.push(MODE_MACHINE);
                header.extend_from_slice(&0u32.to_be_bytes());
                make_aead_key(self.load_or_create_machine_key()?)?
            }
            StoreKeySource::Passphrase(passphrase) => {
                header.push(MODE_PASSPHRASE);
                header.extend_from_slice(&PBKDF2_ITERATIONS.to_be_bytes());
                let mut salt = [0u8; SALT_LEN];
                random_bytes(&mut salt)?;
                header.extend_from_slice(&salt);
                derive_passphrase_key(passphrase, &salt, PBKDF2_ITERATIONS)?
            }
        };

        let mut nonce_bytes = [0u8; aead::NONCE_LEN];
        random_bytes(&mut nonce_bytes)?;
        let nonce = Nonce::assume_unique_for_key(nonce_bytes);

        let mut in_out = plaintext;
        key.seal_in_place_append_tag(nonce, Aad::from(&header), &mut in_out)
            .map_err(|_| AuthError::Store("failed to encrypt token store".to_string()))?;

        let mut out = header;
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&in_out);
        write_private_file(&self.path, &out)
    }
}

const DEVICE_CODE_SCOPE: &str = "XboxLive.signin XboxLive.offline_access";
const DEVICE_CODE_GRANT_TYPE: &str = "urn:ietf:params:oauth:grant-type:device_code";

/// Public client id used by the legacy login.live.com flow (same as MultiMC /
/// Prism Launcher). Not a secret; requires no Azure app registration.
const LIVE_CLIENT_ID: &str = "00000000402b5328";
const LIVE_REDIRECT_URI: &str = "https://login.live.com/oauth20_desktop.srf";
const LIVE_SCOPE_ENCODED: &str = "XboxLive.signin%20offline_access";
const LIVE_REDIRECT_URI_ENCODED: &str = "https%3A%2F%2Flogin.live.com%2Foauth20_desktop.srf";

#[derive(Debug, Clone)]
struct Endpoints {
    device_code: String,
    token: String,
    live_authorize: String,
    live_token: String,
    xbl: String,
    xsts: String,
    mc_login: String,
    mc_entitlements: String,
    mc_profile: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            device_code: "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode"
                .to_string(),
            token: "https://login.microsoftonline.com/consumers/oauth2/v2.0/token".to_string(),
            live_authorize: "https://login.live.com/oauth20_authorize.srf".to_string(),
            live_token: "https://login.live.com/oauth20_token.srf".to_string(),
            xbl: "https://user.auth.xboxlive.com/user/authenticate".to_string(),
            xsts: "https://xsts.auth.xboxlive.com/xsts/authorize".to_string(),
            mc_login: "https://api.minecraftservices.com/authentication/login_with_xbox"
                .to_string(),
            mc_entitlements: "https://api.minecraftservices.com/entitlements/mcstore".to_string(),
            mc_profile: "https://api.minecraftservices.com/minecraft/profile".to_string(),
        }
    }
}

/// The Microsoft OAuth entry point.
pub struct AuthManager {
    client: Client,
    store: Arc<dyn TokenStore>,
    client_id: String,
    endpoints: Endpoints,
}

enum PollOutcome {
    Pending,
    SlowDown,
    Succeeded(Account),
    Expired,
    Declined,
}

#[derive(Deserialize)]
struct OAuthErrorBody {
    error: String,
    #[serde(default)]
    error_description: String,
}

#[derive(Deserialize)]
struct MicrosoftTokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: u64,
}

#[derive(Deserialize, Default)]
struct XboxAuthResponse {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims", default)]
    display_claims: XboxDisplayClaims,
}

#[derive(Deserialize, Default)]
struct XboxDisplayClaims {
    #[serde(default)]
    xui: Vec<XboxXuiClaim>,
}

#[derive(Deserialize, Default)]
struct XboxXuiClaim {
    #[serde(default)]
    uhs: Option<String>,
    #[serde(default)]
    xid: Option<String>,
}

#[derive(Deserialize)]
struct MinecraftLoginResponse {
    access_token: String,
    #[serde(default)]
    expires_in: u64,
}

#[derive(Deserialize, Default)]
struct EntitlementsResponse {
    #[serde(default)]
    items: Vec<EntitlementItem>,
}

#[derive(Deserialize)]
struct EntitlementItem {
    name: String,
}

#[derive(Deserialize)]
struct MinecraftProfile {
    id: String,
    name: String,
}

fn parse_api_error(status: StatusCode, body: &str) -> AuthError {
    if let Ok(oauth) = serde_json::from_str::<OAuthErrorBody>(body) {
        if !oauth.error.is_empty() {
            return AuthError::Api {
                error: oauth.error,
                description: oauth.error_description,
            };
        }
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(xerr) = value.get("XErr") {
            let code = match xerr {
                serde_json::Value::Number(n) => n.to_string(),
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            let message = value
                .get("Message")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string();
            return AuthError::Api {
                error: format!("XErr {code}"),
                description: message,
            };
        }
    }
    let description: String = body.chars().take(300).collect();
    AuthError::Api {
        error: format!("HTTP {}", status.as_u16()),
        description,
    }
}

impl AuthManager {
    /// `client_id` is the Azure AD app registration (public client) the
    /// operator owns. Pass `None` to read `ROSTY_MS_CLIENT_ID`. When absent,
    /// the live.com auth-code flow is used and no error is raised.
    pub fn new(client: Client, store: Arc<dyn TokenStore>, client_id: Option<String>) -> Self {
        let client_id = client_id
            .or_else(|| std::env::var("ROSTY_MS_CLIENT_ID").ok())
            .unwrap_or_default();
        Self {
            client,
            store,
            client_id,
            endpoints: Endpoints::default(),
        }
    }

    /// Whether an Azure AD client id is configured for the device-code flow.
    /// When false, callers should use the live.com auth-code flow.
    pub fn device_code_available(&self) -> bool {
        !self.client_id.trim().is_empty()
    }

    fn client_id(&self) -> Result<&str> {
        let id = self.client_id.trim();
        if id.is_empty() {
            Err(AuthError::NoClientId)
        } else {
            Ok(id)
        }
    }

    /// Build the live.com authorization URL for the auth-code flow. Open it in
    /// the user's browser; after sign-in they paste the redirected URL back
    /// into [`AuthManager::complete_auth_code`].
    pub async fn begin_auth_code(&self) -> Result<String> {
        Ok(format!(
            "{}?client_id={}&response_type=code&redirect_uri={}&scope={}",
            self.endpoints.live_authorize,
            LIVE_CLIENT_ID,
            LIVE_REDIRECT_URI_ENCODED,
            LIVE_SCOPE_ENCODED,
        ))
    }

    /// Exchange the authorization code from the redirected URL for a
    /// Minecraft account and persist it as active.
    pub async fn complete_auth_code(&self, code: &str) -> Result<Account> {
        let code = code.trim();
        if code.is_empty() {
            return Err(AuthError::Api {
                error: "invalid_request".to_string(),
                description: "authorization code is empty".to_string(),
            });
        }
        let response = self
            .client
            .post(&self.endpoints.live_token)
            .form(&[
                ("client_id", LIVE_CLIENT_ID),
                ("code", code),
                ("grant_type", "authorization_code"),
                ("redirect_uri", LIVE_REDIRECT_URI),
            ])
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;
        if !status.is_success() {
            return Err(parse_api_error(status, &body));
        }
        let token: MicrosoftTokenResponse = serde_json::from_str(&body)?;
        if token.access_token.is_empty() {
            return Err(AuthError::Api {
                error: "invalid_response".to_string(),
                description: "Microsoft token response has no access_token".to_string(),
            });
        }
        let account = self
            .complete_xbox_chain(token, None, TokenSource::Live)
            .await?;
        self.persist_account(&account, true)?;
        Ok(account)
    }

    /// Begin the device-code flow; returns the code the user enters at
    /// `verification_uri`.
    pub async fn begin_device_code(&self) -> Result<DeviceCodeResponse> {
        let client_id = self.client_id()?.to_string();
        let response = self
            .client
            .post(&self.endpoints.device_code)
            .form(&[
                ("client_id", client_id.as_str()),
                ("scope", DEVICE_CODE_SCOPE),
            ])
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;
        if !status.is_success() {
            return Err(parse_api_error(status, &body));
        }
        Ok(serde_json::from_str(&body)?)
    }

    async fn poll_once(&self, device: &DeviceCodeResponse) -> Result<PollOutcome> {
        let client_id = self.client_id()?.to_string();
        let response = self
            .client
            .post(&self.endpoints.token)
            .form(&[
                ("client_id", client_id.as_str()),
                ("grant_type", DEVICE_CODE_GRANT_TYPE),
                ("device_code", device.device_code.as_str()),
            ])
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;
        if status.is_success() {
            let token: MicrosoftTokenResponse = serde_json::from_str(&body)?;
            if token.access_token.is_empty() {
                return Err(AuthError::Api {
                    error: "invalid_response".to_string(),
                    description: "Microsoft token response has no access_token".to_string(),
                });
            }
            let account = self
                .complete_xbox_chain(token, None, TokenSource::Azure)
                .await?;
            return Ok(PollOutcome::Succeeded(account));
        }

        let oauth: OAuthErrorBody = match serde_json::from_str(&body) {
            Ok(oauth) => oauth,
            Err(_) => return Err(parse_api_error(status, &body)),
        };
        match oauth.error.as_str() {
            "authorization_pending" => Ok(PollOutcome::Pending),
            "slow_down" => Ok(PollOutcome::SlowDown),
            "authorization_declined" => Ok(PollOutcome::Declined),
            "expired_token" => Ok(PollOutcome::Expired),
            _ => Err(AuthError::Api {
                error: oauth.error,
                description: oauth.error_description,
            }),
        }
    }

    /// One poll of the token endpoint for a pending device code.
    ///
    /// A `slow_down` response is surfaced as [`PollResult::Pending`]; use
    /// [`AuthManager::complete`] to poll with the adjusted interval.
    pub async fn poll(&self, device: &DeviceCodeResponse) -> Result<PollResult> {
        match self.poll_once(device).await? {
            PollOutcome::Pending | PollOutcome::SlowDown => Ok(PollResult::Pending),
            PollOutcome::Succeeded(account) => Ok(PollResult::Succeeded(account)),
            PollOutcome::Expired => Ok(PollResult::Expired),
            PollOutcome::Declined => Ok(PollResult::Declined),
        }
    }

    /// Poll until done/expired/declined, invoking `on_pending` between ticks.
    pub async fn complete(
        &self,
        device: &DeviceCodeResponse,
        mut on_pending: impl FnMut(),
    ) -> Result<Account> {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(device.expires_in);
        let mut interval = device.interval;
        loop {
            if tokio::time::Instant::now() >= deadline {
                return Err(AuthError::Expired);
            }
            match self.poll_once(device).await? {
                PollOutcome::Succeeded(account) => {
                    self.persist_account(&account, true)?;
                    return Ok(account);
                }
                PollOutcome::Expired => return Err(AuthError::Expired),
                PollOutcome::Declined => return Err(AuthError::Declined),
                PollOutcome::Pending => {
                    on_pending();
                    tokio::time::sleep(Duration::from_secs(interval)).await;
                }
                PollOutcome::SlowDown => {
                    interval = interval.saturating_add(5);
                    on_pending();
                    tokio::time::sleep(Duration::from_secs(interval)).await;
                }
            }
        }
    }

    /// Refresh an account's access token in place and persist it. Routes to
    /// `login.live.com` for accounts obtained via the auth-code flow and to the
    /// Azure AD token endpoint for device-code accounts.
    pub async fn refresh(&self, account: &Account) -> Result<Account> {
        if account.refresh_token.is_empty() {
            return Err(AuthError::Api {
                error: "invalid_request".to_string(),
                description: "account has no refresh_token".to_string(),
            });
        }
        let response = match account.token_source {
            TokenSource::Live => {
                self.client
                    .post(&self.endpoints.live_token)
                    .form(&[
                        ("client_id", LIVE_CLIENT_ID),
                        ("grant_type", "refresh_token"),
                        ("refresh_token", account.refresh_token.as_str()),
                        ("redirect_uri", LIVE_REDIRECT_URI),
                    ])
                    .send()
                    .await?
            }
            TokenSource::Azure => {
                let client_id = self.client_id()?.to_string();
                self.client
                    .post(&self.endpoints.token)
                    .form(&[
                        ("client_id", client_id.as_str()),
                        ("grant_type", "refresh_token"),
                        ("refresh_token", account.refresh_token.as_str()),
                        ("scope", DEVICE_CODE_SCOPE),
                    ])
                    .send()
                    .await?
            }
        };
        let status = response.status();
        let body = response.text().await?;
        if !status.is_success() {
            return Err(parse_api_error(status, &body));
        }
        let token: MicrosoftTokenResponse = serde_json::from_str(&body)?;
        if token.access_token.is_empty() {
            return Err(AuthError::Api {
                error: "invalid_response".to_string(),
                description: "Microsoft refresh response has no access_token".to_string(),
            });
        }
        let refreshed = self
            .complete_xbox_chain(
                token,
                Some(account.refresh_token.clone()),
                account.token_source,
            )
            .await?;
        self.persist_account(&refreshed, false)?;
        Ok(refreshed)
    }

    async fn complete_xbox_chain(
        &self,
        ms_token: MicrosoftTokenResponse,
        fallback_refresh: Option<String>,
        token_source: TokenSource,
    ) -> Result<Account> {
        let refresh_token = ms_token
            .refresh_token
            .clone()
            .filter(|t| !t.is_empty())
            .or(fallback_refresh)
            .ok_or_else(|| AuthError::Api {
                error: "invalid_response".to_string(),
                description: "Microsoft token response has no refresh_token".to_string(),
            })?;
        let ms_expires_in = ms_token.expires_in;

        // 1. Xbox Live user authentication.
        let xbl_body = serde_json::json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={}", ms_token.access_token),
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        });
        let xbl: XboxAuthResponse =
            serde_json::from_str(&self.post_json(&self.endpoints.xbl, &xbl_body).await?)?;
        let mut uhs = xbl
            .display_claims
            .xui
            .iter()
            .find_map(|claim| claim.uhs.clone())
            .ok_or_else(|| AuthError::Api {
                error: "invalid_response".to_string(),
                description: "Xbox Live response has no user hash".to_string(),
            })?;
        let mut xuid = xbl
            .display_claims
            .xui
            .iter()
            .find_map(|claim| claim.xid.clone())
            .unwrap_or_default();

        // 2. Xbox Live XSTS authorization.
        let xsts_body = serde_json::json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [xbl.token],
            },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT",
        });
        let xsts: XboxAuthResponse =
            serde_json::from_str(&self.post_json(&self.endpoints.xsts, &xsts_body).await?)?;
        if xsts.token.is_empty() {
            return Err(AuthError::Api {
                error: "invalid_response".to_string(),
                description: "XSTS response has no token".to_string(),
            });
        }
        if let Some(claim) = xsts.display_claims.xui.first() {
            if let Some(value) = &claim.uhs {
                uhs = value.clone();
            }
            if let Some(value) = &claim.xid {
                if !value.is_empty() {
                    xuid = value.clone();
                }
            }
        }

        // 3. Exchange for a Minecraft services access token.
        let login_body = serde_json::json!({
            "identityToken": format!("XBL3.0 x={uhs};{}", xsts.token),
        });
        let mc_login: MinecraftLoginResponse = serde_json::from_str(
            &self
                .post_json(&self.endpoints.mc_login, &login_body)
                .await?,
        )?;
        if mc_login.access_token.is_empty() {
            return Err(AuthError::Api {
                error: "invalid_response".to_string(),
                description: "Minecraft login response has no access_token".to_string(),
            });
        }

        // 4. Verify ownership.
        let entitlements_response = self
            .client
            .get(&self.endpoints.mc_entitlements)
            .bearer_auth(&mc_login.access_token)
            .send()
            .await?;
        let status = entitlements_response.status();
        let body = entitlements_response.text().await?;
        if !status.is_success() {
            return Err(parse_api_error(status, &body));
        }
        let entitlements: EntitlementsResponse = serde_json::from_str(&body)?;
        let owns_minecraft = entitlements
            .items
            .iter()
            .any(|item| matches!(item.name.as_str(), "game_minecraft" | "product_minecraft"));
        if !owns_minecraft {
            return Err(AuthError::NoOwnership);
        }

        // 5. Fetch the Minecraft profile (uuid + username).
        let profile_response = self
            .client
            .get(&self.endpoints.mc_profile)
            .bearer_auth(&mc_login.access_token)
            .send()
            .await?;
        let status = profile_response.status();
        let body = profile_response.text().await?;
        if status == StatusCode::NOT_FOUND {
            return Err(AuthError::NoOwnership);
        }
        if !status.is_success() {
            return Err(parse_api_error(status, &body));
        }
        let profile: MinecraftProfile = serde_json::from_str(&body)?;

        let expires_in = if mc_login.expires_in > 0 {
            mc_login.expires_in
        } else {
            ms_expires_in
        };
        let max_secs = 10 * 365 * 24 * 60 * 60;
        let secs = i64::try_from(expires_in.min(max_secs)).unwrap_or(0);
        Ok(Account {
            uuid: profile.id,
            username: profile.name,
            access_token: mc_login.access_token,
            refresh_token,
            xuid,
            expires_at: Utc::now() + ChronoDuration::seconds(secs),
            token_source,
        })
    }

    async fn post_json(&self, url: &str, body: &serde_json::Value) -> Result<String> {
        let response = self.client.post(url).json(body).send().await?;
        let status = response.status();
        let text = response.text().await?;
        if !status.is_success() {
            return Err(parse_api_error(status, &text));
        }
        Ok(text)
    }

    fn persist_account(&self, account: &Account, activate: bool) -> Result<()> {
        let mut store = self.store.load()?;
        match store
            .accounts
            .iter_mut()
            .find(|existing| existing.uuid == account.uuid)
        {
            Some(existing) => *existing = account.clone(),
            None => store.accounts.push(account.clone()),
        }
        if activate {
            store.active = Some(account.uuid.clone());
        }
        self.store.save(&store)
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        Ok(self.store.load()?.accounts)
    }

    pub fn active(&self) -> Result<Option<Account>> {
        let store = self.store.load()?;
        let active = store.active.as_deref();
        Ok(store
            .accounts
            .into_iter()
            .find(|a| Some(a.uuid.as_str()) == active))
    }

    pub fn set_active(&self, uuid: &str) -> Result<()> {
        let mut store = self.store.load()?;
        if !store.accounts.iter().any(|a| a.uuid == uuid) {
            return Err(AuthError::AccountNotFound(uuid.to_string()));
        }
        store.active = Some(uuid.to_string());
        self.store.save(&store)
    }

    pub fn remove_account(&self, uuid: &str) -> Result<()> {
        let mut store = self.store.load()?;
        let before = store.accounts.len();
        store.accounts.retain(|a| a.uuid != uuid);
        if store.accounts.len() == before {
            return Err(AuthError::AccountNotFound(uuid.to_string()));
        }
        if store.active.as_deref() == Some(uuid) {
            store.active = store.accounts.first().map(|a| a.uuid.clone());
        }
        self.store.save(&store)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "rosty-auth-{label}-{}-{}",
                std::process::id(),
                TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn sample_account(uuid: &str) -> Account {
        Account {
            uuid: uuid.to_string(),
            username: "Player".to_string(),
            access_token: "super-secret-access-token".to_string(),
            refresh_token: "super-secret-refresh-token".to_string(),
            xuid: "2535400000000000".to_string(),
            expires_at: Utc::now() + ChronoDuration::hours(1),
            token_source: TokenSource::Azure,
        }
    }

    fn sample_store() -> AccountStore {
        let account = sample_account("0123456789abcdef0123456789abcdef");
        AccountStore {
            active: Some(account.uuid.clone()),
            accounts: vec![account],
        }
    }

    #[test]
    fn machine_store_roundtrip_and_encrypts_tokens() {
        let dir = TempDir::new("machine");
        let path = dir.path.join("accounts.enc");
        let store = FileTokenStore::new(path.clone());

        let empty = store.load().unwrap();
        assert!(empty.accounts.is_empty());
        assert!(empty.active.is_none());

        let payload = sample_store();
        store.save(&payload).unwrap();

        let loaded = store.load().unwrap();
        assert_eq!(loaded.active, payload.active);
        assert_eq!(loaded.accounts.len(), 1);
        let account = &loaded.accounts[0];
        assert_eq!(account.uuid, payload.accounts[0].uuid);
        assert_eq!(account.username, payload.accounts[0].username);
        assert_eq!(account.access_token, payload.accounts[0].access_token);
        assert_eq!(account.refresh_token, payload.accounts[0].refresh_token);
        assert_eq!(account.xuid, payload.accounts[0].xuid);

        // A fresh instance with the same path reuses the machine key.
        let reopened = FileTokenStore::new(path.clone());
        assert_eq!(
            reopened.load().unwrap().accounts[0].access_token,
            payload.accounts[0].access_token
        );

        // Tokens must not appear in plaintext on disk.
        let raw = fs::read(&path).unwrap();
        assert!(
            !raw.windows(b"super-secret".len())
                .any(|w| w == b"super-secret")
        );
        assert!(raw.starts_with(STORE_MAGIC));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let key_path = dir.path.join(MACHINE_KEY_FILE);
            let key_mode = fs::metadata(&key_path).unwrap().permissions().mode() & 0o777;
            let data_mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(key_mode, 0o600);
            assert_eq!(data_mode, 0o600);
        }
    }

    #[test]
    fn passphrase_store_roundtrip_rejects_wrong_passphrase() {
        let dir = TempDir::new("passphrase");
        let path = dir.path.join("accounts.enc");
        let payload = sample_store();

        let store =
            FileTokenStore::with_passphrase(path.clone(), "correct horse battery staple").unwrap();
        store.save(&payload).unwrap();

        let loaded = store.load().unwrap();
        assert_eq!(
            loaded.accounts[0].access_token,
            payload.accounts[0].access_token
        );

        let raw = fs::read(&path).unwrap();
        assert!(
            !raw.windows(b"super-secret".len())
                .any(|w| w == b"super-secret")
        );
        assert!(PBKDF2_ITERATIONS >= 600_000);
        assert_eq!(raw[STORE_MAGIC.len()], STORE_VERSION);
        assert_eq!(raw[STORE_MAGIC.len() + 1], MODE_PASSPHRASE);
        let stored_iterations = u32::from_be_bytes([
            raw[STORE_MAGIC.len() + 2],
            raw[STORE_MAGIC.len() + 3],
            raw[STORE_MAGIC.len() + 4],
            raw[STORE_MAGIC.len() + 5],
        ]);
        assert_eq!(stored_iterations, PBKDF2_ITERATIONS);

        let wrong = FileTokenStore::with_passphrase(path.clone(), "wrong passphrase").unwrap();
        let err = wrong.load().unwrap_err();
        assert!(
            matches!(err, AuthError::Store(_)),
            "unexpected error: {err:?}"
        );

        let machine = FileTokenStore::new(path);
        assert!(matches!(machine.load().unwrap_err(), AuthError::Store(_)));
    }

    #[test]
    fn machine_store_missing_key_is_error() {
        let dir = TempDir::new("missingkey");
        let path = dir.path.join("accounts.enc");
        let store = FileTokenStore::new(path.clone());
        store.save(&sample_store()).unwrap();
        fs::remove_file(dir.path.join(MACHINE_KEY_FILE)).unwrap();
        assert!(matches!(store.load().unwrap_err(), AuthError::Store(_)));
    }

    #[test]
    fn debug_output_redacts_tokens() {
        let account = sample_account("0123456789abcdef0123456789abcdef");
        let debug = format!("{account:?}");
        assert!(!debug.contains("super-secret-access-token"), "{debug}");
        assert!(!debug.contains("super-secret-refresh-token"), "{debug}");
        assert!(debug.contains("Player"), "{debug}");
        assert!(debug.contains("<redacted>"), "{debug}");

        let store = sample_store();
        let debug = format!("{store:?}");
        assert!(!debug.contains("super-secret-access-token"), "{debug}");
        assert!(!debug.contains("super-secret-refresh-token"), "{debug}");
        assert!(debug.contains("<redacted>"), "{debug}");
    }

    #[test]
    fn legacy_v1_passphrase_store_still_loads() {
        let dir = TempDir::new("legacy");
        let path = dir.path.join("accounts.enc");
        let payload = sample_store();
        let plaintext = serde_json::to_vec(&payload).unwrap();
        let passphrase = b"legacy passphrase";
        let salt = [7u8; SALT_LEN];
        let header_len = STORE_MAGIC.len() + 2 + SALT_LEN;
        let mut header = Vec::with_capacity(header_len);
        header.extend_from_slice(STORE_MAGIC);
        header.push(STORE_VERSION_LEGACY);
        header.push(MODE_PASSPHRASE);
        header.extend_from_slice(&salt);
        let key =
            derive_passphrase_key(passphrase, &salt, LEGACY_PBKDF2_ITERATIONS).unwrap();
        let nonce_bytes = [9u8; aead::NONCE_LEN];
        let nonce = Nonce::assume_unique_for_key(nonce_bytes);
        let mut in_out = plaintext;
        key.seal_in_place_append_tag(nonce, Aad::from(&header), &mut in_out)
            .unwrap();
        let mut out = header;
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&in_out);
        fs::write(&path, out).unwrap();

        let store = FileTokenStore::with_passphrase(path, "legacy passphrase").unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded.accounts[0].access_token, "super-secret-access-token");
    }

    #[test]
    fn account_is_expired_boundaries() {
        let mut account = sample_account("0123456789abcdef0123456789abcdef");
        account.expires_at = Utc::now() - ChronoDuration::seconds(1);
        assert!(account.is_expired());

        account.expires_at = Utc::now() + ChronoDuration::seconds(60);
        assert!(!account.is_expired());

        account.expires_at = Utc.timestamp_opt(0, 0).unwrap();
        assert!(account.is_expired());
    }

    #[tokio::test]
    async fn begin_device_code_requires_client_id() {
        let dir = TempDir::new("clientid");
        let store = Arc::new(FileTokenStore::new(dir.path.join("accounts.enc")));
        let manager = AuthManager::new(Client::new(), store, Some(String::new()));
        let err = manager.begin_device_code().await.unwrap_err();
        assert!(matches!(err, AuthError::NoClientId));
    }

    #[tokio::test]
    async fn new_without_client_id_defaults_to_live_flow() {
        let dir = TempDir::new("live-default");
        let store = Arc::new(FileTokenStore::new(dir.path.join("accounts.enc")));
        let manager = AuthManager::new(Client::new(), store, Some(String::new()));
        assert!(!manager.device_code_available());
        let url = manager.begin_auth_code().await.unwrap();
        assert_eq!(
            url,
            "https://login.live.com/oauth20_authorize.srf?client_id=00000000402b5328&response_type=code&redirect_uri=https%3A%2F%2Flogin.live.com%2Foauth20_desktop.srf&scope=XboxLive.signin%20offline_access"
        );
    }

    #[test]
    fn account_without_token_source_defaults_to_azure() {
        let raw = r#"{
            "uuid": "0123456789abcdef0123456789abcdef",
            "username": "Player",
            "access_token": "a",
            "refresh_token": "r",
            "xuid": "1",
            "expires_at": "2030-01-01T00:00:00Z"
        }"#;
        let account: Account = serde_json::from_str(raw).unwrap();
        assert_eq!(account.token_source, TokenSource::Azure);
        let live: Account = serde_json::from_str(
            &raw.replace("\"xuid\"", "\"token_source\":\"live\",\"xuid\""),
        )
        .unwrap();
        assert_eq!(live.token_source, TokenSource::Live);
        let roundtrip: Account =
            serde_json::from_str(&serde_json::to_string(&live).unwrap()).unwrap();
        assert_eq!(roundtrip.token_source, TokenSource::Live);
    }
}
