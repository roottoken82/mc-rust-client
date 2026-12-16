//! `platform` — OS detection, data-directory layout, and detached process
//! control. No absolute paths are hardcoded; all portable data is rooted at a
//! configurable directory.

pub mod error;
pub mod os;
pub mod paths;
pub mod process;

pub use error::{PlatformError, Result};
pub use os::{Os, current_os};
pub use paths::{DataDirMode, Paths};
pub use process::{redirect_to_log, spawn, spawn_detached};
