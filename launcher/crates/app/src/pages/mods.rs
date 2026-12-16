//! Mods page: Modrinth search, results grid, install into the selected
//! profile and installed-mod list.

use egui::{Align, Layout, RichText, ScrollArea, Ui};

use crate::pages::{error_line, muted, page_header};
use crate::state::{AppCommand, AppState};

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let theme = state.theme;
    page_header(
        ui,
        &theme,
        "Mods",
        Some("Search Modrinth and install compatible mods into the selected profile."),
    );

    let selected = state.selected_profile_clone();
    match &selected {
        Some(profile) => {
            theme.card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Target: {}", profile.name))
                            .strong()
                            .color(theme.text),
                    );
                    theme.badge(ui, &profile.game_version, theme.accent_end);
                    theme.badge(ui, &profile.loader_label(), theme.accent_end);
                    if profile.locked {
                        theme.badge(ui, "Locked", theme.accent_start);
                    }
                });
                if !profile.loader.kind.supports_in_game_features() {
                    error_line(
                        ui,
                        &theme,
                        "This profile uses Vanilla. Edit its loader to Fabric, Forge, NeoForge or Quilt before installing mods.",
                    );
                }
            });
            ui.add_space(12.0);
        }
        None => {
            error_line(
                ui,
                &theme,
                "Select a profile on the Profiles page to install mods.",
            );
            ui.add_space(12.0);
        }
    }

    // ----- search ------------------------------------------------------------
    theme.card().show(ui, |ui| {
        theme.section_heading(ui, "Search Modrinth");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut state.mods_query)
                    .desired_width(360.0)
                    .hint_text("Search mods, e.g. sodium"),
            );
            let submit = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let enabled = !state.mod_loading && !state.mods_query.trim().is_empty();
            if theme.button(ui, "Search", true, enabled).clicked() || (submit && enabled) {
                let query = state.mods_query.trim().to_string();
                state.send(AppCommand::SearchMods { query });
            }
            if state.mod_loading {
                ui.spinner();
                muted(ui, &theme, "Querying Modrinth…");
            }
        });
        if let Some(error) = &state.mod_error {
            ui.add_space(6.0);
            error_line(ui, &theme, error);
        }
        if let Some(message) = &state.mod_message {
            ui.add_space(6.0);
            ui.label(RichText::new(message).size(13.0).color(theme.accent_end));
        }
    });

    ui.add_space(12.0);

    // ----- results -----------------------------------------------------------
    let results = state.mod_results.clone();
    if !results.is_empty() {
        theme.card().show(ui, |ui| {
            ui.label(
                RichText::new(format!("Results ({})", results.len()))
                    .size(16.0)
                    .strong()
                    .color(theme.text),
            );
            ui.add_space(4.0);
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(360.0)
                .show(ui, |ui| {
                    for result in &results {
                        let importing_this = state.mod_install_busy
                            && state.mod_install_slug.as_deref() == Some(result.slug.as_str());
                        let installable = selected.as_ref().is_some_and(|p| {
                            p.loader.kind.supports_in_game_features() && !p.locked
                        });
                        egui::Frame::new()
                            .fill(theme.card_bg)
                            .stroke(egui::Stroke::new(1.0, theme.border()))
                            .corner_radius(egui::CornerRadius::same(8))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(&result.title)
                                                    .size(15.0)
                                                    .strong()
                                                    .color(theme.text),
                                            );
                                            muted(ui, &theme, &format!("/ {}", result.slug));
                                            if !result.project_type.is_empty() {
                                                theme.badge(ui, &result.project_type, theme.accent_end);
                                            }
                                            if !result.categories.is_empty() {
                                                theme.badge(
                                                    ui,
                                                    &result.categories.join(", "),
                                                    theme.accent_start,
                                                );
                                            }
                                        });
                                        if !result.description.is_empty() {
                                            ui.label(
                                                RichText::new(&result.description)
                                                    .size(13.0)
                                                    .color(theme.text_secondary),
                                            );
                                        }
                                        muted(
                                            ui,
                                            &theme,
                                            &format!("{} downloads", result.downloads),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if importing_this {
                                            ui.spinner();
                                        }
                                        let label = if importing_this {
                                            "Installing…"
                                        } else {
                                            "Install"
                                        };
                                        if theme
                                            .button(
                                                ui,
                                                label,
                                                true,
                                                installable && !state.mod_install_busy,
                                            )
                                            .clicked()
                                            && let Some(profile) = &selected
                                        {
                                            state.send(AppCommand::InstallMod {
                                                profile_id: profile.id,
                                                slug: result.slug.clone(),
                                            });
                                        }
                                    });
                                });
                            });
                        ui.add_space(6.0);
                    }
                });
        });
        ui.add_space(12.0);
    } else if !state.mod_loading && state.mod_error.is_none() {
        theme.card().show(ui, |ui| {
            muted(
                ui,
                &theme,
                "No search results yet — enter a query above to browse Modrinth.",
            );
        });
        ui.add_space(12.0);
    }

    // ----- installed mods ----------------------------------------------------
    if let Some(profile) = selected {
        let locked = profile.locked;
        theme.card().show(ui, |ui| {
            theme.section_heading(ui, &format!("Installed mods ({})", profile.mods.len()));
            ui.add_space(6.0);
            if profile.mods.is_empty() {
                muted(ui, &theme, "No mods are recorded for this profile yet.");
            } else {
                ui.add_enabled_ui(!locked, |ui| {
                    let mods = profile.mods.clone();
                    for entry in &mods {
                        let mut enabled = entry.enabled;
                        ui.horizontal(|ui| {
                            let changed = ui.checkbox(&mut enabled, "").changed();
                            ui.label(
                                RichText::new(&entry.name)
                                    .size(14.0)
                                    .strong()
                                    .color(theme.text),
                            );
                            muted(
                                ui,
                                &theme,
                                &format!("{} · {}", entry.file_name, source_label(entry)),
                            );
                            if changed {
                                match state.toggle_mod_enabled(&entry.id, enabled) {
                                    Ok(()) => {
                                        state.notify_success(
                                            "Mod updated",
                                            Some(format!(
                                                "{} {}",
                                                entry.name,
                                                if enabled { "enabled" } else { "disabled" }
                                            )),
                                        );
                                    }
                                    Err(err) => state.notify_error("Could not update mod", err),
                                }
                            }
                        });
                    }
                });
                if locked {
                    muted(ui, &theme, "Unlock the profile to enable or disable mods.");
                }
            }
        });
    }
}

fn source_label(entry: &vesper_core::model::ModEntry) -> String {
    match entry.source {
        vesper_core::model::ModSource::Modrinth => "Modrinth".to_string(),
        vesper_core::model::ModSource::CurseForge => "CurseForge".to_string(),
        vesper_core::model::ModSource::Local => "local file".to_string(),
    }
}
