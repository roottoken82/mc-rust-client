//! Animated confirm dialogs built on egui's modal container.

use egui::{Context, Id, Label, Modal, RichText};

use crate::theme::Theme;
use crate::ui::anim;

/// Outcome of a confirm dialog frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmOutcome {
    Pending,
    Confirmed,
    Canceled,
}

/// Show a centered modal confirmation dialog. The content fades and scales in
/// (instant when reduced motion is active); backdrop clicks and Escape cancel.
pub fn confirm_dialog(
    ctx: &Context,
    theme: &Theme,
    id_salt: &str,
    title: &str,
    body: &str,
    confirm_label: &str,
) -> ConfirmOutcome {
    let modal_id = Id::unique(("vesper_confirm", id_salt));
    let max_width = (ctx.content_rect().width() - 64.0).clamp(220.0, 420.0);
    let mut outcome = ConfirmOutcome::Pending;
    let modal = Modal::new(modal_id)
        .backdrop_color(theme.backdrop_color())
        .frame(theme.modal_frame());
    let response = modal.show(ctx, |ui| {
        ui.set_width(max_width);
        anim::animated_popup_content(ui, modal_id.with("content"), |ui| {
            ui.label(RichText::new(title).size(18.0).strong().color(theme.text));
            ui.add_space(4.0);
            ui.add(Label::new(RichText::new(body).size(13.0).color(theme.text_secondary)).wrap());
            ui.add_space(14.0);
            ui.horizontal_wrapped(|ui| {
                if theme.button(ui, "Cancel", false, true).clicked() {
                    outcome = ConfirmOutcome::Canceled;
                }
                if theme.button(ui, confirm_label, true, true).clicked() {
                    outcome = ConfirmOutcome::Confirmed;
                }
            });
        });
    });
    if outcome == ConfirmOutcome::Pending && response.should_close() {
        outcome = ConfirmOutcome::Canceled;
    }
    outcome
}
