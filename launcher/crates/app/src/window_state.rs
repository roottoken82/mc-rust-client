//! Manual window position/size persistence.
//!
//! eframe's built-in persistence feature is not enabled, so geometry is stored
//! as a small JSON file in the standard OS data directory and restored via
//! `ViewportBuilder` at startup. Writes are debounced to avoid resize jank.

use std::path::PathBuf;

use platform::{DataDirMode, Paths};
use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "window.json";
const DEFAULT_WIDTH: f32 = 1180.0;
const DEFAULT_HEIGHT: f32 = 760.0;

/// Persisted window geometry in logical points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            maximized: false,
        }
    }
}

impl WindowState {
    /// Clamp restored geometry to sane finite values without imposing a large
    /// minimum window size.
    pub fn sanitized(self) -> Option<Self> {
        if !self.width.is_finite() || !self.height.is_finite() {
            return None;
        }
        if self.width < 200.0 || self.height < 160.0 {
            return None;
        }
        if self.width > 8192.0 || self.height > 8192.0 {
            return None;
        }
        let x = self.x.filter(|v| v.is_finite() && v.abs() < 100_000.0);
        let y = self.y.filter(|v| v.is_finite() && v.abs() < 100_000.0);
        Some(Self {
            x,
            y,
            width: self.width,
            height: self.height,
            maximized: self.maximized,
        })
    }
}

fn state_path() -> Option<PathBuf> {
    Paths::resolve(DataDirMode::Standard, None)
        .map(|paths| paths.data_dir.join(FILE_NAME))
        .or_else(|_| {
            Paths::resolve(DataDirMode::Portable, None).map(|paths| paths.data_dir.join(FILE_NAME))
        })
        .ok()
}

/// Load saved window geometry, falling back when missing or invalid.
pub fn load() -> Option<WindowState> {
    let path = state_path()?;
    let data = std::fs::read_to_string(path).ok()?;
    let state: WindowState = serde_json::from_str(&data).ok()?;
    state.sanitized()
}

/// Persist window geometry atomically. Errors are non-fatal: persistence is a
/// convenience and must never interrupt the UI.
pub fn save(state: &WindowState) {
    let Some(path) = state_path() else {
        return;
    };
    let Some(parent) = path.parent() else {
        return;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let Ok(json) = serde_json::to_string_pretty(state) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_invalid_geometry() {
        let mut state = WindowState::default();
        assert!(state.sanitized().is_some());
        state.width = 120.0;
        assert!(state.sanitized().is_none());
        state.width = 800.0;
        state.x = Some(f32::NAN);
        let clean = state.sanitized().expect("valid size");
        assert_eq!(clean.x, None);
        state.height = f32::INFINITY;
        assert!(state.sanitized().is_none());
    }
}
