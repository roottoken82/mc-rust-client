//! Skins page: import, 3D preview, local library management and account apply.

use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, pos2,
    vec2,
};

use crate::pages::{error_line, muted, page_header};
use crate::skin_render;
use crate::skins::{SkinEntry, SkinVariant};
use crate::state::AppState;
use crate::theme::Theme;
use crate::ui::is_narrow;

enum SkinAction {
    Select(String),
    Favorite(String),
    ConfirmDelete(String),
    Delete(String),
}

/// Minimum page content width needed for side-by-side preview and action cards.
const SKINS_TWO_COLUMN_MIN_WIDTH: f32 = 800.0;

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let theme = state.theme;
    page_header(
        ui,
        &theme,
        "Skins",
        Some(
            "Import 64x64 or legacy 64x32 PNG skins, preview them in 3D, organize your local library and apply one to the signed-in Minecraft account.",
        ),
    );

    let active_uuid = state.active_uuid.clone();
    let active_account_name = active_uuid
        .as_deref()
        .and_then(|uuid| state.accounts.iter().find(|account| account.uuid == uuid))
        .map(|account| account.username.clone());
    let selected_id = state.selected_skin.clone();
    let selected_entry = selected_id
        .as_deref()
        .and_then(|id| state.skin_store.entry(id))
        .cloned();

    if is_narrow(ui, SKINS_TWO_COLUMN_MIN_WIDTH) {
        preview_card(
            ui,
            state,
            &theme,
            active_uuid.as_deref(),
            selected_entry.as_ref(),
        );
        ui.add_space(10.0);
        import_and_apply_column(
            ui,
            state,
            &theme,
            active_uuid.as_deref(),
            active_account_name.as_deref(),
            selected_entry.as_ref(),
        );
    } else {
        ui.columns(2, |columns| {
            preview_card(
                &mut columns[0],
                state,
                &theme,
                active_uuid.as_deref(),
                selected_entry.as_ref(),
            );
            import_and_apply_column(
                &mut columns[1],
                state,
                &theme,
                active_uuid.as_deref(),
                active_account_name.as_deref(),
                selected_entry.as_ref(),
            );
        });
    }

    ui.add_space(12.0);

    // ----- local library ------------------------------------------------------
    theme.card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let entries = state.skin_store.entries().to_vec();
        let library_summary = format!(
            "{} skin(s) · stored in {}",
            entries.len(),
            state.paths.data_dir.join("skins").display()
        );
        if is_narrow(ui, 680.0) {
            theme.section_heading(ui, "Local skin library");
            muted(ui, &theme, &library_summary);
        } else {
            ui.horizontal(|ui| {
                theme.section_heading(ui, "Local skin library");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    muted(ui, &theme, &library_summary);
                });
            });
        }
        ui.add_space(8.0);
        if entries.is_empty() {
            muted(
                ui,
                &theme,
                "No skins imported yet. Import a 64x64 or 64x32 PNG above to start your local library.",
            );
            return;
        }

        let mut entries = entries;
        entries.sort_by(|a, b| {
            b.favorite
                .cmp(&a.favorite)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });

        ui.horizontal_wrapped(|ui| {
            for entry in entries {
                let is_selected = state.selected_skin.as_deref() == Some(entry.id.as_str());
                let applied = entry.is_applied_to(active_uuid.as_deref());
                let thumb = state.skin_thumbnail(ui.ctx(), &entry.id);
                let mut action: Option<SkinAction> = None;
                Frame::new()
                    .fill(if is_selected {
                        theme.soft(theme.accent_start, 0.12)
                    } else {
                        theme.elevated
                    })
                    .stroke(Stroke::new(
                        1.0,
                        if is_selected {
                            theme.accent_start
                        } else {
                            theme.border()
                        },
                    ))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(176.0);
                        ui.horizontal(|ui| {
                            let (rect, response) =
                                ui.allocate_exact_size(vec2(48.0, 96.0), Sense::click());
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(4),
                                theme.card_bg,
                            );
                            if let Some(handle) = &thumb {
                                let width = rect.width().min(rect.height() * 0.5);
                                let image_rect = Rect::from_center_size(
                                    rect.center(),
                                    vec2(width, width * 2.0),
                                );
                                ui.painter().image(
                                    handle.id(),
                                    image_rect,
                                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            if response.clicked() {
                                action = Some(SkinAction::Select(entry.id.clone()));
                            }
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&entry.name)
                                        .strong()
                                        .color(theme.text),
                                );
                                ui.label(
                                    RichText::new(entry.variant.label())
                                        .size(11.0)
                                        .color(theme.text_secondary),
                                );
                                if applied {
                                    theme.badge(ui, "Applied to account", theme.success);
                                } else {
                                    theme.badge(ui, "Local preview only", theme.text_secondary);
                                }
                                if entry.favorite {
                                    theme.badge(ui, "★ Favorite", theme.warning);
                                }
                            });
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if theme
                                .button(
                                    ui,
                                    if is_selected { "Selected" } else { "Preview" },
                                    is_selected,
                                    !is_selected,
                                )
                                .clicked()
                            {
                                action = Some(SkinAction::Select(entry.id.clone()));
                            }
                            if theme
                                .button(ui, if entry.favorite { "★" } else { "☆" }, false, true)
                                .clicked()
                            {
                                action = Some(SkinAction::Favorite(entry.id.clone()));
                            }
                            let confirming = state.skin_delete_confirm.as_deref()
                                == Some(entry.id.as_str());
                            if confirming {
                                if theme.button(ui, "Confirm", true, true).clicked() {
                                    action = Some(SkinAction::Delete(entry.id.clone()));
                                }
                            } else if theme.button(ui, "Delete", false, true).clicked() {
                                action = Some(SkinAction::ConfirmDelete(entry.id.clone()));
                            }
                        });
                    });

                match action {
                    Some(SkinAction::Select(id)) => state.select_skin(Some(&id)),
                    Some(SkinAction::Favorite(id)) => {
                        if let Err(err) = state.toggle_skin_favorite(&id) {
                            state.notify_error("Favorite update failed", err);
                        }
                    }
                    Some(SkinAction::ConfirmDelete(id)) => {
                        state.skin_delete_confirm = Some(id);
                    }
                    Some(SkinAction::Delete(id)) => {
                        let name = state
                            .skin_store
                            .entry(&id)
                            .map(|entry| entry.name.clone())
                            .unwrap_or_else(|| id.clone());
                        delete_skin(ui, state, &id, &name, &theme);
                    }
                    None => {}
                }
            }
        });
    });
}

fn preview_card(
    ui: &mut Ui,
    state: &mut AppState,
    theme: &Theme,
    active_uuid: Option<&str>,
    selected_entry: Option<&SkinEntry>,
) {
    let selected_id = state.selected_skin.clone();
    theme.card().show(ui, |ui| {
        // ----- 3D preview ---------------------------------------------------
        ui.horizontal(|ui| {
            theme.section_heading(ui, "3D preview");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(entry) = selected_entry {
                    let applied = entry.is_applied_to(active_uuid);
                    if applied {
                        theme.badge(ui, "Applied to account", theme.success);
                    } else {
                        theme.badge(ui, "Local preview only", theme.text_secondary);
                    }
                }
            });
        });
        ui.add_space(6.0);

        let preview = state.resolve_preview_skin(selected_id.as_deref());
        let show_layers = state.skin_show_layers;
        let width = ui.available_width();
        skin_render::show(
            ui,
            &mut state.skin_viewer,
            Some((&preview.id, &preview.texture)),
            preview.variant,
            show_layers,
            vec2(width, width * 0.95),
            theme,
        );
        ui.add_space(4.0);
        muted(
            ui,
            theme,
            "Drag to rotate · scroll to zoom · rotates automatically",
        );

        if let Some(entry) = selected_entry {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Model").color(theme.text_secondary));
                for option in [SkinVariant::Classic, SkinVariant::Slim] {
                    let selected = entry.variant == option;
                    if theme.button(ui, option.label(), selected, true).clicked()
                        && !selected
                        && let Err(err) = state.set_selected_skin_variant(option)
                    {
                        state.notify_error("Variant update failed", err);
                    }
                }
            });
            ui.add_space(4.0);
            let mut show_layers_toggle = state.skin_show_layers;
            if ui
                .checkbox(
                    &mut show_layers_toggle,
                    "Show outer layers (hat / jacket / sleeves / pants)",
                )
                .changed()
            {
                state.skin_show_layers = show_layers_toggle;
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Name").color(theme.text_secondary));
                ui.add(
                    egui::TextEdit::singleline(&mut state.skin_name_edit)
                        .desired_width(190.0)
                        .hint_text("Skin name"),
                );
                if theme.button(ui, "Rename", false, true).clicked() {
                    match state.rename_selected_skin() {
                        Ok(()) => state.notify_success("Skin renamed", None),
                        Err(err) => state.notify_error("Rename failed", err),
                    }
                }
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if theme
                    .button(
                        ui,
                        if entry.favorite {
                            "★ Favorite"
                        } else {
                            "☆ Favorite"
                        },
                        entry.favorite,
                        true,
                    )
                    .clicked()
                {
                    match state.toggle_skin_favorite(&entry.id) {
                        Ok(()) => {}
                        Err(err) => state.notify_error("Favorite update failed", err),
                    }
                }
                let confirming = state.skin_delete_confirm.as_deref() == Some(entry.id.as_str());
                if confirming {
                    if theme.button(ui, "Confirm delete", true, true).clicked() {
                        delete_skin(ui, state, &entry.id, &entry.name, theme);
                    }
                    if theme.button(ui, "Cancel", false, true).clicked() {
                        state.skin_delete_confirm = None;
                    }
                } else if theme.button(ui, "Delete", false, true).clicked() {
                    state.skin_delete_confirm = Some(entry.id.clone());
                }
            });
        }
    });
}

fn import_and_apply_column(
    ui: &mut Ui,
    state: &mut AppState,
    theme: &Theme,
    active_uuid: Option<&str>,
    active_account_name: Option<&str>,
    selected_entry: Option<&SkinEntry>,
) {
    // ----- import ----------------------------------------------------------
    theme.card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        theme.section_heading(ui, "Import skin");
        muted(
            ui,
            theme,
            "PNG only. 64x64 skins are used as-is; legacy 64x32 skins are converted to 64x64 automatically.",
        );
        ui.add_space(6.0);
        let stack_import = ui.available_width() < 360.0;
        let mut import_clicked = false;
        if stack_import {
            ui.add(
                egui::TextEdit::singleline(&mut state.skin_import_path)
                    .desired_width(f32::INFINITY)
                    .hint_text("/path/to/skin.png"),
            );
            ui.add_space(4.0);
            import_clicked = theme.button(ui, "Import", true, true).clicked();
        } else {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.skin_import_path)
                        .desired_width(ui.available_width().clamp(140.0, 280.0))
                        .hint_text("/path/to/skin.png"),
                );
                import_clicked = theme.button(ui, "Import", true, true).clicked();
            });
        }
        if import_clicked {
            let path = state.skin_import_path.clone();
            if let Err(err) = state.import_skin_from_path(&path) {
                state.notify_error("Skin import failed", err);
            }
        }
        if let Some(err) = state.skin_import_error.clone() {
            ui.add_space(4.0);
            error_line(ui, theme, &err);
        }
    });

    ui.add_space(10.0);

    // ----- apply -----------------------------------------------------------
    theme.card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        theme.section_heading(ui, "Apply to account");
        ui.add_space(4.0);
        match (active_account_name, active_uuid) {
            (Some(name), Some(uuid)) => {
                muted(ui, theme, &format!("Active account: {name}"));
                muted(ui, theme, &format!("UUID {uuid}"));
            }
            _ => {
                error_line(
                    ui,
                    theme,
                    "No signed-in Minecraft account. Sign in on the Accounts page first.",
                );
            }
        }
        ui.add_space(6.0);
        if let Some(entry) = selected_entry {
            let applied = entry.is_applied_to(active_uuid);
            ui.horizontal(|ui| {
                ui.label(RichText::new(&entry.name).strong().color(theme.text));
                if applied {
                    theme.badge(ui, "Applied to account", theme.success);
                } else {
                    theme.badge(ui, "Local preview only", theme.text_secondary);
                }
            });
            muted(
                ui,
                theme,
                &format!("Selected model variant: {}", entry.variant.label()),
            );
        } else {
            muted(
                ui,
                theme,
                "Import or select a skin to preview and apply it.",
            );
        }
        ui.add_space(8.0);

        let can_apply =
            selected_entry.is_some() && active_uuid.is_some() && !state.skin_applying;
        let apply_label = if state.skin_applying {
            "Uploading…"
        } else {
            "Apply to account"
        };
        if theme
            .button(ui, apply_label, true, can_apply)
            .clicked()
            && let Err(err) = state.request_apply_skin()
        {
            state.notify_error("Skin apply failed", err);
        }
        if state.skin_applying {
            ui.horizontal(|ui| {
                ui.spinner();
                muted(ui, theme, "Uploading skin to Minecraft…");
            });
        }
        if let Some(err) = state.skin_apply_error.clone() {
            ui.add_space(4.0);
            error_line(ui, theme, &err);
        }
        ui.add_space(4.0);
        muted(
            ui,
            theme,
            "Uploads raw PNG bytes via the official PUT /minecraft/profile/skins endpoint using the active account's bearer token. No credentials are logged; a failed upload keeps the previous skin active.",
        );
    });
}

fn delete_skin(ui: &mut Ui, state: &mut AppState, id: &str, name: &str, theme: &Theme) {
    match state.delete_skin(id) {
        Ok(()) => state.notify_success("Skin deleted", Some(format!("Removed `{name}`"))),
        Err(err) => {
            error_line(ui, theme, &err);
            state.notify_error("Delete failed", err);
        }
    }
}
