//! Home page: active profile summary, version/loader selector, Play and
//! recent launcher status.

use egui::{ComboBox, Id, RichText, ScrollArea, Ui};
use vesper_core::model::{JavaSource, LoaderKind, Profile};

use crate::pages::{empty_card, muted, page_header};
use crate::state::{AppCommand, AppState, BannerKind, Page};
use crate::theme::Theme;
use crate::ui::{anim, is_narrow, responsive_two_columns};

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let theme = state.theme;
    page_header(
        ui,
        &theme,
        "Home",
        Some("Launch your active profile and inspect recent activity."),
    );

    let Some(profile) = state.selected_profile_clone() else {
        empty_card(
            ui,
            &theme,
            "No profiles yet",
            "Create a profile on the Profiles page to choose a Minecraft version, loader and Java runtime.",
        );
        ui.add_space(12.0);
        if theme.button(ui, "Open Profiles", true, true).clicked() {
            state.active_page = Page::Profiles;
        }
        return;
    };

    let theme = state.theme;
    let form_changed = home_form_changed(&state.home_form, &profile);
    let play_label = if state.launch_running {
        "Launching…"
    } else {
        "▶  Play"
    };
    let mut play_clicked = false;
    if is_narrow(ui, 620.0) {
        play_clicked = theme
            .play_button(ui, play_label, !state.launch_running)
            .clicked();
        ui.add_space(4.0);
        play_info(ui, &theme, state, &profile);
    } else {
        ui.horizontal(|ui| {
            play_clicked = theme
                .play_button(ui, play_label, !state.launch_running)
                .clicked();
            ui.vertical(|ui| {
                play_info(ui, &theme, state, &profile);
            });
        });
    }
    if play_clicked {
        if form_changed {
            match state.apply_home_changes() {
                Ok(()) => {
                    if let Some(id) = state.selected_profile {
                        state.send(AppCommand::Launch { profile_id: id });
                    }
                }
                Err(err) => state.notify_error("Cannot launch with edited selector", err),
            }
        } else if let Some(id) = state.selected_profile {
            state.send(AppCommand::Launch { profile_id: id });
        }
    }

    ui.add_space(12.0);

    theme.hover_card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&profile.name)
                            .size(22.0)
                            .strong()
                            .color(theme.text),
                    )
                    .wrap(),
                );
                ui.horizontal_wrapped(|ui| {
                    theme.badge(ui, &profile.loader_label(), theme.accent_end);
                    if profile.locked {
                        theme.badge(ui, "Locked", theme.accent_start);
                    }
                });
            });
        });
        ui.add_space(8.0);
        theme.divider(ui);
        ui.add_space(8.0);
        responsive_two_columns(
            ui,
            250.0,
            |ui| summary_column(ui, &theme, &profile, true, state),
            |ui| summary_column(ui, &theme, &profile, false, state),
        );
    });

    ui.add_space(12.0);

    theme.card().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            theme.section_heading(ui, "Version & loader");
            if state.manifest_loading {
                ui.spinner();
            }
            if theme.button(ui, "Refresh versions", false, true).clicked() {
                state.request_manifest();
            }
            if let Some(message) = &state.manifest_error {
                ui.add(
                    egui::Label::new(RichText::new(message).size(12.0).color(theme.accent_start))
                        .wrap(),
                );
            }
        });
        ui.add_space(4.0);

        let locked = profile.locked;
        ui.add_enabled_ui(!locked, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Version").color(theme.text_secondary));
                let manifest = state.manifest.clone();
                if let Some(manifest) = manifest {
                    let current = state.home_form.game_version.clone();
                    ComboBox::from_id_salt("home_version_select")
                        .selected_text(if current.is_empty() {
                            "Select version".to_string()
                        } else {
                            current.clone()
                        })
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            anim::animated_popup_content(
                                ui,
                                Id::unique("home_version_popup"),
                                |ui| {
                                    ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                                        for version in manifest.versions.iter().filter(|v| {
                                            state.home_show_snapshots
                                                || v.channel()
                                                    == vesper_core::model::Channel::Release
                                        }) {
                                            let selected =
                                                state.home_form.game_version == version.id;
                                            if ui
                                                .selectable_label(
                                                    selected,
                                                    format!("{} · {}", version.id, version.kind),
                                                )
                                                .clicked()
                                            {
                                                state.home_form.game_version = version.id.clone();
                                            }
                                        }
                                    });
                                },
                            );
                        });
                    ui.checkbox(&mut state.home_show_snapshots, "Snapshots");
                } else {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.home_form.game_version)
                            .desired_width(180.0)
                            .hint_text("e.g. 1.21.4"),
                    );
                }
            });

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Loader").color(theme.text_secondary));
                ComboBox::from_id_salt("home_loader_kind")
                    .selected_text(format!("{:?}", state.home_form.loader_kind))
                    .width(160.0)
                    .show_ui(ui, |ui| {
                        anim::animated_popup_content(ui, Id::unique("home_loader_popup"), |ui| {
                            for kind in LoaderKind::ALL {
                                let selected = state.home_form.loader_kind == *kind;
                                if ui
                                    .selectable_label(selected, format!("{:?}", kind))
                                    .clicked()
                                {
                                    state.home_form.loader_kind = *kind;
                                }
                            }
                        });
                    });
                if state.home_form.loader_kind != LoaderKind::Vanilla {
                    ui.label(RichText::new("Loader version").color(theme.text_secondary));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.home_form.loader_version)
                            .desired_width(140.0)
                            .hint_text("optional"),
                    );
                }
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let save_enabled = form_changed;
                if theme
                    .button(ui, "Apply changes", true, save_enabled)
                    .clicked()
                {
                    match state.apply_home_changes() {
                        Ok(()) => state.notify_success("Profile updated", None),
                        Err(err) => state.notify_error("Profile update failed", err),
                    }
                }
                if form_changed {
                    theme.badge(ui, "Unsaved changes", theme.accent_end);
                }
            });
        });
        if locked {
            ui.add_space(4.0);
            ui.label(
                RichText::new("This profile is locked — unlock it on the Profiles page to edit.")
                    .size(12.0)
                    .color(theme.accent_end),
            );
        }
    });

    ui.add_space(12.0);

    theme.card().show(ui, |ui| {
        theme.section_heading(ui, "Recent status");
        ui.add_space(4.0);
        if state.status_log.is_empty() {
            muted(ui, &theme, "No launcher activity yet.");
        } else {
            let entries: Vec<_> = state.status_log.iter().rev().take(6).cloned().collect();
            for entry in entries {
                let color = match entry.kind {
                    BannerKind::Info => theme.text_secondary,
                    BannerKind::Success => theme.success,
                    BannerKind::Downloading => theme.accent_start,
                    BannerKind::Running => theme.accent_end,
                    BannerKind::Failed => theme.error,
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(entry.at.format("%H:%M:%S").to_string())
                            .monospace()
                            .size(11.0)
                            .color(theme.text_secondary),
                    );
                    ui.add(
                        egui::Label::new(RichText::new(entry.message).size(13.0).color(color))
                            .wrap(),
                    );
                });
            }
        }
    });
}

fn home_form_changed(form: &crate::state::HomeForm, profile: &Profile) -> bool {
    let loader_version = form.loader_version.trim();
    let expected_loader = if form.loader_kind == LoaderKind::Vanilla || loader_version.is_empty() {
        None
    } else {
        Some(loader_version.to_string())
    };
    form.game_version.trim() != profile.game_version
        || form.loader_kind != profile.loader.kind
        || expected_loader != profile.loader.version
}

fn play_info(ui: &mut Ui, theme: &Theme, state: &AppState, profile: &Profile) {
    muted(
        ui,
        theme,
        &format!("{} · {}", profile.game_version, profile.loader_label()),
    );
    let account = state
        .accounts
        .iter()
        .find(|a| Some(&a.uuid) == state.active_uuid.as_ref())
        .map(|a| format!("Account: {}", a.username))
        .unwrap_or_else(|| "No account signed in".to_string());
    muted(ui, theme, &account);
    if state.launch_running {
        ui.spinner();
    }
}

fn summary_column(ui: &mut Ui, theme: &Theme, profile: &Profile, left: bool, state: &AppState) {
    if left {
        theme.field_row(ui, "Version", &profile.game_version);
        theme.field_row(ui, "Loader", &profile.loader_label());
        theme.field_row(ui, "Memory", &format!("{} MB", profile.memory_mb));
        theme.field_row(ui, "Java", &java_label(&profile.java));
    } else {
        theme.field_row(ui, "Mods", &profile.mods.len().to_string());
        let played = profile
            .last_played
            .map(|time| time.format("%Y-%m-%d %H:%M UTC").to_string())
            .unwrap_or_else(|| "Never".to_string());
        theme.field_row(ui, "Last played", &played);
        let instance = state.paths.instance_dir(&profile.instance_dir);
        theme.field_row(ui, "Game dir", &instance.display().to_string());
        let sync = profile
            .client_settings
            .updated_at
            .split('T')
            .next()
            .unwrap_or("unknown")
            .to_string();
        theme.field_row(ui, "Client sync", &sync);
    }
}

fn java_label(java: &JavaSource) -> String {
    match java {
        JavaSource::Auto => "Auto (managed or system)".to_string(),
        JavaSource::Managed { major } => format!("Managed Java {major}"),
        JavaSource::Manual { executable } => {
            if executable.trim().is_empty() {
                "Manual (not configured)".to_string()
            } else {
                format!("Manual: {executable}")
            }
        }
    }
}
