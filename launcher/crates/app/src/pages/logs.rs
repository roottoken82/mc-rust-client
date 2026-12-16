//! Logs page: tail of the latest launch log with auto-refresh.

use egui::{Align, Layout, RichText, ScrollArea, Ui};

use crate::pages::{error_line, muted, page_header};
use crate::state::AppState;
use crate::theme::format_bytes;

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let theme = state.theme;
    page_header(
        ui,
        &theme,
        "Logs",
        Some("Tail of the latest game launch log (latest.log)."),
    );
    if state.logs_auto_refresh {
        state.refresh_logs(false);
    }

    let log_path = state.paths.logs_dir.join("latest.log");
    theme.card().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("latest.log")
                        .size(15.0)
                        .strong()
                        .color(theme.text),
                );
                muted(ui, &theme, &log_path.display().to_string());
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme.button(ui, "Refresh", false, true).clicked() {
                    state.refresh_logs(true);
                }
                ui.checkbox(&mut state.logs_auto_refresh, "Auto-refresh");
            });
        });

        if let Some(error) = &state.logs_error {
            ui.add_space(6.0);
            error_line(ui, &theme, error);
        }

        ui.add_space(8.0);
        theme.divider(ui);
        ui.add_space(8.0);

        if state.logs_error.is_none() && state.logs_content.is_empty() {
            muted(
                ui,
                &theme,
                "No launch log yet. Launch a profile to create latest.log.",
            );
        } else if state.logs_content.is_empty() {
            muted(ui, &theme, "Log file is empty.");
        } else {
            let bytes = state.logs_content.len();
            muted(
                ui,
                &theme,
                &format!(
                    "Showing tail ({} of latest.log)",
                    format_bytes(bytes as u64)
                ),
            );
            ui.add_space(4.0);
            ScrollArea::both()
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .max_height((ui.available_height() - 8.0).max(160.0))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&state.logs_content)
                                .monospace()
                                .size(12.0)
                                .color(theme.text),
                        )
                        .selectable(true)
                        .extend(),
                    );
                });
        }
    });
}
