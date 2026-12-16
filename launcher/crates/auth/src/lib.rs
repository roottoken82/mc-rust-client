//! `auth` — Microsoft/Minecraft authentication via the device-code flow, with
//! token refresh and encrypted at-rest token storage.
//!
//! CONTRACT: public surface used by the app. Tokens are never logged; the
//! store encrypts with a machine key or an optional passphrase.

use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub type Result<T, E = AuthError> = std::result::Result<T, E>;

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("request failed: {0}")]
    Request(#[from] reqwest::Error),
    #[error("Microsoft/Minecraft API returned error `{error}`: {description}")]
    Api {
        error: String,
        description: String,
    },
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
    #[error("Microsoft client id is not configured (set VESPER_MS_CLIENT_ID)")]
    NoClientId,
}

/// A completed login for one Minecraft account.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    /// Minecraft UUID (no dashes).
    pub uuid: String,
    pub username: String,
    /// Microsoft access token (short-lived; refreshable).
    pub access_token: String,
    pub refresh_token: String,
    pub xuid: String,
    pub expires_at: DateTime<Utc>,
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
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountStore {
    pub accounts: Vec<Account>,
    pub active: Option<String>,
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
}

impl FileTokenStore {
    /// Machine-keyed store (creates/uses a 0600 key file next to the data dir).
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Passphrase-keyed store (optional portable-mode encryption).
    pub fn with_passphrase(path: PathBuf, _passphrase: &str) -> Result<Self> {
        // IMPLEMENT(agent: auth) — derive a key from the passphrase (e.g. Argon2).
        Ok(Self { path })
    }
}

impl TokenStore for FileTokenStore {
    fn load(&self) -> Result<AccountStore> {
        // IMPLEMENT(agent: auth)
        let _ = &self.path;
        unimplemented!("FileTokenStore::load")
    }
    fn save(&self, store: &AccountStore) -> Result<()> {
        // IMPLEMENT(agent: auth)
        let _ = (store, &self.path);
        unimplemented!("FileTokenStore::save")
    }
}

/// The Microsoft OAuth entry point.
pub struct AuthManager {
    client: Client,
    store: Arc<dyn TokenStore>,
    client_id: String,
}

impl AuthManager {
    /// `client_id` is the Azure AD app registration (public client) the
    /// operator owns. Pass `None` to read `VESPER_MS_CLIENT_ID`.
    pub fn new(client: Client, store: Arc<dyn TokenStore>, client_id: Option<String>) -> Self {
        let client_id = client_id.or_else(|| std::env::var("VESPER_MS_CLIENT_ID").ok()).unwrap_or_default();
        Self { client, store, client_id }
    }

    /// Begin the device-code flow; returns the code the user enters at
    /// `verification_uri`.
    pub async fn begin_device_code(&self) -> Result<DeviceCodeResponse> {
        // IMPLEMENT(agent: auth)
        unimplemented!("begin_device_code")
    }

    /// One poll of the token endpoint for a pending device code.
    pub async fn poll(&self, device: &DeviceCodeResponse) -> Result<PollResult> {
        // IMPLEMENT(agent: auth)
        let _ = device;
        unimplemented!("poll")
    }

    /// Poll until done/expired/declined, invoking `on_pending` between ticks.
    pub async fn complete(&self, device: &DeviceCodeResponse, mut on_pending: impl FnMut()) -> Result<Account> {
        // IMPLEMENT(agent: auth)
        let _ = (device, &mut on_pending);
        unimplemented!("complete")
    }

    /// Refresh an account's access token in place and persist it.
    pub async fn refresh(&self, account: &Account) -> Result<Account> {
        // IMPLEMENT(agent: auth)
        let _ = account;
        unimplemented!("refresh")
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        Ok(self.store.load()?.accounts)
    }

    pub fn active(&self) -> Result<Option<Account>> {
        let store = self.store.load()?;
        let active = store.active.as_deref();
        Ok(store.accounts.into_iter().find(|a| Some(a.uuid.as_str()) == active))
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
