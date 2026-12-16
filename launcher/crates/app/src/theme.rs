//! Vesper design system: palette, egui visuals, frames and reusable controls.
//!
//! The launcher uses a single dark palette everywhere. Derived hover/border
//! colors are mixed exclusively from the six design tokens below.

use egui::style::{Selection, WidgetVisuals, Widgets};
use egui::{
    Align2, Color32, Context, CornerRadius, CursorIcon, FontId, Frame, Margin, Response, RichText,
    Sense, Stroke, StrokeKind, TextStyle, Ui, Visuals, vec2,
};

/// Launcher background token (`#10121B`).
pub const BACKGROUND: Color32 = Color32::from_rgb(0x10, 0x12, 0x1B);
/// Card/surface token (`#191D2B`).
pub const SURFACE: Color32 = Color32::from_rgb(0x19, 0x1D, 0x2B);
/// Primary action token (`#8B5CF6`).
pub const PRIMARY: Color32 = Color32::from_rgb(0x8B, 0x5C, 0xF6);
/// Accent token (`#22D3EE`).
pub const ACCENT: Color32 = Color32::from_rgb(0x22, 0xD3, 0xEE);
/// Primary text token (`#F1F5F9`).
pub const TEXT: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
/// Secondary text token (`#94A3B8`).
pub const SECONDARY: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);

/// Launcher-wide theme tokens. Derives are constrained to blends of the six
/// tokens above so the UI stays visually consistent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub background: Color32,
    pub surface: Color32,
    pub primary: Color32,
    pub accent: Color32,
    pub text: Color32,
    pub secondary: Color32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::new()
    }
}

impl Theme {
    pub const fn new() -> Self {
        Self {
            background: BACKGROUND,
            surface: SURFACE,
            primary: PRIMARY,
            accent: ACCENT,
            text: TEXT,
            secondary: SECONDARY,
        }
    }

    /// Subtle card/control border derived from surface and secondary text.
    pub fn border(&self) -> Color32 {
        mix(self.surface, self.secondary, 0.28)
    }

    /// Surface color for hovered cards and inactive controls.
    pub fn surface_hover(&self) -> Color32 {
        mix(self.surface, self.text, 0.08)
    }

    /// Primary color for hovered primary buttons.
    pub fn primary_hover(&self) -> Color32 {
        mix(self.primary, self.accent, 0.22)
    }

    /// Primary color for pressed primary buttons.
    pub fn primary_active(&self) -> Color32 {
        mix(self.primary, self.accent, 0.34)
    }

    /// Soft tinted fill derived from a token.
    pub fn soft(&self, color: Color32, amount: f32) -> Color32 {
        mix(self.surface, color, amount)
    }

    /// Muted text alpha derived from the secondary token.
    pub fn muted(&self) -> Color32 {
        Color32::from_rgba_unmultiplied(
            self.secondary.r(),
            self.secondary.g(),
            self.secondary.b(),
            180,
        )
    }

    /// Install the Vesper visual language on an egui context.
    pub fn apply(&self, ctx: &Context) {
        ctx.set_theme(egui::ThemePreference::Dark);
        let mut visuals = Visuals::dark();
        visuals.dark_mode = true;
        visuals.panel_fill = self.background;
        visuals.window_fill = self.surface;
        visuals.extreme_bg_color = self.surface;
        visuals.text_edit_bg_color = Some(self.surface);
        visuals.faint_bg_color = self.surface_hover();
        visuals.override_text_color = Some(self.text);
        visuals.weak_text_color = Some(self.secondary);
        visuals.hyperlink_color = self.accent;
        visuals.warn_fg_color = self.accent;
        visuals.error_fg_color = self.primary;
        visuals.window_stroke = Stroke::new(1.0, self.border());
        visuals.window_corner_radius = CornerRadius::same(12);
        visuals.menu_corner_radius = CornerRadius::same(8);
        visuals.selection = Selection {
            bg_fill: self.primary,
            stroke: Stroke::new(1.0, self.text),
        };
        visuals.widgets = Widgets {
            noninteractive: WidgetVisuals {
                bg_fill: self.background,
                weak_bg_fill: self.background,
                bg_stroke: Stroke::new(1.0, self.border()),
                fg_stroke: Stroke::new(1.0, self.text),
                corner_radius: CornerRadius::same(8),
                expansion: 0.0,
            },
            inactive: WidgetVisuals {
                bg_fill: self.surface,
                weak_bg_fill: self.surface,
                bg_stroke: Stroke::new(1.0, self.border()),
                fg_stroke: Stroke::new(1.0, self.text),
                corner_radius: CornerRadius::same(8),
                expansion: 0.0,
            },
            hovered: WidgetVisuals {
                bg_fill: self.surface_hover(),
                weak_bg_fill: self.surface_hover(),
                bg_stroke: Stroke::new(1.0, self.primary),
                fg_stroke: Stroke::new(1.0, self.text),
                corner_radius: CornerRadius::same(8),
                expansion: 0.0,
            },
            active: WidgetVisuals {
                bg_fill: self.primary_active(),
                weak_bg_fill: self.primary_active(),
                bg_stroke: Stroke::new(1.0, self.accent),
                fg_stroke: Stroke::new(1.0, self.text),
                corner_radius: CornerRadius::same(8),
                expansion: 0.0,
            },
            open: WidgetVisuals {
                bg_fill: self.surface_hover(),
                weak_bg_fill: self.surface_hover(),
                bg_stroke: Stroke::new(1.0, self.primary),
                fg_stroke: Stroke::new(1.0, self.text),
                corner_radius: CornerRadius::same(8),
                expansion: 0.0,
            },
        };
        ctx.set_visuals(visuals);

        ctx.style_mut_of(egui::Theme::Dark, |style| {
            style.spacing.item_spacing = vec2(8.0, 8.0);
            style.spacing.button_padding = vec2(12.0, 8.0);
            style.spacing.interact_size = vec2(90.0, 34.0);
            style.spacing.window_margin = Margin::same(16);
            style.spacing.menu_margin = Margin::same(8);
            style.spacing.scroll.bar_width = 8.0;
            style
                .text_styles
                .insert(TextStyle::Body, FontId::proportional(14.0));
            style
                .text_styles
                .insert(TextStyle::Button, FontId::proportional(14.0));
            style
                .text_styles
                .insert(TextStyle::Heading, FontId::proportional(22.0));
            style
                .text_styles
                .insert(TextStyle::Small, FontId::proportional(12.0));
            style
                .text_styles
                .insert(TextStyle::Monospace, FontId::monospace(13.0));
        });
    }

    /// Rounded card container with 16px padding.
    pub fn card(&self) -> Frame {
        Frame::new()
            .fill(self.surface)
            .stroke(Stroke::new(1.0, self.border()))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(16))
    }

    /// Sidebar panel container.
    pub fn sidebar_frame(&self) -> Frame {
        Frame::new()
            .fill(self.surface)
            .stroke(Stroke::new(1.0, self.border()))
            .inner_margin(Margin::same(16))
    }

    /// Main content panel background with consistent 16px padding.
    pub fn page_frame(&self) -> Frame {
        Frame::new()
            .fill(self.background)
            .inner_margin(Margin::same(16))
    }

    /// Draw a muted section heading.
    pub fn section_heading(&self, ui: &mut Ui, text: &str) {
        ui.label(RichText::new(text).size(20.0).strong().color(self.text));
    }

    /// Draw a small label/value pair on one horizontal line.
    pub fn field_row(&self, ui: &mut Ui, label: &str, value: &str) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).color(self.secondary));
            ui.label(RichText::new(value).color(self.text));
        });
    }

    /// Render a small status pill.
    pub fn badge(&self, ui: &mut Ui, text: &str, highlight: Color32) -> Response {
        Frame::new()
            .fill(self.soft(highlight, 0.18))
            .stroke(Stroke::new(1.0, mix(self.surface, highlight, 0.55)))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.label(RichText::new(text).size(11.0).strong().color(self.text))
            })
            .response
    }

    /// Standard button with hover, press and disabled states.
    pub fn button(&self, ui: &mut Ui, label: &str, primary: bool, enabled: bool) -> Response {
        let galley = ui.painter().layout_no_wrap(
            label.to_owned(),
            FontId::proportional(14.0),
            if enabled { self.text } else { self.secondary },
        );
        let desired = vec2(
            (galley.size().x + 28.0).max(88.0),
            (galley.size().y + 16.0).max(34.0),
        );
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(desired, sense);
        let hovered = enabled && response.hovered();
        let down = enabled && response.is_pointer_button_down_on();
        let (bg, border) = if primary {
            let bg = if !enabled {
                mix(self.surface, self.primary, 0.35)
            } else if down {
                self.primary_active()
            } else if hovered {
                self.primary_hover()
            } else {
                self.primary
            };
            let border = if hovered { self.accent } else { self.primary };
            (bg, border)
        } else {
            let bg = if !enabled {
                self.surface
            } else if down {
                self.soft(self.primary, 0.32)
            } else if hovered {
                self.surface_hover()
            } else {
                self.surface
            };
            let border = if hovered { self.primary } else { self.border() };
            (bg, border)
        };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(8), bg);
        painter.rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(14.0),
            if enabled { self.text } else { self.secondary },
        );
        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }

    /// Large primary Play button used on the home page.
    pub fn play_button(&self, ui: &mut Ui, label: &str, enabled: bool) -> Response {
        let width = ui.available_width().clamp(260.0, 460.0);
        let (rect, response) = ui.allocate_exact_size(
            vec2(width, 64.0),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let hovered = enabled && response.hovered();
        let down = enabled && response.is_pointer_button_down_on();
        let bg = if !enabled {
            mix(self.surface, self.primary, 0.35)
        } else if down {
            self.primary_active()
        } else if hovered {
            self.primary_hover()
        } else {
            self.primary
        };
        let border = if hovered { self.accent } else { self.primary };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(12), bg);
        painter.rect_stroke(
            rect,
            CornerRadius::same(12),
            Stroke::new(if hovered { 2.0 } else { 1.0 }, border),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(24.0),
            if enabled { self.text } else { self.secondary },
        );
        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }

    /// Sidebar navigation item with active and hover states.
    pub fn nav_item(&self, ui: &mut Ui, label: &str, active: bool) -> Response {
        let width = ui.available_width().max(120.0);
        let (rect, response) = ui.allocate_exact_size(vec2(width, 42.0), Sense::click());
        let hovered = response.hovered();
        let bg = if active {
            self.primary
        } else if hovered {
            self.surface_hover()
        } else {
            Color32::TRANSPARENT
        };
        let painter = ui.painter();
        if active || hovered {
            painter.rect_filled(rect, CornerRadius::same(8), bg);
        }
        if active {
            let bar = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 2.0, rect.top() + 8.0),
                vec2(3.0, rect.height() - 16.0),
            );
            painter.rect_filled(bar, CornerRadius::same(2), self.accent);
        }
        painter.text(
            egui::pos2(rect.left() + 16.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(15.0),
            if active || hovered {
                self.text
            } else {
                self.secondary
            },
        );
        response.on_hover_cursor(CursorIcon::PointingHand)
    }

    /// Horizontal divider line in the theme border color.
    pub fn divider(&self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, self.border());
    }
}

/// Linearly blend two palette colors.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| -> u8 {
        (x as f32 + (y as f32 - x as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

/// Parse a `#rrggbb` (or `#rgb`) hex color string.
pub fn parse_hex_color(value: &str) -> Option<Color32> {
    let raw = value.trim().strip_prefix('#').unwrap_or(value.trim());
    if raw.len() == 3 && raw.chars().all(|c| c.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&raw[0..1].repeat(2), 16).ok()?;
        let g = u8::from_str_radix(&raw[1..2].repeat(2), 16).ok()?;
        let b = u8::from_str_radix(&raw[2..3].repeat(2), 16).ok()?;
        return Some(Color32::from_rgb(r, g, b));
    }
    if raw.len() == 6 && raw.chars().all(|c| c.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&raw[0..2], 16).ok()?;
        let g = u8::from_str_radix(&raw[2..4], 16).ok()?;
        let b = u8::from_str_radix(&raw[4..6], 16).ok()?;
        return Some(Color32::from_rgb(r, g, b));
    }
    None
}

/// Format a byte count for progress displays.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}

/// Validate a hex color string for profile-sync theme fields.
pub fn is_valid_hex_color(value: &str) -> bool {
    parse_hex_color(value).is_some()
}

/// Render a small color swatch next to its label.
pub fn color_swatch(ui: &mut Ui, color: Color32, label: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(4), color);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.0, SECONDARY),
            StrokeKind::Inside,
        );
        ui.label(RichText::new(label).color(SECONDARY));
    });
}
