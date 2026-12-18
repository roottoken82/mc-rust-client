use app::{RostyApp, state::AppState, window_state};
use eframe::egui;
use std::path::{Path, PathBuf};
use tracing_subscriber::EnvFilter;

/// Load `.env` files (current working directory, then the executable's
/// directory and its ancestors) without pulling in a dependency. Variables
/// already present in the real environment take precedence over `.env`.
fn load_dotenv() {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join(".env"));
    }

    // Walk up from the executable so a `.env` at the repo root is found even
    // when the binary is run from `dist/` or `target/.../release/`.
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent().map(Path::to_path_buf);
        let mut depth = 0;
        while let Some(d) = dir {
            candidates.push(d.join(".env"));
            depth += 1;
            if depth >= 4 {
                break;
            }
            dir = d.parent().map(Path::to_path_buf);
        }
    }

    for path in candidates {
        if !path.is_file() {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let line = line.strip_prefix("export ").unwrap_or(line);
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let mut value = value.trim();
            if (value.starts_with('"') && value.ends_with('"') && value.len() >= 2)
                || (value.starts_with('\'') && value.ends_with('\'') && value.len() >= 2)
            {
                value = &value[1..value.len() - 1];
            }
            if key.is_empty() {
                continue;
            }
            // Real environment variables win over `.env`.
            if std::env::var_os(key).is_none() {
                // SAFETY: load_dotenv runs once at process start, before any
                // other threads are spawned, so concurrent env access cannot
                // race here.
                unsafe { std::env::set_var(key, value) };
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    load_dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    let saved = window_state::load();
    let mut viewport = egui::ViewportBuilder::default().with_app_id("rosty-client");
    match &saved {
        Some(state) => {
            viewport = viewport.with_inner_size([state.width, state.height]);
            if let (Some(x), Some(y)) = (state.x, state.y) {
                viewport = viewport.with_position(egui::pos2(x, y));
            }
            if state.maximized {
                viewport = viewport.with_maximized(true);
            }
        }
        None => {
            viewport = viewport.with_inner_size([1180.0, 760.0]);
        }
    }
    let options = eframe::NativeOptions {
        viewport,
        centered: saved.is_none(),
        ..Default::default()
    };

    eframe::run_native(
        "Rosty Client",
        options,
        Box::new(move |cc| {
            let handle = runtime.handle().clone();
            let state = AppState::new(&handle, &cc.egui_ctx)?;
            Ok(Box::new(RostyApp::new(state, runtime, cc)))
        }),
    )?;
    Ok(())
}
