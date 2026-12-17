//! Transient toast notifications rendered over the launcher shell. Toasts use
//! the existing notify queue, slide in from the right and auto-dismiss.

use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Area, Context, CornerRadius, Frame, Id, Label, Layout, Margin, Order, RichText,
    Sense, Shadow, Stroke, StrokeKind, Ui,
};

use crate::state::{AppState, BannerKind};
use crate::theme::{Theme, mix};
use crate::ui::anim;

const TOAST_MAX_WIDTH: f32 = 360.0;

fn accent_color(theme: &Theme, kind: BannerKind) -> egui::Color32 {
    match kind {
        BannerKind::Info => theme.text_secondary,
        BannerKind::Success => theme.success,
        BannerKind::Downloading => theme.accent_start,
        BannerKind::Running => theme.accent_end,
        BannerKind::Failed => theme.error,
    }
}

/// Render active toasts and prune expired ones. Call once per frame after the
/// main panels so toasts paint on top.
pub fn show(ctx: &Context, state: &mut AppState) {
    if state.toasts.is_empty() {
        return;
    }
    let reduced = state.animations().reduced();
    let now = Instant::now();
    state.toasts.retain_mut(|toast| {
        if toast.closing.is_none() && now >= toast.expires {
            if reduced {
                return false;
            }
            toast.closing = Some(now);
        }
        if toast.closing.is_some() && reduced {
            return false;
        }
        if let Some(closing) = toast.closing
            && now.duration_since(closing) >= Duration::from_millis(200)
        {
            return false;
        }
        true
    });
    if state.toasts.is_empty() {
        return;
    }
    ctx.request_repaint_after(Duration::from_millis(50));

    let theme = state.theme;
    let toasts = state.toasts.clone();
    let screen_width = ctx.content_rect().width();
    let max_width = (screen_width - 32.0).clamp(220.0, TOAST_MAX_WIDTH);
    let mut dismissed = Vec::new();

    Area::new(Id::unique("vesper_toasts"))
        .order(Order::Foreground)
        .anchor(Align2::RIGHT_TOP, [-16.0, 16.0])
        .interactable(true)
        .show(ctx, |ui| {
            ui.set_max_width(max_width);
            ui.with_layout(Layout::top_down(Align::RIGHT), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for toast in &toasts {
                    if toast_card(ui, &theme, toast, max_width) {
                        dismissed.push(toast.id);
                    }
                }
            });
        });

    for id in dismissed {
        state.dismiss_toast(id);
    }
}

fn toast_card(ui: &mut Ui, theme: &Theme, toast: &crate::state::Toast, max_width: f32) -> bool {
    let accent = accent_color(theme, toast.kind);
    let ctx = ui.ctx().clone();
    let anim_id = Id::unique(("vesper_toast_anim", toast.id));
    let progress = if toast.closing.is_some() {
        anim::animate_bool(&ctx, anim_id, false, 0.18)
    } else {
        anim::enter_progress(&ctx, anim_id, anim::QUICK_TIME)
    };
    let mut clicked = false;

    ui.push_id(("toast", toast.id), |ui| {
        let layer = ui.layer_id();
        let start = anim::layer_start(&ctx, layer);
        let response = ui
            .scope(|ui| {
                ui.multiply_opacity(progress.max(0.02));
                ui.set_width(max_width);
                let frame = Frame::new()
                    .fill(theme.card_bg)
                    .stroke(Stroke::new(1.0, mix(theme.card_bg, accent, 0.65)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin {
                        left: 18,
                        right: 12,
                        top: 10,
                        bottom: 10,
                    })
                    .shadow(Shadow {
                        offset: [0, 4],
                        blur: 14,
                        spread: 0,
                        color: theme.shadow_color(),
                    });
                let inner = frame.show(ui, |ui| {
                    ui.set_max_width((max_width - 30.0).max(120.0));
                    ui.add(
                        Label::new(
                            RichText::new(&toast.title)
                                .size(14.0)
                                .strong()
                                .color(theme.text),
                        )
                        .wrap(),
                    );
                    if let Some(detail) = &toast.detail
                        && !detail.trim().is_empty()
                    {
                        ui.add(
                            Label::new(
                                RichText::new(detail).size(12.0).color(theme.text_secondary),
                            )
                            .wrap(),
                        );
                    }
                });
                let rect = inner.response.rect;
                let painter = ui.painter();
                let bar = egui::Rect::from_min_size(
                    egui::pos2(rect.left() + 7.0, rect.top() + 9.0),
                    egui::vec2(3.0, (rect.height() - 18.0).max(4.0)),
                );
                painter.rect_filled(bar, CornerRadius::same(2), accent);
                let click = ui.interact(rect, ui.scope_id().with("toast_click"), Sense::click());
                if click.has_focus() {
                    painter.rect_stroke(
                        rect,
                        CornerRadius::same(10),
                        Stroke::new(2.0, theme.focus),
                        StrokeKind::Inside,
                    );
                }
                click.on_hover_cursor(egui::CursorIcon::PointingHand)
            })
            .inner;
        let end = anim::layer_end(&ctx, layer);
        anim::translate_shapes(
            &ctx,
            layer,
            start,
            end,
            egui::vec2((1.0 - progress) * 36.0, 0.0),
        );
        if response.clicked() {
            clicked = true;
        }
    });

    clicked
}
