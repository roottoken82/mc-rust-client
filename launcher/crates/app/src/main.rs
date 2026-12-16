use app::{VesperApp, state::AppState};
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

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([900.0, 600.0]),
        centered: true,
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
