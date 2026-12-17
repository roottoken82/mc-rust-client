use app::{VesperApp, state::AppState, window_state};
use eframe::egui;
use tracing_subscriber::EnvFilter;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    let saved = window_state::load();
    let mut viewport = egui::ViewportBuilder::default().with_app_id("vesper-client");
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
        "Vesper Client",
        options,
        Box::new(move |cc| {
            let handle = runtime.handle().clone();
            let state = AppState::new(&handle, &cc.egui_ctx)?;
            Ok(Box::new(VesperApp::new(state, runtime, cc)))
        }),
    )?;
    Ok(())
}
