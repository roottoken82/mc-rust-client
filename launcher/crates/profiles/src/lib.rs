//! `profiles` — profile domain logic: CRUD rules, defaults, duplication,
//! locking, timestamp-aware sync ingestion, and import/export.

pub mod bundle;
pub mod defaults;
pub mod error;
pub mod manager;

pub use bundle::{export_string, export_to_file, import_from_file, import_string};
pub use defaults::{default_features, default_hotkeys, default_hud, default_payload};
pub use error::{ProfilesError, Result};
pub use manager::{ProfileManager, file_sync};
