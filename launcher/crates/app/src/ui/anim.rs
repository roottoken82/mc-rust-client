//! Motion primitives: the reduced-motion flag, easing functions and helpers
//! built on egui's animation manager. Every animated surface in the launcher
//! routes through these helpers so the "Reduce motion" toggle disables all of
//! them consistently.

use std::time::Duration;

use egui::layers::{LayerId, ShapeIdx};
use egui::style::ScrollAnimation;
use egui::{Context, Event, Id, MouseWheelUnit, Rect, Ui, emath::TSTransform, vec2};

/// Duration for hover/press feedback.
pub const HOVER_TIME: f32 = 0.14;
/// Duration for quick transitions (pages, toasts, popups).
pub const QUICK_TIME: f32 = 0.20;
/// Duration for structural transitions (sidebar width).
pub const SIDEBAR_TIME: f32 = 0.22;
/// Duration for progress interpolation.
pub const PROGRESS_TIME: f32 = 0.28;

/// Whether motion is enabled. Construct from `LauncherPrefs::reduce_motion`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Animations {
    enabled: bool,
}

impl Animations {
    /// Create the flag from the persisted "Reduce motion" preference.
    pub const fn new(reduced: bool) -> Self {
        Self { enabled: !reduced }
    }

    /// Enabled motion flag.
    pub const fn enabled(self) -> bool {
        self.enabled
    }

    /// Reduced-motion flag.
    pub const fn reduced(self) -> bool {
        !self.enabled
    }

    /// Read the flag from the active egui style. `apply_motion` sets
    /// `animation_time` to `0.0` when reduced motion is active.
    pub fn from_ctx(ctx: &Context) -> Self {
        Self {
            enabled: ctx.global_style().animation_time > 0.0,
        }
    }
}

/// Apply global motion settings to egui's styles: smooth scroll while motion
/// is enabled, instant scrolling and zero-duration built-in animations when
/// reduced motion is active.
pub fn apply_motion(ctx: &Context, reduced: bool) {
    let animation_time = if reduced { 0.0 } else { 0.18 };
    let scroll_animation = if reduced {
        ScrollAnimation::none()
    } else {
        ScrollAnimation::default()
    };
    ctx.all_styles_mut(|style| {
        style.animation_time = animation_time;
        style.scroll_animation = scroll_animation;
    });
}

/// When reduced motion is active, bypass egui's wheel smoothing so scrolling
/// is instant. While motion is enabled, egui's built-in smooth scrolling is
/// left intact.
pub fn apply_scroll_input(ctx: &Context) {
    if !Animations::from_ctx(ctx).reduced() {
        return;
    }
    let viewport_height = ctx.content_rect().height();
    ctx.input_mut(|input| {
        let mut delta = egui::Vec2::ZERO;
        for event in &input.events {
            if let Event::MouseWheel {
                unit,
                delta: wheel_delta,
                modifiers,
                ..
            } = event
            {
                if modifiers.command || modifiers.ctrl {
                    continue;
                }
                let mut d = match unit {
                    MouseWheelUnit::Point => *wheel_delta,
                    MouseWheelUnit::Line => *wheel_delta * 40.0,
                    MouseWheelUnit::Page => *wheel_delta * viewport_height,
                };
                if modifiers.shift && !modifiers.alt {
                    d = vec2(d.x + d.y, 0.0);
                } else if modifiers.alt && !modifiers.shift {
                    d = vec2(0.0, d.x + d.y);
                }
                delta += d;
            }
        }
        input.smooth_scroll_delta = delta;
    });
}

/// Cubic ease-out in `0..=1`.
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Cubic ease-in-out in `0..=1`.
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Linear interpolation.
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// Animate a boolean state, or snap immediately when reduced motion is active.
pub fn animate_bool(ctx: &Context, id: Id, value: bool, duration: f32) -> f32 {
    if !Animations::from_ctx(ctx).enabled() {
        return if value { 1.0 } else { 0.0 };
    }
    ctx.animate_bool_with_time_and_easing(id, value, duration, ease_out_cubic)
}

/// Animate a scalar value, or snap immediately when reduced motion is active.
pub fn animate_value(ctx: &Context, id: Id, target: f32, duration: f32) -> f32 {
    if !Animations::from_ctx(ctx).enabled() {
        return target;
    }
    ctx.animate_value_with_time(id, target, duration)
}

/// Hover scale multiplier for an element. Returns `1.0` when reduced motion
/// is active so hover scaling is completely disabled.
pub fn hover_scale(ctx: &Context, id: Id, hovered: bool, grow: f32) -> f32 {
    if !Animations::from_ctx(ctx).enabled() {
        return 1.0;
    }
    let t = animate_bool(ctx, id, hovered, HOVER_TIME);
    1.0 + grow * t
}

/// Priming fade/scale-in progress for transient surfaces (popups, dialogs,
/// toasts). The first frame of a surface primes the animation at zero and
/// subsequent frames ease toward one.
pub fn enter_progress(ctx: &Context, id: Id, duration: f32) -> f32 {
    if !Animations::from_ctx(ctx).enabled() {
        return 1.0;
    }
    let now = ctx.input(|i| i.time);
    let key = id.with("__enter_last");
    let last = ctx
        .data(|d| d.get_temp::<f64>(key))
        .unwrap_or(f64::NEG_INFINITY);
    if now - last > 0.08 {
        let _ = ctx.animate_bool_with_time_and_easing(id, false, 0.0, ease_out_cubic);
    }
    ctx.data_mut(|d| d.insert_temp(key, now));
    animate_bool(ctx, id, true, duration)
}

/// Wrap popup/dropdown contents so they fade and scale in. The content shapes
/// are recorded first, then transformed in-place so input hit-testing stays
/// stable.
pub fn animated_popup_content<R>(
    ui: &mut Ui,
    id: Id,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    let ctx = ui.ctx().clone();
    let progress = enter_progress(&ctx, id, QUICK_TIME);
    let start = layer_start(&ctx, ui.layer_id());
    ctx.request_repaint();
    let response = ui.scope(|ui| {
        ui.multiply_opacity(progress.max(0.05));
        add_contents(ui)
    });
    let end = layer_end(&ctx, ui.layer_id());
    let scale = 0.96 + 0.04 * progress;
    scale_shapes(
        &ctx,
        ui.layer_id(),
        start,
        end,
        response.response.rect,
        scale,
    );
    response.inner
}

/// Current phase in `0..1` for gradient drift. Static when reduced motion is
/// active; requests low-frequency repaints while it runs.
pub fn gradient_phase(ctx: &Context) -> f32 {
    if !Animations::from_ctx(ctx).enabled() {
        return 0.0;
    }
    ctx.request_repaint_after(Duration::from_millis(40));
    let time = ctx.input(|i| i.time) as f32;
    (time * 0.35).fract()
}

/// Pulse in `0..=1` used by skeleton loaders. Static at `0.5` when reduced
/// motion is active.
pub fn skeleton_pulse(ctx: &Context) -> f32 {
    if !Animations::from_ctx(ctx).enabled() {
        return 0.5;
    }
    ctx.request_repaint_after(Duration::from_millis(50));
    let time = ctx.input(|i| i.time) as f32;
    (time * 2.4 + 1.0).sin() * 0.5 + 0.5
}

/// Recorded shape index where a transformed range starts.
pub fn layer_start(ctx: &Context, layer_id: LayerId) -> ShapeIdx {
    ctx.graphics(|g| g.get(layer_id).map_or(ShapeIdx(0), |list| list.next_idx()))
}

/// Recorded shape index where a transformed range ends.
pub fn layer_end(ctx: &Context, layer_id: LayerId) -> ShapeIdx {
    ctx.graphics(|g| g.get(layer_id).map_or(ShapeIdx(0), |list| list.next_idx()))
}

/// Visually scale a range of already-painted shapes around `rect`'s center.
/// When `scale == 1.0` this is a no-op.
pub fn scale_shapes(
    ctx: &Context,
    layer_id: LayerId,
    start: ShapeIdx,
    end: ShapeIdx,
    rect: Rect,
    scale: f32,
) {
    if (scale - 1.0).abs() < 1e-4 || start == end {
        return;
    }
    let center = rect.center();
    let transform = TSTransform::new(center.to_vec2() * (1.0 - scale), scale);
    ctx.graphics_mut(|g| {
        if let Some(list) = g.get_mut(layer_id) {
            list.transform_range(start, end, transform);
        }
    });
}

/// Render `add_contents` in a scope that scales up slightly while hovered.
pub fn hover_scale_scope<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let ctx = ui.ctx().clone();
    let layer_id = ui.layer_id();
    let start = layer_start(&ctx, layer_id);
    let inner = ui.scope(add_contents);
    let end = layer_end(&ctx, layer_id);
    let hovered = ui.rect_contains_pointer(inner.response.rect);
    let scale = hover_scale(&ctx, inner.response.id.with("hover_scale"), hovered, 0.02);
    scale_shapes(&ctx, layer_id, start, end, inner.response.rect, scale);
    inner.inner
}

/// Translate a range of already-painted shapes.
pub fn translate_shapes(
    ctx: &Context,
    layer_id: LayerId,
    start: ShapeIdx,
    end: ShapeIdx,
    delta: egui::Vec2,
) {
    if delta == egui::Vec2::ZERO || start == end {
        return;
    }
    let transform = TSTransform::from_translation(delta);
    ctx.graphics_mut(|g| {
        if let Some(list) = g.get_mut(layer_id) {
            list.transform_range(start, end, transform);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animations_flag_inverts_reduced() {
        let full = Animations::new(false);
        assert!(full.enabled());
        assert!(!full.reduced());
        let reduced = Animations::new(true);
        assert!(!reduced.enabled());
        assert!(reduced.reduced());
    }

    #[test]
    fn easing_endpoints_and_monotonicity() {
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert_eq!(ease_in_out_cubic(0.0), 0.0);
        assert_eq!(ease_in_out_cubic(1.0), 1.0);
        let mut previous = 0.0;
        for step in 1..=20 {
            let t = step as f32 / 20.0;
            let out = ease_out_cubic(t);
            assert!(out >= previous);
            previous = out;
            let mid = ease_in_out_cubic(t);
            assert!((0.0..=1.0).contains(&mid));
        }
        assert_eq!(lerp(2.0, 6.0, 0.25), 3.0);
        assert_eq!(lerp(2.0, 6.0, 2.0), 6.0);
    }
}
