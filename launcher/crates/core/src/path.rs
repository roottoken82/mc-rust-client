//! Relative-path normalization shared by archive extraction and library
//! resolution.

use std::path::PathBuf;

/// Normalize a relative archive/library path, rejecting empty paths, NUL
/// bytes, absolute paths, drive/UNC prefixes and parent traversal. Backslashes
/// are treated as separators.
pub fn normalize_relative_path(name: &str) -> Option<PathBuf> {
    normalize_relative_path_checked(name, |_| true)
}

/// Like [`normalize_relative_path`], additionally requiring every non-empty
/// component to be accepted by `component_ok`.
pub fn normalize_relative_path_checked(
    name: &str,
    mut component_ok: impl FnMut(&str) -> bool,
) -> Option<PathBuf> {
    if name.is_empty() || name.contains('\0') {
        return None;
    }
    let normalized = name.replace('\\', "/");
    if normalized.starts_with('/') || normalized.contains(':') {
        return None;
    }
    let mut out = PathBuf::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || !component_ok(part) {
            return None;
        }
        out.push(part);
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}
