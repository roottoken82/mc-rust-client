//! Platform-appropriate process control. The launcher spawns the game
//! detached so it keeps running after the launcher exits.

use std::process::{Child, Command, Stdio};

use crate::error::{PlatformError, Result};

/// Spawn a command detached from the launcher:
/// * Unix — new process group (survives launcher exit, no SIGHUP from it);
/// * Windows — detached process + new process group (no inherited console).
pub fn spawn_detached(cmd: &mut Command) -> Result<Child> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    spawn(cmd)
}

/// Spawn without detachment (used for short-lived helpers).
pub fn spawn(cmd: &mut Command) -> Result<Child> {
    let name = redact_command(cmd);
    cmd.spawn()
        .map_err(|source| PlatformError::Spawn { cmd: name, source })
}

/// Render a command for error messages with token argument values redacted.
fn redact_command(cmd: &Command) -> String {
    let mut rendered = format!("{:?}", cmd.get_program());
    let mut redact_next = false;
    for arg in cmd.get_args() {
        let arg_text = arg.to_string_lossy();
        rendered.push(' ');
        if redact_next {
            rendered.push_str("<redacted>");
            redact_next = false;
        } else if matches!(arg_text.as_ref(), "--accessToken" | "--session") {
            rendered.push_str(&format!("{arg:?}"));
            redact_next = true;
        } else {
            rendered.push_str(&format!("{arg:?}"));
        }
    }
    rendered
}

/// Redirect a command's stdout/stderr to a log file (created/truncated).
pub fn redirect_to_log(cmd: &mut Command, log_path: &std::path::Path) -> Result<()> {
    let file = std::fs::File::create(log_path).map_err(|source| PlatformError::Io {
        path: log_path.display().to_string(),
        source,
    })?;
    cmd.stdout(Stdio::from(file.try_clone().map_err(|source| {
        PlatformError::Io {
            path: log_path.display().to_string(),
            source,
        }
    })?));
    cmd.stderr(Stdio::from(file));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_detached_runs_command() {
        let mut cmd = Command::new("true");
        let child = spawn_detached(&mut cmd).unwrap();
        let _ = child.wait_with_output();
    }

    #[test]
    fn spawn_error_redacts_token_arguments() {
        let mut cmd = Command::new("/nonexistent/vesper-java");
        cmd.arg("--accessToken")
            .arg("super-secret-access-token")
            .arg("--session")
            .arg("super-secret-session")
            .arg("--username")
            .arg("Steve");
        let err = spawn(&mut cmd).unwrap_err();
        let text = err.to_string();
        assert!(text.contains("/nonexistent/vesper-java"), "{text}");
        assert!(text.contains("--accessToken"), "{text}");
        assert!(text.contains("--session"), "{text}");
        assert!(text.contains("<redacted>"), "{text}");
        assert!(text.contains("Steve"), "{text}");
        assert!(!text.contains("super-secret-access-token"), "{text}");
        assert!(!text.contains("super-secret-session"), "{text}");
    }
}
