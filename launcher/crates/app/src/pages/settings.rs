//! Settings page: appearance theme gallery/editor, launcher preferences,
//! data-directory mode and Java runtime options.

use std::path::{Path, PathBuf};

use egui::{
    Align, ComboBox, CornerRadius, CursorIcon, Frame, Layout, Margin, Response, RichText, Sense,
    Stroke, StrokeKind, Ui,
};
use platform::Paths;
use vesper_core::model::JavaSource;
use vesper_core::theme::{Theme as CoreTheme, builtin_themes, classic};

use crate::pages::{error_line, muted, page_header};
use crate::state::{AppState, DataDirPref, LauncherPrefs};
use crate::theme::{Theme, export_theme_json, parse_hex_color};

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let theme = state.theme;
    page_header(
        ui,
        &theme,
        "Settings",
        Some("Theme, launcher defaults, data directory and Java runtime options."),
    );

    // ----- data directory ----------------------------------------------------
    theme.card().show(ui, |ui| {
        theme.section_heading(ui, "Data directory");
        ui.add_space(4.0);
        muted(
            ui,
            &theme,
            "Portable keeps everything beside the executable; Standard uses the OS user data directory; Custom uses an explicit path.",
        );
        ui.add_space(6.0);
        let mut choice = match &state.settings_data_dir {
            DataDirPref::Portable => 0,
            DataDirPref::Standard => 1,
            DataDirPref::Custom(_) => 2,
        };
        let previous = choice;
        ui.horizontal(|ui| {
            ui.radio_value(&mut choice, 0, "Portable");
            ui.radio_value(&mut choice, 1, "Standard");
            ui.radio_value(&mut choice, 2, "Custom");
        });
        if choice != previous {
            state.settings_data_dir = match choice {
                0 => DataDirPref::Portable,
                1 => DataDirPref::Standard,
                _ => DataDirPref::Custom(state.settings_custom_dir.clone()),
            };
        }
        if choice == 2 {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Custom path").color(theme.text_secondary));
                ui.add(
                    egui::TextEdit::singleline(&mut state.settings_custom_dir)
                        .desired_width(420.0)
                        .hint_text("/path/to/vesper-data"),
                );
            });
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if theme.button(ui, "Apply data directory", true, true).clicked() {
                let pref = match choice {
                    0 => DataDirPref::Portable,
                    1 => DataDirPref::Standard,
                    _ => {
                        let custom = state.settings_custom_dir.trim().to_string();
                        if custom.is_empty() {
                            DataDirPref::Custom(String::new())
                        } else {
                            DataDirPref::Custom(custom)
                        }
                    }
                };
                if matches!(&pref, DataDirPref::Custom(path) if path.is_empty()) {
                    state.notify_error(
                        "Invalid custom directory",
                        "Enter a directory path before applying.",
                    );
                } else if let Err(err) = state.switch_data_dir(pref) {
                    state.notify_error("Data directory change failed", err);
                }
            }
        });
    });

    ui.add_space(12.0);
    theme.card().show(ui, |ui| {
        theme.section_heading(ui, "Resolved paths");
        let paths = state.paths.clone();
        theme.field_row(ui, "Data dir", &paths.data_dir.display().to_string());
        theme.field_row(ui, "Database", &paths.db_path.display().to_string());
        theme.field_row(ui, "Versions", &paths.versions_dir.display().to_string());
        theme.field_row(ui, "Libraries", &paths.libraries_dir.display().to_string());
        theme.field_row(ui, "Assets", &paths.assets_dir.display().to_string());
        theme.field_row(ui, "Runtimes", &paths.runtimes_dir.display().to_string());
        theme.field_row(ui, "Logs", &paths.logs_dir.display().to_string());
    });

    ui.add_space(12.0);

    // ----- launcher preferences ---------------------------------------------
    theme.card().show(ui, |ui| {
        theme.section_heading(ui, "Launcher preferences");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Default memory for new profiles").color(theme.text_secondary));
            ui.add(
                egui::DragValue::new(&mut state.settings_default_memory)
                    .range(512..=65536)
                    .speed(64)
                    .suffix(" MB"),
            );
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Default Java for new profiles").color(theme.text_secondary));
            let mut kind = match &state.settings_default_java {
                JavaSource::Auto => 0,
                JavaSource::Managed { .. } => 1,
                JavaSource::Manual { .. } => 2,
            };
            let previous = kind;
            ComboBox::from_id_salt("settings_default_java_kind")
                .selected_text(match kind {
                    0 => "Auto",
                    1 => "Managed major",
                    _ => "Manual executable",
                })
                .width(170.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut kind, 0, "Auto");
                    ui.selectable_value(&mut kind, 1, "Managed major");
                    ui.selectable_value(&mut kind, 2, "Manual executable");
                });
            if kind != previous {
                state.settings_default_java = match kind {
                    0 => JavaSource::Auto,
                    1 => JavaSource::Managed { major: 21 },
                    _ => JavaSource::Manual {
                        executable: String::new(),
                    },
                };
            }
            match &mut state.settings_default_java {
                JavaSource::Auto => {
                    muted(ui, &theme, "Resolve managed or system Java automatically.");
                }
                JavaSource::Managed { major } => {
                    ui.add(
                        egui::DragValue::new(major)
                            .range(8..=64)
                            .speed(1)
                            .suffix(" major"),
                    );
                }
                JavaSource::Manual { executable } => {
                    ui.add(
                        egui::TextEdit::singleline(executable)
                            .desired_width(320.0)
                            .hint_text("/path/to/java or JAVA_HOME"),
                    );
                }
            }
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new("Default JVM arguments")
                .size(12.0)
                .color(theme.text_secondary),
        );
        ui.add(
            egui::TextEdit::multiline(&mut state.settings_default_jvm_args)
                .desired_width(f32::INFINITY)
                .desired_rows(2)
                .hint_text("one argument per line"),
        );
        ui.add_space(6.0);
        if theme.button(ui, "Save preferences", true, true).clicked() {
            let mut prefs: LauncherPrefs = state.prefs.clone();
            prefs.default_memory_mb = state.settings_default_memory.max(256);
            prefs.default_java = state.settings_default_java.clone();
            prefs.default_jvm_args = state
                .settings_default_jvm_args
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect();
            match state.save_prefs(prefs) {
                Ok(()) => state.notify_success("Preferences saved", None),
                Err(err) => state.notify_error("Could not save preferences", err),
            }
        }
    });

    ui.add_space(12.0);

    // ----- Java options ------------------------------------------------------
    theme.card().show(ui, |ui| {
        theme.section_heading(ui, "Java options");
        ui.add_space(4.0);
        muted(
            ui,
            &theme,
            "Per-profile overrides live on the Profiles page. Auto uses a managed runtime when present, otherwise JAVA_HOME or java on PATH.",
        );
        ui.add_space(6.0);
        let paths = state.paths.clone();
        let runtimes = list_managed_runtimes(&paths);
        if runtimes.is_empty() {
            muted(
                ui,
                &theme,
                &format!(
                    "No managed runtimes detected under {}",
                    paths.runtimes_dir.display()
                ),
            );
        } else {
            for runtime in runtimes {
                ui.horizontal(|ui| {
                    theme.badge(ui, "Managed", theme.accent_end);
                    ui.label(
                        RichText::new(runtime.display().to_string())
                            .monospace()
                            .size(12.0)
                            .color(theme.text),
                    );
                });
            }
        }
        ui.add_space(4.0);
        match system_java_path() {
            Some(path) => theme.field_row(ui, "System Java fallback", &path.display().to_string()),
            None => theme.field_row(ui, "System Java fallback", "not found (JAVA_HOME/PATH)"),
        }
    });

    ui.add_space(12.0);

    // ----- appearance --------------------------------------------------------
    appearance_section(ui, state);
}

fn appearance_section(ui: &mut Ui, state: &mut AppState) {
    let theme = state.theme;
    theme.card().show(ui, |ui| {
        theme.section_heading(ui, "Appearance");
        ui.add_space(4.0);
        muted(
            ui,
            &theme,
            "Pick a built-in or custom theme. Cards switch the launcher instantly; Save persists the active theme and writes it to the selected profile's sync payload.",
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new("Theme gallery")
                .size(14.0)
                .strong()
                .color(theme.text),
        );
        ui.add_space(4.0);
        let active_id = state.client_theme.id.clone();
        let themes: Vec<CoreTheme> = builtin_themes()
            .into_iter()
            .chain(state.custom_themes.clone())
            .collect();
        let mut selected: Option<CoreTheme> = None;
        ui.horizontal_wrapped(|ui| {
            for candidate in &themes {
                let is_active = candidate.id == active_id;
                if theme_preview_card(ui, &theme, candidate, is_active).clicked() {
                    selected = Some(candidate.clone());
                }
            }
        });
        if let Some(next) = selected {
            if let Err(err) = state.select_theme(next) {
                state.notify_error("Could not switch theme", err);
            }
        }

        ui.add_space(12.0);
        theme.divider(ui);
        ui.add_space(12.0);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Edit active theme")
                    .size(16.0)
                    .strong()
                    .color(theme.text),
            );
            if state.client_theme.is_builtin() {
                theme.badge(ui, "Built-in", theme.accent_end);
            } else {
                theme.badge(ui, "Custom", theme.success);
            }
            if state.selected_profile.is_none() {
                theme.badge(ui, "No profile selected", theme.text_secondary);
            } else if state.selected_profile().is_some_and(|p| p.locked) {
                theme.badge(ui, "Profile locked", theme.warning);
            }
        });
        muted(
            ui,
            &theme,
            "Edit the name and semantic hex colors (#rrggbb). Saving edits made to a built-in creates a custom copy.",
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Name").color(theme.text_secondary));
            ui.add(
                egui::TextEdit::singleline(&mut state.client_theme.name)
                    .desired_width(320.0)
                    .hint_text("Theme name"),
            );
        });
        ui.add_space(4.0);
        ui.columns(2, |columns| {
            let colors = &mut state.client_theme.colors;
            color_edit(
                &mut columns[0],
                &theme,
                "Background",
                &mut colors.background,
            );
            color_edit(&mut columns[0], &theme, "Sidebar", &mut colors.sidebar);
            color_edit(&mut columns[0], &theme, "Card", &mut colors.card);
            color_edit(&mut columns[0], &theme, "Elevated", &mut colors.elevated);
            color_edit(&mut columns[0], &theme, "Text", &mut colors.text);
            color_edit(
                &mut columns[0],
                &theme,
                "Text secondary",
                &mut colors.text_secondary,
            );
            color_edit(&mut columns[0], &theme, "Border", &mut colors.border);
            color_edit(
                &mut columns[0],
                &theme,
                "Accent start",
                &mut colors.accent_start,
            );
            color_edit(
                &mut columns[1],
                &theme,
                "Accent end",
                &mut colors.accent_end,
            );
            color_edit(&mut columns[1], &theme, "Hover", &mut colors.hover);
            color_edit(&mut columns[1], &theme, "Focus", &mut colors.focus);
            color_edit(&mut columns[1], &theme, "Selection", &mut colors.selection);
            color_edit(&mut columns[1], &theme, "Success", &mut colors.success);
            color_edit(&mut columns[1], &theme, "Warning", &mut colors.warning);
            color_edit(&mut columns[1], &theme, "Error", &mut colors.error);
        });
        ui.add_space(6.0);
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().min(260.0), 6.0),
            Sense::hover(),
        );
        theme.gradient_rect(ui.painter(), rect, 3.0);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if theme.button(ui, "Create custom theme", false, true).clicked() {
                state.create_custom_theme();
                state.notify_success(
                    "Custom theme created",
                    Some("Edit the name and colors, then Save to keep it.".to_string()),
                );
            }
            if theme.button(ui, "Save theme", true, true).clicked() {
                let has_profile = state.selected_profile.is_some();
                match state.save_theme() {
                    Ok(()) => state.notify_success(
                        "Theme saved",
                        Some(if has_profile {
                            "Persisted and synced to the active profile".to_string()
                        } else {
                            "Active theme persisted".to_string()
                        }),
                    ),
                    Err(err) => state.notify_error("Could not save theme", err),
                }
            }
            if theme.button(ui, "Reset to Classic", false, true).clicked() {
                match state.select_theme(classic()) {
                    Ok(()) => state.notify_success("Reset to Classic", None),
                    Err(err) => state.notify_error("Could not reset theme", err),
                }
            }
        });
        ui.add_space(10.0);
        theme.divider(ui);
        ui.add_space(10.0);
        ui.label(
            RichText::new("Import / export theme JSON")
                .size(14.0)
                .strong()
                .color(theme.text),
        );
        muted(
            ui,
            &theme,
            "Format `vesper-theme`, version 1. Imported themes are added to custom themes.",
        );
        ui.add(
            egui::TextEdit::multiline(&mut state.theme_io)
                .desired_width(f32::INFINITY)
                .desired_rows(4)
                .hint_text(r#"{"format":"vesper-theme","version":1,"theme":{...}}"#),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if theme.button(ui, "Export JSON", false, true).clicked() {
                match export_theme_json(&state.client_theme) {
                    Ok(json) => {
                        state.theme_io = json.clone();
                        ui.ctx().copy_text(json);
                        state.notify_success(
                            "Theme exported",
                            Some("JSON written to the field and clipboard".to_string()),
                        );
                    }
                    Err(err) => state.notify_error("Could not export theme", err),
                }
            }
            if theme.button(ui, "Import JSON", true, true).clicked() {
                let json = state.theme_io.clone();
                if json.trim().is_empty() {
                    state.notify_error(
                        "Nothing to import",
                        "Paste a vesper-theme JSON document first.",
                    );
                } else {
                    match state.import_theme(&json) {
                        Ok(()) => state.notify_success(
                            "Theme imported",
                            Some("Added to custom themes and activated".to_string()),
                        ),
                        Err(err) => state.notify_error("Could not import theme", err),
                    }
                }
            }
        });
    });
}

fn theme_preview_card(
    ui: &mut Ui,
    ui_theme: &Theme,
    candidate: &CoreTheme,
    active: bool,
) -> Response {
    let preview = Theme::from_core(candidate);
    let frame = Frame::new()
        .fill(preview.background)
        .stroke(Stroke::new(
            if active { 2.0 } else { 1.0 },
            if active {
                ui_theme.accent_start
            } else {
                ui_theme.border_color
            },
        ))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(10));
    let inner = frame.show(ui, |ui| {
        ui.set_width(176.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&candidate.name)
                    .size(13.0)
                    .strong()
                    .color(preview.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if active {
                    ui.label(
                        RichText::new("Active")
                            .size(10.0)
                            .strong()
                            .color(preview.accent_end),
                    );
                } else if candidate.is_builtin() {
                    ui.label(
                        RichText::new("Built-in")
                            .size(10.0)
                            .color(preview.text_secondary),
                    );
                } else {
                    ui.label(
                        RichText::new("Custom")
                            .size(10.0)
                            .color(preview.text_secondary),
                    );
                }
            });
        });
        ui.add_space(4.0);
        if active {
            let (bar, _) = ui.allocate_exact_size(egui::vec2(176.0, 3.0), Sense::hover());
            preview.gradient_rect(ui.painter(), bar, 1.5);
            ui.add_space(3.0);
        }
        let (rect, _) = ui.allocate_exact_size(egui::vec2(176.0, 68.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(6), preview.background);
        painter.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0, preview.border_color),
            StrokeKind::Inside,
        );
        let sidebar = egui::Rect::from_min_size(
            rect.min + egui::vec2(6.0, 6.0),
            egui::vec2(34.0, rect.height() - 12.0),
        );
        painter.rect_filled(sidebar, CornerRadius::same(4), preview.sidebar);
        let nav = egui::Rect::from_min_size(
            sidebar.min + egui::vec2(5.0, 8.0),
            egui::vec2(24.0, 6.0),
        );
        preview.gradient_rect(painter, nav, 3.0);
        let nav_rest = egui::Rect::from_min_size(
            sidebar.min + egui::vec2(5.0, 20.0),
            egui::vec2(18.0, 4.0),
        );
        painter.rect_filled(nav_rest, CornerRadius::same(2), preview.text_secondary);
        let card = egui::Rect::from_min_size(
            rect.min + egui::vec2(48.0, 8.0),
            egui::vec2(rect.width() - 58.0, 30.0),
        );
        painter.rect_filled(card, CornerRadius::same(4), preview.card_bg);
        painter.rect_stroke(
            card,
            CornerRadius::same(4),
            Stroke::new(1.0, preview.border_color),
            StrokeKind::Inside,
        );
        let title_line = egui::Rect::from_min_size(
            card.min + egui::vec2(6.0, 7.0),
            egui::vec2(60.0, 4.0),
        );
        painter.rect_filled(title_line, CornerRadius::same(2), preview.text);
        let text_line = egui::Rect::from_min_size(
            card.min + egui::vec2(6.0, 16.0),
            egui::vec2(42.0, 3.0),
        );
        painter.rect_filled(text_line, CornerRadius::same(2), preview.text_secondary);
        let button = egui::Rect::from_min_size(
            rect.min + egui::vec2(48.0, 44.0),
            egui::vec2(64.0, 14.0),
        );
        preview.gradient_rect(painter, button, 4.0);
        let chip = egui::Rect::from_min_size(
            rect.min + egui::vec2(118.0, 47.0),
            egui::vec2(18.0, 8.0),
        );
        painter.rect_filled(chip, CornerRadius::same(3), preview.elevated);
        for (index, color) in [preview.success, preview.warning, preview.error]
            .into_iter()
            .enumerate()
        {
            let center = rect.min
                + egui::vec2(rect.width() - 12.0 - index as f32 * 9.0, 17.0);
            painter.circle_filled(center, 3.0, color);
        }
    });
    let response = ui.interact(
        inner.response.rect,
        ui.scope_id()
            .with(("theme_preview", candidate.id.as_str())),
        Sense::click(),
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn color_edit(ui: &mut Ui, theme: &Theme, label: &str, value: &mut String) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .size(12.0)
                .color(theme.text_secondary),
        );
        ui.add(
            egui::TextEdit::singleline(value)
                .desired_width(110.0)
                .hint_text("#rrggbb"),
        );
        if let Some(color) = parse_hex_color(value) {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), color);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0, theme.border_color),
                StrokeKind::Inside,
            );
        } else {
            error_line(ui, theme, "invalid hex");
        }
    });
}

fn list_managed_runtimes(paths: &Paths) -> Vec<PathBuf> {
    let exe = platform::current_os().java_exe();
    let mut found = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&paths.runtimes_dir) {
        for entry in entries.flatten() {
            let dir = entry.path();
            if dir.is_dir() && dir.join("bin").join(exe).is_file() {
                found.push(dir);
            }
        }
    }
    found.sort();
    found
}

fn system_java_path() -> Option<PathBuf> {
    let exe = platform::current_os().java_exe();
    if let Some(java_home) = std::env::var_os("JAVA_HOME") {
        let candidate = Path::new(&java_home).join("bin").join(exe);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(exe);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
