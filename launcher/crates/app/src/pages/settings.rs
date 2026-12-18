//! Settings page: appearance theme gallery/editor, launcher preferences,
//! data-directory mode and Java runtime options.

use std::path::{Path, PathBuf};

use egui::{
    Align, ComboBox, CornerRadius, CursorIcon, Frame, Layout, Margin, Response, RichText, Sense,
    Stroke, StrokeKind, Ui,
};
use platform::Paths;
use rosty_core::model::JavaSource;
use rosty_core::theme::{Theme as CoreTheme, builtin_themes, classic};

use crate::pages::{muted, page_header};
use crate::state::{AppState, DataDirPref, LauncherPrefs};
use crate::theme::Theme;
use crate::ui::anim;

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
        ui.horizontal_wrapped(|ui| {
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
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Custom path").color(theme.text_secondary));
                ui.add(
                    egui::TextEdit::singleline(&mut state.settings_custom_dir)
                        .desired_width(320.0)
                        .hint_text("/path/to/rosty-data"),
                );
            });
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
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
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Default memory for new profiles").color(theme.text_secondary));
            ui.add(
                egui::DragValue::new(&mut state.settings_default_memory)
                    .range(512..=65536)
                    .speed(64)
                    .suffix(" MB"),
            );
        });
        ui.horizontal_wrapped(|ui| {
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
                    anim::animated_popup_content(
                        ui,
                        egui::Id::unique("settings_java_kind_popup"),
                        |ui| {
                            ui.selectable_value(&mut kind, 0, "Auto");
                            ui.selectable_value(&mut kind, 1, "Managed major");
                            ui.selectable_value(&mut kind, 2, "Manual executable");
                        },
                    );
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
                JavaSource::Auto => {}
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
        if matches!(state.settings_default_java, JavaSource::Auto) {
            muted(ui, &theme, "Resolve managed or system Java automatically.");
        }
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

    // ----- motion ------------------------------------------------------------
    theme.card().show(ui, |ui| {
        theme.section_heading(ui, "Motion");
        ui.add_space(4.0);
        let mut reduced = state.prefs.reduce_motion;
        if ui
            .checkbox(&mut reduced, "Reduce motion (disable animations)")
            .changed()
            && let Err(err) = state.set_reduce_motion(reduced)
        {
            state.notify_error("Could not save motion preference", err);
        }
        muted(
            ui,
            &theme,
            "Disables hover scaling, page transitions, animated sidebar/gradients, progress easing, toast motion, dropdown/dialog transitions, skeleton shimmer and smooth scrolling.",
        );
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
            "Pick one of the 10 built-in themes. Cards switch the launcher instantly and the active theme is remembered.",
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
        let themes: Vec<CoreTheme> = builtin_themes();
        let mut selected: Option<CoreTheme> = None;
        crate::ui::card_grid(ui, 196.0, 5, &themes, |ui, _, candidate| {
            let is_active = candidate.id == active_id;
            if theme_preview_card(ui, &theme, candidate, is_active).clicked() {
                selected = Some(candidate.clone());
            }
        });
        if let Some(next) = selected
            && let Err(err) = state.select_theme(next)
        {
            state.notify_error("Could not switch theme", err);
        }

        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            theme.badge(ui, "Active theme", theme.accent_end);
            ui.label(
                RichText::new(state.client_theme.name.clone())
                    .size(13.0)
                    .strong()
                    .color(theme.text),
            );
            if state.selected_profile.is_none() {
                theme.badge(ui, "No profile selected", theme.text_secondary);
            } else if state.selected_profile().is_some_and(|p| p.locked) {
                theme.badge(ui, "Profile locked", theme.warning);
            }
            if theme.button(ui, "Reset to Classic", false, true).clicked() {
                match state.select_theme(classic()) {
                    Ok(()) => state.notify_success("Reset to Classic", None),
                    Err(err) => state.notify_error("Could not reset theme", err),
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
    let ctx = ui.ctx().clone();
    let layer = ui.layer_id();
    let start = anim::layer_start(&ctx, layer);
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
        let width = ui.available_width().clamp(64.0, 176.0);
        // Fixed-height header keeps every preview card the same height.
        ui.allocate_ui_with_layout(
            egui::vec2(width, 18.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.add_sized(
                    egui::vec2((width - 64.0).max(24.0), 18.0),
                    egui::Label::new(
                        RichText::new(&candidate.name)
                            .size(13.0)
                            .strong()
                            .color(preview.text),
                    )
                    .truncate(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if active {
                        Frame::new()
                            .fill(preview.selection)
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(Margin::symmetric(4, 1))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("Active")
                                        .size(10.0)
                                        .strong()
                                        .color(preview.selection_text()),
                                );
                            });
                    } else {
                        ui.label(
                            RichText::new("Built-in")
                                .size(10.0)
                                .color(preview.text_secondary),
                        );
                    }
                });
            },
        );
        ui.add_space(4.0);
        // Reserve the accent bar height for every card so active and inactive
        // previews stay identical in size.
        let (bar, _) = ui.allocate_exact_size(egui::vec2(width, 3.0), Sense::hover());
        if active {
            preview.gradient_rect(ui.painter(), bar, 1.5);
        }
        ui.add_space(3.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 68.0), Sense::hover());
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
        let nav =
            egui::Rect::from_min_size(sidebar.min + egui::vec2(5.0, 8.0), egui::vec2(24.0, 6.0));
        preview.gradient_rect(painter, nav, 3.0);
        let nav_rest =
            egui::Rect::from_min_size(sidebar.min + egui::vec2(5.0, 20.0), egui::vec2(18.0, 4.0));
        painter.rect_filled(nav_rest, CornerRadius::same(2), preview.text_secondary);
        let card = egui::Rect::from_min_size(
            rect.min + egui::vec2(48.0, 8.0),
            egui::vec2((rect.width() - 58.0).max(24.0), 30.0),
        );
        painter.rect_filled(card, CornerRadius::same(4), preview.card_bg);
        painter.rect_stroke(
            card,
            CornerRadius::same(4),
            Stroke::new(1.0, preview.border_color),
            StrokeKind::Inside,
        );
        let title_line =
            egui::Rect::from_min_size(card.min + egui::vec2(6.0, 7.0), egui::vec2(60.0, 4.0));
        painter.rect_filled(title_line, CornerRadius::same(2), preview.text);
        let text_line =
            egui::Rect::from_min_size(card.min + egui::vec2(6.0, 16.0), egui::vec2(42.0, 3.0));
        painter.rect_filled(text_line, CornerRadius::same(2), preview.text_secondary);
        let button_width = (rect.width() - 112.0).clamp(24.0, 64.0);
        let button = egui::Rect::from_min_size(
            rect.min + egui::vec2(48.0, 44.0),
            egui::vec2(button_width, 14.0),
        );
        preview.gradient_rect(painter, button, 4.0);
        let chip = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 58.0, rect.top() + 47.0),
            egui::vec2(18.0, 8.0),
        );
        painter.rect_filled(chip, CornerRadius::same(3), preview.elevated);
        for (index, color) in [preview.success, preview.warning, preview.error]
            .into_iter()
            .enumerate()
        {
            let center = rect.min + egui::vec2(rect.width() - 12.0 - index as f32 * 9.0, 17.0);
            painter.circle_filled(center, 3.0, color);
        }
    });
    let response = ui.interact(
        inner.response.rect,
        ui.scope_id().with(("theme_preview", candidate.id.as_str())),
        Sense::click(),
    );
    let end = anim::layer_end(&ctx, layer);
    let scale = anim::hover_scale(
        &ctx,
        response.id.with("hover_scale"),
        response.hovered(),
        0.03,
    );
    anim::scale_shapes(&ctx, layer, start, end, inner.response.rect, scale);
    if response.has_focus() {
        ui.painter().rect_stroke(
            inner.response.rect.expand(2.0),
            CornerRadius::same(12),
            Stroke::new(2.0, ui_theme.focus),
            StrokeKind::Inside,
        );
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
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
