//! Page routing, sidebar navigation, status banner and shared page helpers.

pub mod accounts;
pub mod downloads;
pub mod home;
pub mod logs;
pub mod modpacks;
pub mod mods;
pub mod profiles;
pub mod settings;
pub mod skins;

use egui::{Align, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Ui};

use crate::state::{AppState, BannerKind, Page};
use crate::theme::{Theme, mix};

/// Render the left navigation sidebar.
pub fn sidebar(ui: &mut Ui, state: &mut AppState) {
    let theme = state.theme;
    // Anchor the footer to the bottom first, then give the remaining height above
    // it to a scroll area so navigation and profile info never get clipped.
    ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!("v{}", vesper_core::CLIENT_VERSION))
                .size(11.0)
                .color(theme.text_secondary),
        );
        ui.label(
            RichText::new(format!("Data: {}", state.paths.data_dir.display()))
                .size(10.0)
                .color(theme.text_secondary)
                .italics(),
        );
        ui.add_space(8.0);
        theme.divider(ui);
        ui.add_space(8.0);

        ui.allocate_ui_with_layout(
            ui.available_size(),
            Layout::top_down(Align::LEFT),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("vesper_sidebar_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("VESPER")
                                .size(24.0)
                                .strong()
                                .color(theme.text),
                        );
                        theme.logo_accent(ui, 56.0);
                        ui.label(
                            RichText::new("Minecraft Launcher")
                                .size(11.0)
                                .color(theme.text_secondary),
                        );
                        ui.add_space(20.0);

                        for (page, label) in Page::ALL {
                            let active = state.active_page == *page;
                            if theme.nav_item(ui, label, active).clicked() {
                                state.active_page = *page;
                            }
                            ui.add_space(2.0);
                        }

                        ui.add_space(16.0);
                        theme.divider(ui);
                        ui.add_space(12.0);

                        let profile_name = state
                            .selected_profile()
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| "No profile selected".to_string());
                        ui.label(
                            RichText::new("Active profile")
                                .size(11.0)
                                .color(theme.text_secondary),
                        );
                        ui.label(
                            RichText::new(profile_name)
                                .size(13.0)
                                .strong()
                                .color(theme.text),
                        );

                        let account = state
                            .accounts
                            .iter()
                            .find(|a| Some(&a.uuid) == state.active_uuid.as_ref())
                            .map(|a| a.username.clone())
                            .unwrap_or_else(|| "Not signed in".to_string());
                        ui.add_space(6.0);
                        ui.label(RichText::new("Account").size(11.0).color(theme.text_secondary));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(account).size(13.0).color(theme.text));
                        });
                    });
            },
        );
    });
}

/// Render the active page and the dismissible status banner above it.
pub fn route(ui: &mut Ui, state: &mut AppState) {
    status_banner(ui, state);
    if state.active_page == Page::Logs {
        logs::show(ui, state);
        return;
    }
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| match state.active_page {
            Page::Home => home::show(ui, state),
            Page::Skins => skins::show(ui, state),
            Page::Profiles => profiles::show(ui, state),
            Page::Mods => mods::show(ui, state),
            Page::Modpacks => modpacks::show(ui, state),
            Page::Accounts => accounts::show(ui, state),
            Page::Downloads => downloads::show(ui, state),
            Page::Logs => {}
            Page::Settings => settings::show(ui, state),
        });
}

fn status_banner(ui: &mut Ui, state: &mut AppState) {
    let Some(banner) = state.banner.clone() else {
        return;
    };
    let theme: Theme = state.theme;
    let accent = match banner.kind {
        BannerKind::Info => theme.text_secondary,
        BannerKind::Success => theme.success,
        BannerKind::Downloading => theme.accent_start,
        BannerKind::Running => theme.accent_end,
        BannerKind::Failed => theme.error,
    };
    let mut dismiss = false;
    Frame::new()
        .fill(theme.soft(accent, 0.12))
        .stroke(Stroke::new(1.0, mix(theme.card_bg, accent, 0.55)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&banner.title)
                            .size(14.0)
                            .strong()
                            .color(theme.text),
                    );
                    if let Some(detail) = &banner.detail
                        && !detail.is_empty()
                    {
                        ui.label(RichText::new(detail).size(12.0).color(theme.text_secondary));
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme.button(ui, "Dismiss", false, true).clicked() {
                        dismiss = true;
                    }
                });
            });
        });
    ui.add_space(12.0);
    if dismiss {
        state.dismiss_banner();
    }
}

/// Page title + optional subtitle, followed by spacing.
pub fn page_header(ui: &mut Ui, theme: &Theme, title: &str, subtitle: Option<&str>) {
    ui.label(RichText::new(title).size(26.0).strong().color(theme.text));
    if let Some(subtitle) = subtitle {
        ui.label(RichText::new(subtitle).size(13.0).color(theme.text_secondary));
    }
    ui.add_space(12.0);
}

/// Muted informational line.
pub fn muted(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(theme.text_secondary));
}

/// Central empty-state card.
pub fn empty_card(ui: &mut Ui, theme: &Theme, title: &str, detail: &str) {
    theme.card().show(ui, |ui| {
        ui.label(RichText::new(title).size(16.0).strong().color(theme.text));
        ui.label(RichText::new(detail).size(13.0).color(theme.text_secondary));
    });
}

/// Standard error line.
pub fn error_line(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(RichText::new(text).size(13.0).color(theme.error));
}
