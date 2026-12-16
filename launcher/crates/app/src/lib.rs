//! Vesper launcher GUI: egui/eframe application, design system, pages and
//! async launch flow wiring.

pub mod launch;
pub mod pages;
pub mod skin_render;
pub mod skins;
pub mod state;
pub mod theme;

use std::time::Duration;

use state::AppState;

/// eframe application shell owning the UI state and tokio runtime.
pub struct VesperApp {
    state: AppState,
    _runtime: tokio::runtime::Runtime,
    applied_theme: theme::Theme,
}

impl VesperApp {
    pub fn new(
        state: AppState,
        runtime: tokio::runtime::Runtime,
        cc: &eframe::CreationContext<'_>,
    ) -> Self {
        let applied_theme = state.theme;
        applied_theme.apply(&cc.egui_ctx);
        Self {
            state,
            _runtime: runtime,
            applied_theme,
        }
    }
}

impl eframe::App for VesperApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.state.poll_shared();
        self.state.refresh_ui_theme();
        if self.applied_theme != self.state.theme {
            self.state.theme.apply(ui.ctx());
            self.applied_theme = self.state.theme;
        }
        if self.state.has_active_work() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }

        let theme = self.state.theme;
        egui::Panel::left("vesper_sidebar")
            .resizable(false)
            .exact_size(220.0)
            .show_separator_line(false)
            .frame(theme.sidebar_frame())
            .show(ui, |ui| {
                pages::sidebar(ui, &mut self.state);
            });
        egui::CentralPanel::default()
            .frame(theme.page_frame())
            .show(ui, |ui| {
                pages::route(ui, &mut self.state);
            });
    }
}
