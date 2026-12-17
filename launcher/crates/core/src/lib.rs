//! `core` — shared domain types, the versioned Rust⇄Java sync contract, and
//! the unified error type. Everything depends on this crate; it depends on no
//! sibling crate.

pub mod error;
pub mod ids;
pub mod model;
pub mod sync;
pub mod theme;

pub use error::{CoreError, Result};
pub use ids::*;
pub use model::*;
pub use sync::*;
pub use theme::{Theme, ThemeColors, builtin, builtin_themes, classic};

/// Canonical client identity shared across launcher and mods.
pub const CLIENT_NAME: &str = "Rosty Client";
/// Stable client version reported in the sync payload and user agent.
pub const CLIENT_VERSION: &str = env!("CARGO_PKG_VERSION");
