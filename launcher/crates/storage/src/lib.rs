//! `storage` — SQLite persistence layer (schema, migrations, typed stores).
//! Domain rules live in `profiles`; this crate owns the SQL.

pub mod db;
pub mod error;
pub mod migrate;
pub mod profiles;
pub mod settings;

pub use db::Database;
pub use error::{Result, StorageError};
pub use profiles::ProfileStore;
pub use settings::SettingsStore;
