//! Skeleton placeholders shown while downloads, manifest fetches or mod
//! searches are in flight.

use egui::{Color32, CornerRadius, Id, Sense, Ui, vec2};

use crate::theme::{Theme, mix};
use crate::ui::anim;

/// Pulsing placeholder color derived purely from theme tokens.
fn pulse_color(ui: &Ui, theme: &Theme) -> Color32 {
    let pulse = anim::skeleton_pulse(ui.ctx());
    let low = theme.soft(theme.text_secondary, 0.10);
    let high = theme.soft(theme.text_secondary, 0.22);
    mix(low, high, pulse)
}

/// Rounded skeleton block with explicit size.
pub fn block(ui: &mut Ui, theme: &Theme, width: f32, height: f32, radius: f32) {
    let width = width.min(ui.available_width()).max(0.0);
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let color = pulse_color(ui, theme);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius.round() as u8), color);
}

/// Skeleton text line that never exceeds the available width.
pub fn line(ui: &mut Ui, theme: &Theme, width: f32, height: f32) {
    block(ui, theme, width, height, 4.0);
}

/// Placeholder card matching the mod search result row shape.
pub fn mod_card(ui: &mut Ui, theme: &Theme, index: usize) {
    let id = Id::unique(("skeleton_mod", index));
    ui.push_id(id, |ui| {
        let frame = egui::Frame::new()
            .fill(theme.card_bg)
            .stroke(egui::Stroke::new(1.0, theme.border()))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(10));
        frame.show(ui, |ui| {
            let width = ui.available_width();
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    line(ui, theme, (width * 0.34).clamp(90.0, 200.0), 14.0);
                    ui.add_space(2.0);
                    line(ui, theme, (width * 0.72).clamp(120.0, 420.0), 10.0);
                    ui.add_space(2.0);
                    line(ui, theme, (width * 0.22).clamp(60.0, 140.0), 9.0);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    block(ui, theme, 78.0, 32.0, 8.0);
                });
            });
        });
    });
}

/// Placeholder card matching a downloads job row shape.
pub fn download_card(ui: &mut Ui, theme: &Theme, index: usize) {
    let id = Id::unique(("skeleton_download", index));
    ui.push_id(id, |ui| {
        let frame = egui::Frame::new()
            .fill(theme.card_bg)
            .stroke(egui::Stroke::new(1.0, theme.border()))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(12));
        frame.show(ui, |ui| {
            let width = ui.available_width();
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    line(ui, theme, (width * 0.32).clamp(90.0, 220.0), 14.0);
                    ui.add_space(2.0);
                    line(ui, theme, (width * 0.55).clamp(120.0, 360.0), 10.0);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    block(ui, theme, 72.0, 22.0, 6.0);
                });
            });
            ui.add_space(8.0);
            block(ui, theme, width, 20.0, 6.0);
        });
    });
}

/// Indeterminate progress skeleton bar.
pub fn progress_bar(ui: &mut Ui, theme: &Theme) {
    let width = ui.available_width();
    block(ui, theme, width, 10.0, 5.0);
}
