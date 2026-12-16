//! Settings page: design theme palette, in-game sync theme, launcher
//! preferences, data-directory mode and Java runtime options.

use std::path::{Path, PathBuf};

use egui::{ComboBox, RichText, Ui};
use platform::Paths;
use vesper_core::model::JavaSource;
use vesper_core::sync::ThemeSettings;

use crate::pages::{error_line, muted, page_header};
use crate::state::{AppState, DataDirPref, LauncherPrefs};
use crate::theme::{Theme, color_swatch, is_valid_hex_color, parse_hex_color};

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
                ui.label(RichText::new("Custom path").color(theme.secondary));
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
            ui.label(RichText::new("Default memory for new profiles").color(theme.secondary));
            ui.add(
                egui::DragValue::new(&mut state.settings_default_memory)
                    .range(512..=65536)
                    .speed(64)
                    .suffix(" MB"),
            );
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Default Java for new profiles").color(theme.secondary));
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
                .color(theme.secondary),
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
                    theme.badge(ui, "Managed", theme.accent);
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

    // ----- theme -------------------------------------------------------------
    theme.card().show(ui, |ui| {
        theme.section_heading(ui, "Theme colors");
        ui.add_space(4.0);
        muted(
            ui,
            &theme,
            "Design system palette used across the launcher (also the default in-game sync theme).",
        );
        ui.add_space(6.0);
        color_swatch(ui, theme.background, "Background  #10121B");
        color_swatch(ui, theme.surface, "Surface     #191D2B");
        color_swatch(ui, theme.primary, "Primary     #8B5CF6");
        color_swatch(ui, theme.accent, "Accent      #22D3EE");
        color_swatch(ui, theme.text, "Text        #F1F5F9");
        color_swatch(ui, theme.secondary, "Secondary   #94A3B8");

        ui.add_space(10.0);
        theme.divider(ui);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("In-game theme for active profile")
                    .size(15.0)
                    .strong()
                    .color(theme.text),
            );
            if state.selected_profile.is_none() {
                theme.badge(ui, "No profile selected", theme.secondary);
            } else if state.selected_profile().is_some_and(|p| p.locked) {
                theme.badge(ui, "Locked", theme.primary);
            }
        });
        muted(
            ui,
            &theme,
            "Hex colors (#rrggbb) written to the profile's client settings and synced to the mod via vesper-sync.json.",
        );
        ui.add_space(6.0);
        theme_field(ui, &theme, "Background", &mut state.client_theme.background);
        theme_field(ui, &theme, "Surface", &mut state.client_theme.surface);
        theme_field(ui, &theme, "Primary", &mut state.client_theme.primary);
        theme_field(ui, &theme, "Accent", &mut state.client_theme.accent);
        theme_field(ui, &theme, "Text", &mut state.client_theme.text);
        theme_field(
            ui,
            &theme,
            "Text secondary",
            &mut state.client_theme.text_secondary,
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let can_save = state.selected_profile.is_some();
            if theme.button(ui, "Save theme to profile", true, can_save).clicked() {
                if let Err(err) = validate_theme(&state.client_theme) {
                    state.notify_error("Invalid theme colors", err);
                } else {
                    let next = state.client_theme.clone();
                    match state.save_client_theme(&next) {
                        Ok(()) => state.notify_success(
                            "In-game theme saved",
                            Some("Written to profile client settings".to_string()),
                        ),
                        Err(err) => state.notify_error("Could not save theme", err),
                    }
                }
            }
            if theme.button(ui, "Reset to palette", false, true).clicked() {
                state.client_theme = ThemeSettings::default();
                state.notify_success("Theme reset", Some("Design palette restored".to_string()));
            }
        });
    });
}

fn theme_field(ui: &mut Ui, theme: &Theme, label: &str, value: &mut String) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).color(theme.secondary));
        ui.add(
            egui::TextEdit::singleline(value)
                .desired_width(120.0)
                .hint_text("#rrggbb"),
        );
        if let Some(color) = parse_hex_color(value) {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(4), color);
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(4),
                egui::Stroke::new(1.0, theme.border()),
                egui::StrokeKind::Inside,
            );
        } else {
            error_line(ui, theme, "invalid hex");
        }
    });
}

fn validate_theme(settings: &ThemeSettings) -> Result<(), String> {
    let fields = [
        ("background", &settings.background),
        ("surface", &settings.surface),
        ("primary", &settings.primary),
        ("accent", &settings.accent),
        ("text", &settings.text),
        ("text_secondary", &settings.text_secondary),
    ];
    let invalid: Vec<String> = fields
        .iter()
        .filter(|(_, value)| !is_valid_hex_color(value))
        .map(|(name, _)| (*name).to_string())
        .collect();
    if invalid.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "invalid hex color for: {} (expected #rrggbb)",
            invalid.join(", ")
        ))
    }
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
