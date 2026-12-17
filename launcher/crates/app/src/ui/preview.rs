//! Proportional preview container shared with the skin-manager 3D preview.
//!
//! The container allocates a logical-point rectangle whose size tracks the
//! available width and viewport, capped by a max size, and invokes a callback
//! with the resolved rect and metrics. Layout uses logical points only;
//! `pixels_per_point` is passed separately so rasterizers can choose texture
//! resolution without changing layout size (DPI-independent layout).

use egui::{Context, Rect, Response, Sense, Ui, Vec2, vec2};

/// Size/geometry passed to a preview renderer via the container callback.
#[derive(Debug, Clone, Copy)]
pub struct PreviewMetrics {
    /// Allocated logical-point rectangle for the preview.
    pub rect: Rect,
    /// Logical size of the preview (`rect.size()`).
    pub size: Vec2,
    /// Requested width/height aspect ratio.
    pub aspect_ratio: f32,
    /// Device pixel ratio, separate from logical layout size.
    pub pixels_per_point: f32,
}

/// Compute a proportional preview size from the available logical width,
/// aspect ratio and max size. Width never exceeds the available width; height
/// never exceeds `max_size.y`; width/height always equals `aspect_ratio`
/// (unless `max_size` itself cannot fit the ratio).
pub fn fit_size(available_width: f32, aspect_ratio: f32, max_size: Vec2) -> Vec2 {
    let aspect_ratio = if aspect_ratio.is_finite() && aspect_ratio > 0.0 {
        aspect_ratio
    } else {
        1.0
    };
    let width_cap = available_width.max(120.0).min(max_size.x.max(120.0));
    let mut width = width_cap;
    let mut height = width / aspect_ratio;
    if max_size.y > 0.0 && height > max_size.y {
        height = max_size.y;
        width = height * aspect_ratio;
    }
    vec2(width.min(available_width.max(0.0)), height)
}

/// Allocate a proportional preview area and call `add_contents` with the
/// resolved logical rect and metrics. The container itself only allocates the
/// rect; the renderer paints into `metrics.rect` and can attach input via
/// `ui.interact(metrics.rect, id, Sense::click_and_drag())`.
pub fn container<R>(
    ui: &mut Ui,
    aspect_ratio: f32,
    max_size: Vec2,
    add_contents: impl FnOnce(&mut Ui, PreviewMetrics) -> R,
) -> R {
    let available_width = ui.available_width();
    let size = fit_size(available_width, aspect_ratio, max_size);
    let left_pad = ((available_width - size.x) * 0.5).max(0.0);
    let pixels_per_point = ui.ctx().pixels_per_point();
    ui.horizontal(|ui| {
        ui.add_space(left_pad);
        ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Center), |ui| {
            let rect = Rect::from_min_size(ui.max_rect().min, size);
            let metrics = PreviewMetrics {
                rect,
                size,
                aspect_ratio,
                pixels_per_point,
            };
            add_contents(ui, metrics)
        })
        .inner
    })
    .inner
}

/// Paint the common elevated preview backing with border and rounded corners.
/// Renderers can call this before drawing their model.
pub fn paint_backdrop(ui: &Ui, theme: &crate::theme::Theme, metrics: PreviewMetrics) -> Response {
    let painter = ui.painter_at(metrics.rect);
    painter.rect_filled(metrics.rect, egui::CornerRadius::same(10), theme.elevated);
    painter.rect_stroke(
        metrics.rect,
        egui::CornerRadius::same(10),
        egui::Stroke::new(1.0, theme.border()),
        egui::StrokeKind::Inside,
    );
    ui.interact(
        metrics.rect,
        ui.scope_id().with("preview_backdrop"),
        Sense::hover(),
    )
}

/// Convenience wrapper that returns the ppp factor independently of the
/// logical window size, for renderers that need DPI-aware texture resolution.
pub fn pixels_per_point(ctx: &Context) -> f32 {
    ctx.pixels_per_point()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_size_scales_proportionally_and_caps() {
        let size = fit_size(400.0, 0.8, vec2(600.0, 480.0));
        assert!((size.x - 384.0).abs() < 0.01);
        assert!((size.y - 480.0).abs() < 0.01);
        assert!((size.x / size.y - 0.8).abs() < 0.01);

        let capped = fit_size(1000.0, 1.0, vec2(500.0, 300.0));
        assert!(capped.x <= 500.0);
        assert!(capped.y <= 300.0);
        assert!((capped.x / capped.y - 1.0).abs() < 0.01);
        let narrow = fit_size(240.0, 1.0, vec2(500.0, 300.0));
        assert!((narrow.x - 240.0).abs() < 0.01);
        assert!((narrow.y - 240.0).abs() < 0.01);
    }
}
