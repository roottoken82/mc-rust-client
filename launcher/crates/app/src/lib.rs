//! Rosty launcher GUI: egui/eframe application, design system, pages and
//! async launch flow wiring.

pub mod launch;
pub mod pages;
pub mod skin_render;
pub mod skins;
pub mod state;
pub mod theme;
pub mod theme_assets;
pub mod ui;
pub mod window_state;

use std::time::{Duration, Instant};

use state::{AppState, Page};

/// eframe application shell owning the UI state and tokio runtime.
pub struct RostyApp {
    state: AppState,
    _runtime: tokio::runtime::Runtime,
    applied_theme: theme::Theme,
    applied_reduced: Option<bool>,
    background_cache: theme_assets::BackgroundCache,
    window_geometry: window_state::WindowState,
    window_dirty: bool,
    window_changed_at: Instant,
}

impl RostyApp {
    pub fn new(
        state: AppState,
        runtime: tokio::runtime::Runtime,
        cc: &eframe::CreationContext<'_>,
    ) -> Self {
        let applied_theme = state.theme;
        let reduced = state.prefs.reduce_motion;
        applied_theme.apply(&cc.egui_ctx);
        ui::anim::apply_motion(&cc.egui_ctx, reduced);
        Self {
            state,
            _runtime: runtime,
            applied_theme,
            applied_reduced: Some(reduced),
            background_cache: theme_assets::BackgroundCache::default(),
            window_geometry: window_state::load().unwrap_or_default(),
            window_dirty: false,
            window_changed_at: Instant::now(),
        }
    }
}

impl eframe::App for RostyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.observe_window(ui.ctx());
        self.state.poll_shared();
        self.state.refresh_ui_theme();
        if self.applied_theme != self.state.theme {
            self.state.theme.apply(ui.ctx());
            self.applied_theme = self.state.theme;
        }
        let reduced = self.state.prefs.reduce_motion;
        if self.applied_reduced != Some(reduced) {
            ui::anim::apply_motion(ui.ctx(), reduced);
            self.applied_reduced = Some(reduced);
        }
        ui::anim::apply_scroll_input(ui.ctx());
        if self.state.has_active_work() || !self.state.toasts.is_empty() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }

        let theme = self.state.theme;
        let auto_collapsed = ui::layout_tier(ui.ctx()) == ui::LayoutTier::Compact;
        let sidebar_target = if auto_collapsed || self.state.sidebar_collapsed {
            76.0
        } else {
            220.0
        };
        let sidebar_width = if self.state.prefs.reduce_motion {
            sidebar_target
        } else {
            ui::anim::animate_value(
                ui.ctx(),
                egui::Id::unique("rosty_sidebar_width"),
                sidebar_target,
                ui::anim::SIDEBAR_TIME,
            )
        };
        egui::Panel::left("rosty_sidebar")
            .resizable(false)
            .exact_size(sidebar_width)
            .show_separator_line(false)
            .frame(theme.sidebar_frame())
            .show(ui, |ui| {
                theme.paint_sidebar_background(ui);
                pages::sidebar(ui, &mut self.state, sidebar_width, auto_collapsed);
            });
        let state = &mut self.state;
        let background_cache = &mut self.background_cache;
        egui::CentralPanel::default()
            .frame(theme.page_frame())
            .show(ui, |ui| {
                let panel_rect = ui.max_rect().expand(f32::from(theme::PAGE_MARGIN));
                if state.active_page == Page::Home {
                    theme.paint_background(ui, panel_rect);
                    theme_assets::paint_home_background(
                        ui.ctx(),
                        background_cache,
                        &theme,
                        ui.painter(),
                        panel_rect,
                    );
                    theme.paint_home_background_overlay(ui.painter(), panel_rect);
                } else {
                    theme.paint_background(ui, ui.max_rect());
                }
                pages::route(ui, state);
            });
        ui::toast::show(ui.ctx(), &mut self.state);
    }
}

impl RostyApp {
    fn observe_window(&mut self, ctx: &egui::Context) {
        let (outer, inner, maximized, minimized) = ctx.input(|i| {
            let viewport = i.viewport();
            (
                viewport.outer_rect,
                viewport.inner_rect,
                viewport.maximized,
                viewport.minimized,
            )
        });
        let mut changed = false;
        if maximized == Some(true) {
            if !self.window_geometry.maximized {
                self.window_geometry.maximized = true;
                changed = true;
            }
        } else if minimized != Some(true)
            && let Some(inner) = inner
            && let Some(state) = (window_state::WindowState {
                x: outer.map(|rect| rect.min.x),
                y: outer.map(|rect| rect.min.y),
                width: inner.width(),
                height: inner.height(),
                maximized: false,
            })
            .sanitized()
            && (self.window_geometry.maximized
                || (self.window_geometry.x != state.x && state.x.is_some())
                || (self.window_geometry.y != state.y && state.y.is_some())
                || (self.window_geometry.width - state.width).abs() > 0.5
                || (self.window_geometry.height - state.height).abs() > 0.5)
        {
            self.window_geometry = window_state::WindowState {
                x: state.x.or(self.window_geometry.x),
                y: state.y.or(self.window_geometry.y),
                ..state
            };
            changed = true;
        }
        if changed {
            self.window_dirty = true;
            self.window_changed_at = Instant::now();
        }
        if self.window_dirty && self.window_changed_at.elapsed() >= Duration::from_millis(400) {
            window_state::save(&self.window_geometry);
            self.window_dirty = false;
        }
    }
}

impl Drop for RostyApp {
    fn drop(&mut self) {
        if self.window_dirty {
            window_state::save(&self.window_geometry);
        }
    }
}
