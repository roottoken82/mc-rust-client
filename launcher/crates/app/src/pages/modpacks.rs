//! Modpacks page: local `.mrpack` library, archive inspection, conflict
//! display and installation into the selected profile.

use egui::{RichText, Ui};

use crate::pages::{error_line, muted, page_header};
use crate::state::{AppCommand, AppState};
use crate::theme::format_bytes;
use crate::ui::anim;

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let theme = state.theme;
    page_header(
        ui,
        &theme,
        "Modpacks",
        Some("Inspect local .mrpack archives, check conflicts and install them into a profile."),
    );
    state.scan_local_modpacks();

    let selected = state.selected_profile_clone();
    let library = state.local_modpacks.clone();

    // ----- local library -----------------------------------------------------
    theme.card().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            theme.section_heading(ui, "Local modpack library");
            if theme.button(ui, "Rescan", false, true).clicked() {
                state.scan_local_modpacks();
            }
            muted(
                ui,
                &theme,
                &state.paths.data_dir.join("modpacks").display().to_string(),
            );
        });
        ui.add_space(6.0);
        if library.is_empty() {
            muted(
                ui,
                &theme,
                "No .mrpack archives in the library yet. Inspect or install one from a path below; successful installs are copied here.",
            );
        } else {
            crate::ui::card_grid(ui, 280.0, 3, &library, |ui, _, item| {
                anim::hover_scale_scope(ui, |ui| {
                    egui::Frame::new()
                        .fill(theme.card_bg)
                        .stroke(egui::Stroke::new(1.0, theme.border()))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&item.name)
                                        .size(14.0)
                                        .strong()
                                        .color(theme.text),
                                )
                                .wrap(),
                            );
                            muted(
                                ui,
                                &theme,
                                &format!(
                                    "{} · {}",
                                    format_bytes(item.bytes),
                                    item.path.display()
                                ),
                            );
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                if theme.button(ui, "Use path", false, true).clicked() {
                                    state.modpack_path = item.path.display().to_string();
                                }
                                if theme
                                    .button(ui, "Inspect", false, !state.modpack_inspecting)
                                    .clicked()
                                {
                                    state.modpack_path = item.path.display().to_string();
                                    state.send(AppCommand::InspectModpack {
                                        archive: item.path.clone(),
                                        profile_id: state.selected_profile,
                                    });
                                }
                            });
                        });
                });
            });
        }
    });

    ui.add_space(12.0);

    // ----- archive path ------------------------------------------------------
    theme.card().show(ui, |ui| {
        theme.section_heading(ui, "Import & install .mrpack");
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Archive path").color(theme.text_secondary));
            ui.add(
                egui::TextEdit::singleline(&mut state.modpack_path)
                    .desired_width(300.0)
                    .hint_text("/path/to/modpack.mrpack"),
            );
            let path_text = state.modpack_path.trim().to_string();
            if theme
                .button(
                    ui,
                    "Inspect",
                    true,
                    !path_text.is_empty() && !state.modpack_inspecting,
                )
                .clicked()
            {
                state.send(AppCommand::InspectModpack {
                    archive: std::path::PathBuf::from(path_text.clone()),
                    profile_id: state.selected_profile,
                });
            }
            let can_install = !path_text.is_empty()
                && selected.is_some()
                && !state.modpack_installing
                && !selected.as_ref().is_some_and(|p| p.locked);
            if theme
                .button(ui, "Install into profile", false, can_install)
                .clicked()
                && let Some(profile) = &selected
            {
                state.send(AppCommand::InstallModpack {
                    archive: std::path::PathBuf::from(path_text),
                    profile_id: profile.id,
                });
            }
        });
        if let Some(profile) = &selected {
            muted(
                ui,
                &theme,
                &format!(
                    "Install target: {} ({} · {})",
                    profile.name,
                    profile.game_version,
                    profile.loader_label()
                ),
            );
        } else {
            muted(
                ui,
                &theme,
                "Select a profile on the Profiles page to install a modpack.",
            );
        }
        if state.modpack_inspecting {
            ui.horizontal(|ui| {
                ui.spinner();
                muted(ui, &theme, "Reading modpack index…");
            });
        }
        if state.modpack_installing {
            ui.horizontal(|ui| {
                ui.spinner();
                muted(ui, &theme, "Installing modpack files and overrides…");
            });
        }
        if let Some(error) = &state.modpack_error {
            ui.add_space(4.0);
            error_line(ui, &theme, error);
        }
        if let Some(message) = &state.modpack_message {
            ui.add_space(4.0);
            ui.label(RichText::new(message).size(13.0).color(theme.accent_end));
        }
    });

    ui.add_space(12.0);

    // ----- inspected modpack -------------------------------------------------
    if let Some(info) = state.modpack_info.clone() {
        theme.card().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                theme.section_heading(ui, &format!("{} v{}", info.name, info.version_id));
                theme.badge(ui, &info.game_version, theme.accent_end);
                theme.badge(ui, &info.loader, theme.accent_end);
            });
            if let Some(summary) = &info.summary
                && !summary.trim().is_empty()
            {
                ui.add(
                    egui::Label::new(
                        RichText::new(summary)
                            .size(13.0)
                            .color(theme.text_secondary),
                    )
                    .wrap(),
                );
            }
            theme.field_row(ui, "Archive", &info.archive.display().to_string());
            theme.field_row(ui, "Declared files", &info.file_count.to_string());

            if let Some(profile) = &selected {
                if !info.game_version.is_empty() && info.game_version != profile.game_version {
                    ui.add_space(4.0);
                    error_line(
                        ui,
                        &theme,
                        &format!(
                            "Game version mismatch: modpack targets {} but profile uses {}.",
                            info.game_version, profile.game_version
                        ),
                    );
                }
                if info.loader != "vanilla" && info.loader != profile.loader.kind.as_str() {
                    error_line(
                        ui,
                        &theme,
                        &format!(
                            "Loader mismatch: modpack targets {} but profile uses {}.",
                            info.loader,
                            profile.loader.kind.as_str()
                        ),
                    );
                }
            }

            ui.add_space(8.0);
            ui.label(
                RichText::new("Conflicts with installed mods")
                    .size(14.0)
                    .strong()
                    .color(theme.text),
            );
            if selected.is_none() {
                muted(
                    ui,
                    &theme,
                    "Select a profile to check conflicts before installing.",
                );
            } else if info.conflicts.is_empty() {
                muted(ui, &theme, "No conflicts detected via detect_conflicts.");
            } else {
                for conflict in &info.conflicts {
                    error_line(
                        ui,
                        &theme,
                        &format!("{} ↔ {}: {}", conflict.a, conflict.b, conflict.reason),
                    );
                }
            }
        });
        ui.add_space(12.0);
    }

    // ----- required contract note -------------------------------------------
    if state.modpack_info.is_none() && state.modpack_error.is_none() {
        muted(
            ui,
            &theme,
            "Inspect an archive to parse its index and preview conflict detection before installing.",
        );
    }
}
