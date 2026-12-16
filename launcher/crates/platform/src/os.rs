//! Minimal, dependency-free OS detection (no `directories` crate needed).

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Linux,
    Macos,
    Other,
}

impl Os {
    pub fn as_str(self) -> &'static str {
        match self {
            Os::Windows => "windows",
            Os::Linux => "linux",
            Os::Macos => "macos",
            Os::Other => "other",
        }
    }

    pub fn is_windows(self) -> bool {
        self == Os::Windows
    }

    /// Platform-appropriate java executable name.
    pub fn java_exe(self) -> &'static str {
        if self.is_windows() {
            "java.exe"
        } else {
            "java"
        }
    }
}

pub fn current_os() -> Os {
    match std::env::consts::OS {
        "windows" => Os::Windows,
        "linux" => Os::Linux,
        "macos" => Os::Macos,
        _ => Os::Other,
    }
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// The OS-standard data directory for the app (`<dir>/Vesper`), if determinable.
pub fn standard_data_dir() -> Option<PathBuf> {
    match current_os() {
        Os::Windows => std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("Vesper")),
        Os::Macos => {
            home_dir().map(|h| h.join("Library").join("Application Support").join("Vesper"))
        }
        _ => std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.join("Vesper"))
            .or_else(|| home_dir().map(|h| h.join(".local").join("share").join("Vesper"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_matches_compile_target() {
        // std::env::consts::OS is authoritative at compile time.
        let expect = match std::env::consts::OS {
            "windows" => Os::Windows,
            "linux" => Os::Linux,
            "macos" => Os::Macos,
            _ => Os::Other,
        };
        assert_eq!(current_os(), expect);
    }

    #[test]
    fn windows_uses_java_exe() {
        assert_eq!(Os::Windows.java_exe(), "java.exe");
        assert_eq!(Os::Linux.java_exe(), "java");
    }
}
