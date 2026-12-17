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

use egui::{Align, Layout, RichText, Ui};

use crate::state::{AppState, Page};
use crate::theme::Theme;
use crate::ui::anim;

/// Short glyph shown on compact sidebar navigation items.
fn page_glyph(page: Page) -> &'static str {
    match page {
        Page::Home => "Ho",
        Page::Skins => "Sk",
        Page::Profiles => "Pr",
        Page::Mods => "Mo",
        Page::Modpacks => "Mp",
        Page::Accounts => "Ac",
        Page::Downloads => "Dl",
        Page::Logs => "Lg",
        Page::Settings => "St",
    }
}

/// Render the left navigation sidebar. `width` is the animated panel width so
/// the sidebar can switch between the full label layout and compact icon mode.
pub fn sidebar(ui: &mut Ui, state: &mut AppState, width: f32, auto_collapsed: bool) {
    let theme = state.theme;
    let compact = width < 150.0;
    let animate_scroll = !state.prefs.reduce_motion;
    // Anchor the footer to the bottom first, then give the remaining height above
    // it to a scroll area so navigation and profile info never get clipped.
    ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
        if !compact {
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(format!("v{}", rosty_core::CLIENT_VERSION))
                        .size(11.0)
                        .color(theme.text_secondary),
                )
                .wrap(),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(format!("Data: {}", state.paths.data_dir.display()))
                        .size(10.0)
                        .color(theme.text_secondary)
                        .italics(),
                )
                .wrap(),
            );
            ui.add_space(8.0);
            theme.divider(ui);
            ui.add_space(8.0);
        }

        ui.allocate_ui_with_layout(ui.available_size(), Layout::top_down(Align::LEFT), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("rosty_sidebar_scroll")
                .auto_shrink([false, true])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .animated(animate_scroll)
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    let toggle_hint = if auto_collapsed {
                        "Sidebar is compact at narrow widths"
                    } else if state.sidebar_collapsed {
                        "Expand sidebar"
                    } else {
                        "Collapse sidebar"
                    };
                    if theme
                        .icon_button(
                            ui,
                            "☰",
                            toggle_hint,
                            auto_collapsed || !state.sidebar_collapsed,
                        )
                        .clicked()
                        && !auto_collapsed
                    {
                        state.sidebar_collapsed = !state.sidebar_collapsed;
                    }
                    if !compact {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("ROSTY")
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
                    } else {
                        ui.add_space(6.0);
                    }

                    for (page, label) in Page::ALL {
                        let active = state.active_page == *page;
                        let clicked = if compact {
                            theme
                                .icon_button(ui, page_glyph(*page), label, active)
                                .clicked()
                        } else {
                            theme.nav_item(ui, label, active).clicked()
                        };
                        if clicked {
                            state.active_page = *page;
                        }
                        ui.add_space(2.0);
                    }

                    if !compact {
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
                        ui.add(
                            egui::Label::new(
                                RichText::new(profile_name)
                                    .size(13.0)
                                    .strong()
                                    .color(theme.text),
                            )
                            .wrap(),
                        );

                        let account = state
                            .accounts
                            .iter()
                            .find(|a| Some(&a.uuid) == state.active_uuid.as_ref())
                            .map(|a| a.username.clone())
                            .unwrap_or_else(|| "Not signed in".to_string());
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Account")
                                .size(11.0)
                                .color(theme.text_secondary),
                        );
                        ui.add(
                            egui::Label::new(RichText::new(account).size(13.0).color(theme.text))
                                .wrap(),
                        );
                    }
                });
        });
    });
}

/// Render the active page with a quick fade/slide transition, centered and
/// capped to the large-layout max content width.
pub fn route(ui: &mut Ui, state: &mut AppState) {
    if state.rendered_page != Some(state.active_page) {
        state.rendered_page = Some(state.active_page);
        state.page_anim_generation = state.page_anim_generation.wrapping_add(1);
        state.page_anim_primed = false;
    }
    let progress = if state.prefs.reduce_motion {
        1.0
    } else {
        let ctx = ui.ctx().clone();
        let id = egui::Id::unique(("rosty_page_anim", state.page_anim_generation));
        if !state.page_anim_primed {
            let _ = ctx.animate_bool_with_time_and_easing(id, false, 0.0, anim::ease_out_cubic);
            state.page_anim_primed = true;
        }
        anim::animate_bool(&ctx, id, true, anim::QUICK_TIME)
    };
    let available_width = ui.available_width();
    let available_height = ui.available_height();
    let content_width = available_width.min(crate::ui::MAX_CONTENT_WIDTH);
    let pad = ((available_width - content_width) * 0.5).max(0.0);
    if pad > 0.5 {
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.allocate_ui_with_layout(
                egui::vec2(content_width, available_height),
                Layout::top_down(Align::LEFT),
                |ui| {
                    page_body(ui, state, progress);
                },
            );
        });
    } else {
        page_body(ui, state, progress);
    }
}

fn page_body(ui: &mut Ui, state: &mut AppState, progress: f32) {
    let animate_scroll = !state.prefs.reduce_motion;
    ui.scope(|ui| {
        ui.multiply_opacity(progress.clamp(0.04, 1.0));
        if progress < 0.999 {
            ui.add_space((1.0 - progress) * 14.0);
        }
        if state.active_page == Page::Logs {
            logs::show(ui, state);
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt(("rosty_page_scroll", state.page_anim_generation))
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .animated(animate_scroll)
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
    });
}

/// Page title + optional subtitle, followed by spacing.
pub fn page_header(ui: &mut Ui, theme: &Theme, title: &str, subtitle: Option<&str>) {
    ui.label(RichText::new(title).size(26.0).strong().color(theme.text));
    if let Some(subtitle) = subtitle {
        ui.add(
            egui::Label::new(
                RichText::new(subtitle)
                    .size(13.0)
                    .color(theme.text_secondary),
            )
            .wrap(),
        );
    }
    ui.add_space(12.0);
}

/// Muted informational line.
pub fn muted(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).size(12.0).color(theme.text_secondary)).wrap());
}

/// Central empty-state card.
pub fn empty_card(ui: &mut Ui, theme: &Theme, title: &str, detail: &str) {
    theme.hover_card(ui, |ui| {
        ui.add(egui::Label::new(RichText::new(title).size(16.0).strong().color(theme.text)).wrap());
        ui.add(
            egui::Label::new(RichText::new(detail).size(13.0).color(theme.text_secondary)).wrap(),
        );
    });
}

/// Standard error line.
pub fn error_line(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).size(13.0).color(theme.error)).wrap());
}
