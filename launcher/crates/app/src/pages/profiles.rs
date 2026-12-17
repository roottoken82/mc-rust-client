//! Profiles page: list, create, edit, lock, duplicate, delete (with confirm),
//! import and export.

use egui::{Align, ComboBox, Id, Layout, RichText, ScrollArea, Ui};
use minecraft::VersionManifest;
use vesper_core::model::{Channel, LoaderKind};

use crate::pages::{empty_card, error_line, muted, page_header};
use crate::state::{AppState, JavaKind, ProfileForm};
use crate::theme::Theme;
use crate::ui::anim;
use crate::ui::dialog::{self, ConfirmOutcome};
use crate::ui::is_narrow;

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let theme = state.theme;
    page_header(
        ui,
        &theme,
        "Profiles",
        Some("Create isolated game directories with their own version, loader, Java and memory."),
    );

    let profiles = state.profiles.clone();
    let manifest = state.manifest.clone();

    // ----- profile list ------------------------------------------------------
    theme.card().show(ui, |ui| {
        theme.section_heading(ui, "Your profiles");
        ui.add_space(6.0);
        if profiles.is_empty() {
            muted(ui, &theme, "No profiles yet. Create one below.");
        } else {
            for profile in &profiles {
                let selected = state.selected_profile == Some(profile.id);
                let row = egui::Frame::new()
                    .fill(if selected {
                        theme.soft(theme.accent_start, 0.14)
                    } else {
                        theme.card_bg
                    })
                    .stroke(egui::Stroke::new(
                        1.0,
                        if selected {
                            theme.accent_start
                        } else {
                            theme.border()
                        },
                    ))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(12, 10));
                anim::hover_scale_scope(ui, |ui| {
                    row.show(ui, |ui| {
                        if selected {
                            let (rect, _) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 3.0),
                                egui::Sense::hover(),
                            );
                            theme.gradient_rect(ui.painter(), rect, 1.5);
                            ui.add_space(4.0);
                        }
                        let actions = |ui: &mut Ui, state: &mut AppState| {
                            ui.horizontal_wrapped(|ui| {
                                if theme
                                    .button(
                                        ui,
                                        if selected { "Selected" } else { "Select" },
                                        selected,
                                        !selected,
                                    )
                                    .clicked()
                                {
                                    state.select_profile(Some(profile.id));
                                }
                                if profile.locked {
                                    theme.badge(ui, "Locked", theme.warning);
                                }
                            });
                        };
                        let played = profile
                            .last_played
                            .map(|t| t.format("%Y-%m-%d %H:%M UTC").to_string())
                            .unwrap_or_else(|| "never".to_string());
                        let info = |ui: &mut Ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&profile.name)
                                        .size(15.0)
                                        .strong()
                                        .color(theme.text),
                                )
                                .wrap(),
                            );
                            muted(
                                ui,
                                &theme,
                                &format!(
                                    "{} · {} · {} MB · last played {}",
                                    profile.game_version,
                                    profile.loader_label(),
                                    profile.memory_mb,
                                    played
                                ),
                            );
                        };
                        if is_narrow(ui, 520.0) {
                            info(ui);
                            ui.add_space(4.0);
                            actions(ui, state);
                        } else {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| info(ui));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    actions(ui, state);
                                });
                            });
                        }
                    });
                });
                ui.add_space(6.0);
            }
        }
    });

    ui.add_space(12.0);

    // ----- selected profile edit --------------------------------------------
    if let Some(profile) = state.selected_profile_clone() {
        let locked = profile.locked;
        let profile_id = profile.id;
        theme.card().show(ui, |ui| {
            ui.horizontal(|ui| {
                theme.section_heading(ui, "Edit selected profile");
                if locked {
                    theme.badge(ui, "Locked", theme.accent_start);
                }
            });
            if locked {
                ui.add(
                    egui::Label::new(
                        RichText::new("Locked profiles reject edits and deletion until unlocked.")
                            .size(12.0)
                            .color(theme.accent_end),
                    )
                    .wrap(),
                );
            }
            ui.add_space(6.0);
            ui.add_enabled_ui(!locked, |ui| {
                profile_fields(ui, &theme, &mut state.profile_edit, &manifest, "edit");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if theme.button(ui, "Save changes", true, true).clicked() {
                        let form = state.profile_edit.clone();
                        match state.update_selected_from_form(&form) {
                            Ok(()) => {
                                state.notify_success("Profile saved", Some(profile.name.clone()))
                            }
                            Err(err) => state.notify_error("Could not save profile", err),
                        }
                    }
                    if theme.button(ui, "Revert", false, true).clicked() {
                        state.profile_edit = ProfileForm::from_profile(&profile);
                    }
                });
            });

            ui.add_space(10.0);
            theme.divider(ui);
            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                if theme
                    .button(
                        ui,
                        if locked {
                            "Unlock profile"
                        } else {
                            "Lock profile"
                        },
                        false,
                        true,
                    )
                    .clicked()
                {
                    match state.set_profile_locked(profile_id, !locked) {
                        Ok(()) => state.notify_success(
                            if locked {
                                "Profile unlocked"
                            } else {
                                "Profile locked"
                            },
                            Some(profile.name.clone()),
                        ),
                        Err(err) => state.notify_error("Lock change failed", err),
                    }
                }
                if theme.button(ui, "Delete profile", false, true).clicked() {
                    if locked {
                        state.notify_error(
                            "Profile is locked",
                            "Unlock the profile before deleting it.",
                        );
                    } else {
                        state.delete_confirm = Some(profile_id);
                    }
                }
            });

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Duplicate as").color(theme.text_secondary));
                ui.add(
                    egui::TextEdit::singleline(&mut state.duplicate_name)
                        .desired_width(220.0)
                        .hint_text("new profile name"),
                );
                if theme.button(ui, "Duplicate", false, true).clicked() {
                    let name = state.duplicate_name.clone();
                    match state.duplicate_profile(profile_id, &name) {
                        Ok(_) => state.notify_success("Profile duplicated", Some(name)),
                        Err(err) => state.notify_error("Duplicate failed", err),
                    }
                }
            });

            ui.add_space(10.0);
            theme.divider(ui);
            ui.add_space(10.0);

            ui.label(
                RichText::new("Keybind conflicts")
                    .size(14.0)
                    .strong()
                    .color(theme.text),
            );
            let conflicts = vesper_core::find_key_conflicts(&profile.client_settings.hotkeys);
            if conflicts.is_empty() {
                muted(ui, &theme, "No keybinding conflicts in this profile.");
            } else {
                for conflict in conflicts {
                    error_line(
                        ui,
                        &theme,
                        &format!(
                            "{} — actions: {}",
                            conflict.key,
                            conflict.actions.join(", ")
                        ),
                    );
                }
            }
        });
        ui.add_space(12.0);
    } else {
        empty_card(
            ui,
            &theme,
            "No profile selected",
            "Create a profile below to edit, lock, duplicate, export or delete it.",
        );
        ui.add_space(12.0);
    }

    // ----- create profile ----------------------------------------------------
    theme.card().show(ui, |ui| {
        theme.section_heading(ui, "Create profile");
        ui.add_space(6.0);
        profile_fields(ui, &theme, &mut state.profile_create, &manifest, "create");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if theme.button(ui, "Create profile", true, true).clicked() {
                let form = state.profile_create.clone();
                match state.create_profile_from_form(&form) {
                    Ok(_) => {
                        state.reset_profile_create_form();
                        state.notify_success("Profile created", Some(form.name));
                    }
                    Err(err) => state.notify_error("Create failed", err),
                }
            }
            if theme.button(ui, "Reset form", false, true).clicked() {
                state.reset_profile_create_form();
            }
        });
    });

    ui.add_space(12.0);

    // ----- import / export ---------------------------------------------------
    theme.card().show(ui, |ui| {
        theme.section_heading(ui, "Import & export");
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Import bundle path").color(theme.text_secondary));
            ui.add(
                egui::TextEdit::singleline(&mut state.import_path)
                    .desired_width(300.0)
                    .hint_text("/path/to/profile.json"),
            );
            if theme.button(ui, "Import profile", false, true).clicked() {
                let path = state.import_path.clone();
                match state.import_profile_from(&path) {
                    Ok(_) => {
                        state.import_path.clear();
                        state.notify_success("Profile imported", Some(path));
                    }
                    Err(err) => state.notify_error("Import failed", err),
                }
            }
        });
        ui.add_space(6.0);
        let export_id = state.selected_profile;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Export bundle path").color(theme.text_secondary));
            ui.add(
                egui::TextEdit::singleline(&mut state.export_path)
                    .desired_width(300.0)
                    .hint_text("/path/to/profile.json"),
            );
            if theme
                .button(ui, "Export selected", false, export_id.is_some())
                .clicked()
                && let Some(id) = export_id
            {
                let path = state.export_path.clone();
                match state.export_profile_to(id, &path) {
                    Ok(()) => state.notify_success("Profile exported", Some(path)),
                    Err(err) => state.notify_error("Export failed", err),
                }
            }
        });
        muted(
            ui,
            &theme,
            "Export writes the selected profile as a versioned JSON bundle; import assigns a fresh id and instance directory.",
        );
    });

    if let Some(target) = state.delete_confirm {
        let profile = state.profiles.iter().find(|p| p.id == target).cloned();
        match profile {
            Some(profile) => {
                let body = format!(
                    "Delete `{}`? This removes the profile record; files on disk stay untouched.",
                    profile.name
                );
                match dialog::confirm_dialog(
                    ui.ctx(),
                    &theme,
                    "delete_profile",
                    "Delete profile?",
                    &body,
                    "Delete",
                ) {
                    ConfirmOutcome::Confirmed => {
                        state.delete_confirm = None;
                        match state.delete_profile(profile.id) {
                            Ok(()) => {
                                state.notify_success("Profile deleted", Some(profile.name.clone()))
                            }
                            Err(err) => state.notify_error("Delete failed", err),
                        }
                    }
                    ConfirmOutcome::Canceled => state.delete_confirm = None,
                    ConfirmOutcome::Pending => {}
                }
            }
            None => state.delete_confirm = None,
        }
    }
}

fn profile_fields(
    ui: &mut Ui,
    theme: &Theme,
    form: &mut ProfileForm,
    manifest: &Option<VersionManifest>,
    id_prefix: &str,
) {
    let stack_fields = crate::ui::layout_tier(ui.ctx()) == crate::ui::LayoutTier::Compact
        || ui.available_width() < 560.0;
    if stack_fields {
        profile_name_field(ui, theme, form);
        profile_version_field(ui, theme, form, manifest, id_prefix);
        profile_channel_field(ui, theme, form, id_prefix);
    } else {
        ui.horizontal(|ui| {
            profile_name_field(ui, theme, form);
            profile_version_field(ui, theme, form, manifest, id_prefix);
            profile_channel_field(ui, theme, form, id_prefix);
        });
    }

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Loader").color(theme.text_secondary));
        ComboBox::from_id_salt(format!("{id_prefix}_loader"))
            .selected_text(format!("{:?}", form.loader_kind))
            .width(160.0)
            .show_ui(ui, |ui| {
                anim::animated_popup_content(ui, Id::unique((id_prefix, "loader_popup")), |ui| {
                    for kind in LoaderKind::ALL {
                        ui.selectable_value(&mut form.loader_kind, *kind, format!("{:?}", kind));
                    }
                });
            });
        if form.loader_kind != LoaderKind::Vanilla {
            ui.label(RichText::new("Loader version").color(theme.text_secondary));
            ui.add(
                egui::TextEdit::singleline(&mut form.loader_version)
                    .desired_width(140.0)
                    .hint_text("optional"),
            );
        }
    });

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Java").color(theme.text_secondary));
        ComboBox::from_id_salt(format!("{id_prefix}_java"))
            .selected_text(match form.java_kind {
                JavaKind::Auto => "Auto",
                JavaKind::Managed => "Managed major",
                JavaKind::Manual => "Manual executable",
            })
            .width(170.0)
            .show_ui(ui, |ui| {
                anim::animated_popup_content(ui, Id::unique((id_prefix, "java_popup")), |ui| {
                    ui.selectable_value(&mut form.java_kind, JavaKind::Auto, "Auto");
                    ui.selectable_value(&mut form.java_kind, JavaKind::Managed, "Managed major");
                    ui.selectable_value(&mut form.java_kind, JavaKind::Manual, "Manual executable");
                });
            });
        match form.java_kind {
            JavaKind::Auto => {}
            JavaKind::Managed => {
                ui.add(
                    egui::DragValue::new(&mut form.java_major)
                        .range(8..=64)
                        .speed(1)
                        .suffix(" major"),
                );
            }
            JavaKind::Manual => {
                ui.add(
                    egui::TextEdit::singleline(&mut form.java_executable)
                        .desired_width(280.0)
                        .hint_text("/path/to/java or JAVA_HOME"),
                );
            }
        }
    });
    if form.java_kind == JavaKind::Auto {
        muted(
            ui,
            theme,
            "Uses managed runtime or system Java for the required major.",
        );
    }

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Memory").color(theme.text_secondary));
        ui.add(
            egui::DragValue::new(&mut form.memory_mb)
                .range(512..=65536)
                .speed(64)
                .suffix(" MB"),
        );
    });

    ui.add_space(6.0);
    ui.label(
        RichText::new("JVM arguments")
            .size(12.0)
            .color(theme.text_secondary),
    );
    ui.add(
        egui::TextEdit::multiline(&mut form.jvm_args)
            .desired_width(f32::INFINITY)
            .desired_rows(2)
            .hint_text("one argument per line, e.g. -XX:+UseG1GC"),
    );
}

fn profile_name_field(ui: &mut Ui, theme: &Theme, form: &mut ProfileForm) {
    ui.vertical(|ui| {
        ui.label(RichText::new("Name").size(12.0).color(theme.text_secondary));
        ui.add(
            egui::TextEdit::singleline(&mut form.name)
                .desired_width(220.0)
                .hint_text("e.g. Survival"),
        );
    });
}

fn profile_version_field(
    ui: &mut Ui,
    theme: &Theme,
    form: &mut ProfileForm,
    manifest: &Option<VersionManifest>,
    id_prefix: &str,
) {
    ui.vertical(|ui| {
        ui.label(
            RichText::new("Game version")
                .size(12.0)
                .color(theme.text_secondary),
        );
        if let Some(manifest) = manifest {
            let current = form.game_version.clone();
            ComboBox::from_id_salt(format!("{id_prefix}_version"))
                .selected_text(if current.is_empty() {
                    "Select version".to_string()
                } else {
                    current.clone()
                })
                .width(200.0)
                .show_ui(ui, |ui| {
                    anim::animated_popup_content(
                        ui,
                        Id::unique((id_prefix, "version_popup")),
                        |ui| {
                            ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                                for version in manifest
                                    .versions
                                    .iter()
                                    .filter(|v| v.channel() == form.channel)
                                {
                                    let selected = form.game_version == version.id;
                                    if ui
                                        .selectable_label(
                                            selected,
                                            format!("{} · {}", version.id, version.kind),
                                        )
                                        .clicked()
                                    {
                                        form.game_version = version.id.clone();
                                    }
                                }
                            });
                        },
                    );
                });
        } else {
            ui.add(
                egui::TextEdit::singleline(&mut form.game_version)
                    .desired_width(200.0)
                    .hint_text("e.g. 1.21.4"),
            );
        }
    });
}

fn profile_channel_field(ui: &mut Ui, theme: &Theme, form: &mut ProfileForm, id_prefix: &str) {
    ui.vertical(|ui| {
        ui.label(
            RichText::new("Channel")
                .size(12.0)
                .color(theme.text_secondary),
        );
        ComboBox::from_id_salt(format!("{id_prefix}_channel"))
            .selected_text(match form.channel {
                Channel::Release => "Release",
                Channel::Snapshot => "Snapshot",
            })
            .width(120.0)
            .show_ui(ui, |ui| {
                anim::animated_popup_content(ui, Id::unique((id_prefix, "channel_popup")), |ui| {
                    ui.selectable_value(&mut form.channel, Channel::Release, "Release");
                    ui.selectable_value(&mut form.channel, Channel::Snapshot, "Snapshot");
                });
            });
    });
}
