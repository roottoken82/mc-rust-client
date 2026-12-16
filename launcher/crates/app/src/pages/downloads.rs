//! Downloads page: live progress bars for download jobs with cancellation and
//! completed-job cleanup.

use egui::{Align, Layout, RichText, Ui};

use crate::pages::{muted, page_header};
use crate::state::{AppState, JobState, job_abortable, job_fraction};
use crate::theme::{Theme, format_bytes};

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let theme = state.theme;
    page_header(
        ui,
        &theme,
        "Downloads",
        Some("Live progress for game, asset, mod and modpack downloads."),
    );

    let jobs = state.download_jobs.clone();
    let active_count = jobs
        .iter()
        .filter(|job| matches!(job.state, JobState::Running))
        .count();
    let finished_count = jobs.len().saturating_sub(active_count);

    theme.card().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{active_count} active · {finished_count} finished"))
                    .size(14.0)
                    .strong()
                    .color(theme.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme
                    .button(ui, "Clear finished", false, finished_count > 0)
                    .clicked()
                {
                    state.clear_finished_jobs();
                }
            });
        });
    });

    ui.add_space(12.0);

    if jobs.is_empty() {
        theme.card().show(ui, |ui| {
            muted(
                ui,
                &theme,
                "No download jobs yet. Launching a profile or installing a mod or modpack creates jobs here.",
            );
        });
        return;
    }

    for job in &jobs {
        job_card(ui, &theme, job, state);
        ui.add_space(10.0);
    }
}

fn job_card(ui: &mut Ui, theme: &Theme, job: &crate::state::DownloadJob, state: &mut AppState) {
    egui::Frame::new()
        .fill(theme.surface)
        .stroke(egui::Stroke::new(1.0, theme.border()))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&job.label)
                            .size(14.0)
                            .strong()
                            .color(theme.text),
                    );
                    muted(ui, theme, &job.dest.display().to_string());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if job_abortable(job) && theme.button(ui, "Cancel", false, true).clicked() {
                        state.cancel_job(job.id);
                    }
                    let (label, color) = match &job.state {
                        JobState::Running => ("Downloading", theme.primary),
                        JobState::Done => ("Done", theme.accent),
                        JobState::Failed(_) => ("Failed", theme.primary),
                        JobState::Canceled => ("Canceled", theme.secondary),
                    };
                    theme.badge(ui, label, color);
                });
            });

            ui.add_space(6.0);
            let downloaded = format_bytes(job.progress.downloaded);
            match job_fraction(job) {
                Some(fraction) => {
                    let total = job.progress.total.unwrap_or(0);
                    let text = format!(
                        "{downloaded} / {} ({:.0}%)",
                        format_bytes(total),
                        fraction.clamp(0.0, 1.0) * 100.0
                    );
                    ui.add(
                        egui::ProgressBar::new(fraction.clamp(0.0, 1.0))
                            .desired_width(ui.available_width())
                            .fill(theme.primary)
                            .text(text),
                    );
                }
                None => {
                    ui.horizontal(|ui| {
                        if matches!(job.state, JobState::Running) {
                            ui.spinner();
                            muted(ui, theme, &format!("{downloaded} downloaded"));
                        } else if job.progress.downloaded > 0 {
                            muted(ui, theme, &format!("{downloaded} downloaded"));
                        } else {
                            muted(ui, theme, "Size unknown");
                        }
                    });
                }
            }

            if let JobState::Failed(reason) = &job.state {
                ui.add_space(4.0);
                ui.label(RichText::new(reason).size(12.0).color(theme.primary));
            }
        });
}
