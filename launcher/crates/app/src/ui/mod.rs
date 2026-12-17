//! Shared UI infrastructure: motion helpers, responsive layout, skeleton
//! loaders, toasts and animated dialogs.

pub mod anim;
pub mod dialog;
pub mod preview;
pub mod skeleton;
pub mod toast;

use egui::{Context, Ui};

/// Window/content width below which the shell switches to the compact
/// single-column layout and the sidebar auto-collapses to an icon rail.
pub const BREAKPOINT_COMPACT: f32 = 760.0;
/// Width at which extra card-grid columns and the centered max content width
/// become available.
pub const BREAKPOINT_LARGE: f32 = 1280.0;
/// Maximum logical width of the page content area at large sizes.
pub const MAX_CONTENT_WIDTH: f32 = 1200.0;

/// Responsive layout tier derived from logical window width (points). Never
/// derived from pixels-per-point, so DPI/zoom changes do not alter the tier
/// independently of the actual window size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayoutTier {
    /// Small window: single column, compact sidebar rail.
    Compact,
    /// Medium window: up to two columns.
    Medium,
    /// Large window: extra grid columns and centered max-width content.
    Large,
}

impl LayoutTier {
    pub fn from_width(width: f32) -> Self {
        if width < BREAKPOINT_COMPACT {
            Self::Compact
        } else if width < BREAKPOINT_LARGE {
            Self::Medium
        } else {
            Self::Large
        }
    }
}

/// Current layout tier from the viewport's logical width.
pub fn layout_tier(ctx: &Context) -> LayoutTier {
    LayoutTier::from_width(ctx.content_rect().width())
}

/// Render two side-by-side columns at medium/large tiers when both fit;
/// compact tier always stacks vertically.
pub fn responsive_two_columns<F, G>(ui: &mut Ui, min_column_width: f32, left: F, right: G)
where
    F: FnOnce(&mut Ui),
    G: FnOnce(&mut Ui),
{
    let spacing = ui.spacing().item_spacing.x;
    let fits = layout_tier(ui.ctx()) != LayoutTier::Compact
        && ui.available_width() >= min_column_width * 2.0 + spacing;
    if fits {
        let mut left = Some(left);
        let mut right = Some(right);
        ui.columns(2, |columns| {
            if let Some(left) = left.take() {
                columns[0].with_layout(egui::Layout::top_down(egui::Align::LEFT), left);
            }
            if let Some(right) = right.take() {
                columns[1].with_layout(egui::Layout::top_down(egui::Align::LEFT), right);
            }
        });
    } else {
        left(ui);
        right(ui);
    }
}

/// Number of columns for a responsive card grid: 1 at compact, up to 2 at
/// medium, and up to `max_columns` at large, always constrained by the
/// available width and `min_item_width`.
pub fn grid_columns(ui: &Ui, min_item_width: f32, max_columns: usize) -> usize {
    let max_columns = max_columns.max(1);
    match layout_tier(ui.ctx()) {
        LayoutTier::Compact => 1,
        tier => {
            let spacing = ui.spacing().item_spacing.x;
            let available = ui.available_width();
            let fit =
                (((available + spacing) / (min_item_width + spacing)).floor() as usize).max(1);
            match tier {
                LayoutTier::Medium => fit.min(2).min(max_columns),
                LayoutTier::Large => fit.min(max_columns),
                LayoutTier::Compact => 1,
            }
        }
    }
}

/// Render `items` in a responsive card grid with automatic column count.
/// Cards in a row share equal column widths; rows stack vertically.
pub fn card_grid<T>(
    ui: &mut Ui,
    min_item_width: f32,
    max_columns: usize,
    items: &[T],
    mut add: impl FnMut(&mut Ui, usize, &T),
) {
    if items.is_empty() {
        return;
    }
    let columns = grid_columns(ui, min_item_width, max_columns);
    let spacing = ui.spacing().item_spacing.y;
    for (row_index, chunk) in items.chunks(columns).enumerate() {
        if row_index > 0 {
            ui.add_space(spacing);
        }
        ui.columns(columns, |column_uis| {
            for (offset, column_ui) in column_uis.iter_mut().enumerate() {
                if let Some(item) = chunk.get(offset) {
                    let index = row_index * columns + offset;
                    column_ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                        add(ui, index, item);
                    });
                }
            }
        });
    }
}

/// Whether the current content area is narrow enough that rows should stack.
pub fn is_narrow(ui: &Ui, breakpoint: f32) -> bool {
    layout_tier(ui.ctx()) == LayoutTier::Compact || ui.available_width() < breakpoint
}

/// Set a width that never exceeds the available space.
pub fn clamp_width(ui: &Ui, desired: f32) -> f32 {
    desired.min(ui.available_width().max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_follow_breakpoints() {
        assert_eq!(LayoutTier::from_width(0.0), LayoutTier::Compact);
        assert_eq!(LayoutTier::from_width(759.9), LayoutTier::Compact);
        assert_eq!(
            LayoutTier::from_width(BREAKPOINT_COMPACT),
            LayoutTier::Medium
        );
        assert_eq!(LayoutTier::from_width(1279.9), LayoutTier::Medium);
        assert_eq!(LayoutTier::from_width(BREAKPOINT_LARGE), LayoutTier::Large);
        assert_eq!(LayoutTier::from_width(4000.0), LayoutTier::Large);
    }
}
