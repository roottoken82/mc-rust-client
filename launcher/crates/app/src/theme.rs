//! Vesper design system: egui visuals, frames, gradients and reusable controls.
//!
//! Every color is resolved from the shared [`vesper_core::theme::Theme`]
//! semantic tokens. No palette values live here.

use std::f32::consts::PI;
use std::sync::LazyLock;

use egui::style::{Selection, WidgetVisuals, Widgets};
use egui::{
    Align2, Color32, Context, CornerRadius, CursorIcon, FontId, Frame, Margin, Mesh, Painter, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, TextStyle, Ui, Visuals, vec2,
};
use serde::{Deserialize, Serialize};
use vesper_core::theme::{
    self as core_theme, THEME_FORMAT, THEME_VERSION, Theme as CoreTheme,
};

/// Resolved launcher theme. Every field is one of the shared semantic tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub background: Color32,
    pub sidebar: Color32,
    /// Core `card` token.
    pub card_bg: Color32,
    pub elevated: Color32,
    pub text: Color32,
    /// Core `text_secondary` token.
    pub text_secondary: Color32,
    /// Core `border` token.
    pub border_color: Color32,
    pub accent_start: Color32,
    pub accent_end: Color32,
    pub hover: Color32,
    pub focus: Color32,
    pub selection: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub error: Color32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::from_core(&core_theme::classic())
    }
}

impl From<&CoreTheme> for Theme {
    fn from(theme: &CoreTheme) -> Self {
        Self::from_core(theme)
    }
}

impl From<CoreTheme> for Theme {
    fn from(theme: CoreTheme) -> Self {
        Self::from_core(&theme)
    }
}

impl Theme {
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolve the shared core theme into concrete egui colors.
    pub fn from_core(theme: &CoreTheme) -> Self {
        let colors = &theme.colors;
        let fallback = classic_ui_theme();
        let parse = |value: &str, fallback: Color32| parse_hex_color(value).unwrap_or(fallback);
        Self {
            background: parse(&colors.background, fallback.background),
            sidebar: parse(&colors.sidebar, fallback.sidebar),
            card_bg: parse(&colors.card, fallback.card_bg),
            elevated: parse(&colors.elevated, fallback.elevated),
            text: parse(&colors.text, fallback.text),
            text_secondary: parse(&colors.text_secondary, fallback.text_secondary),
            border_color: parse(&colors.border, fallback.border_color),
            accent_start: parse(&colors.accent_start, fallback.accent_start),
            accent_end: parse(&colors.accent_end, fallback.accent_end),
            hover: parse(&colors.hover, fallback.hover),
            focus: parse(&colors.focus, fallback.focus),
            selection: parse(&colors.selection, fallback.selection),
            success: parse(&colors.success, fallback.success),
            warning: parse(&colors.warning, fallback.warning),
            error: parse(&colors.error, fallback.error),
        }
    }

    /// Semantic border token.
    pub fn border(&self) -> Color32 {
        self.border_color
    }

    /// Semantic hover surface token.
    pub fn surface_hover(&self) -> Color32 {
        self.hover
    }

    /// Primary button hover derived from the accent gradient.
    pub fn primary_hover(&self) -> Color32 {
        mix(self.accent_start, self.accent_end, 0.22)
    }

    /// Primary button pressed state derived from the accent gradient.
    pub fn primary_active(&self) -> Color32 {
        mix(self.accent_start, self.accent_end, 0.34)
    }

    /// Soft tinted fill derived from a token.
    pub fn soft(&self, color: Color32, amount: f32) -> Color32 {
        mix(self.card_bg, color, amount)
    }

    /// Muted text derived from the secondary text token.
    pub fn muted(&self) -> Color32 {
        Color32::from_rgba_unmultiplied(
            self.text_secondary.r(),
            self.text_secondary.g(),
            self.text_secondary.b(),
            180,
        )
    }

    /// Install the Vesper visual language on an egui context.
    pub fn apply(&self, ctx: &Context) {
        ctx.set_theme(egui::ThemePreference::Dark);
        let mut visuals = Visuals::dark();
        visuals.dark_mode = true;
        visuals.panel_fill = self.background;
        visuals.window_fill = self.card_bg;
        visuals.extreme_bg_color = self.elevated;
        visuals.text_edit_bg_color = Some(self.elevated);
        visuals.faint_bg_color = self.hover;
        visuals.override_text_color = Some(self.text);
        visuals.weak_text_color = Some(self.text_secondary);
        visuals.hyperlink_color = self.accent_end;
        visuals.warn_fg_color = self.warning;
        visuals.error_fg_color = self.error;
        visuals.window_stroke = Stroke::new(1.0, self.border_color);
        visuals.window_corner_radius = CornerRadius::same(12);
        visuals.menu_corner_radius = CornerRadius::same(8);
        visuals.selection = Selection {
            bg_fill: self.selection,
            stroke: Stroke::new(1.0, self.focus),
        };
        visuals.widgets = Widgets {
            noninteractive: WidgetVisuals {
                bg_fill: self.background,
                weak_bg_fill: self.background,
                bg_stroke: Stroke::new(1.0, self.border_color),
                fg_stroke: Stroke::new(1.0, self.text),
                corner_radius: CornerRadius::same(8),
                expansion: 0.0,
            },
            inactive: WidgetVisuals {
                bg_fill: self.card_bg,
                weak_bg_fill: self.card_bg,
                bg_stroke: Stroke::new(1.0, self.border_color),
                fg_stroke: Stroke::new(1.0, self.text),
                corner_radius: CornerRadius::same(8),
                expansion: 0.0,
            },
            hovered: WidgetVisuals {
                bg_fill: self.hover,
                weak_bg_fill: self.hover,
                bg_stroke: Stroke::new(1.0, self.focus),
                fg_stroke: Stroke::new(1.0, self.text),
                corner_radius: CornerRadius::same(8),
                expansion: 0.0,
            },
            active: WidgetVisuals {
                bg_fill: self.selection,
                weak_bg_fill: self.selection,
                bg_stroke: Stroke::new(1.0, self.focus),
                fg_stroke: Stroke::new(1.0, self.text),
                corner_radius: CornerRadius::same(8),
                expansion: 0.0,
            },
            open: WidgetVisuals {
                bg_fill: self.elevated,
                weak_bg_fill: self.elevated,
                bg_stroke: Stroke::new(1.0, self.focus),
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

    /// Paint the `accent_start` → `accent_end` gradient over a rounded rect.
    pub fn gradient_rect(&self, painter: &Painter, rect: Rect, corner_radius: f32) {
        paint_gradient_rect(
            painter,
            rect,
            corner_radius,
            self.accent_start,
            self.accent_end,
        );
    }

    /// Subtle gradient used behind selected items.
    pub fn selection_gradient(&self, painter: &Painter, rect: Rect, corner_radius: f32) {
        let start = mix(self.card_bg, self.accent_start, 0.28);
        let end = mix(self.card_bg, self.accent_end, 0.28);
        paint_gradient_rect(painter, rect, corner_radius, start, end);
    }

    /// Rounded card container with 16px padding.
    pub fn card(&self) -> Frame {
        Frame::new()
            .fill(self.card_bg)
            .stroke(Stroke::new(1.0, self.border_color))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(16))
    }

    /// Sidebar panel container.
    pub fn sidebar_frame(&self) -> Frame {
        Frame::new()
            .fill(self.sidebar)
            .stroke(Stroke::new(1.0, self.border_color))
            .inner_margin(Margin::same(16))
    }

    /// Main content panel background with consistent 16px padding.
    pub fn page_frame(&self) -> Frame {
        Frame::new()
            .fill(self.background)
            .inner_margin(Margin::same(16))
    }

    /// Accent strip used beside the wordmark.
    pub fn logo_accent(&self, ui: &mut Ui, width: f32) -> Response {
        let (rect, response) = ui.allocate_exact_size(vec2(width, 3.0), Sense::hover());
        self.gradient_rect(ui.painter(), rect, 1.5);
        response
    }

    /// Draw a muted section heading.
    pub fn section_heading(&self, ui: &mut Ui, text: &str) {
        ui.label(RichText::new(text).size(20.0).strong().color(self.text));
    }

    /// Draw a small label/value pair on one horizontal line.
    pub fn field_row(&self, ui: &mut Ui, label: &str, value: &str) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).color(self.text_secondary));
            ui.label(RichText::new(value).color(self.text));
        });
    }

    /// Render a small status pill.
    pub fn badge(&self, ui: &mut Ui, text: &str, highlight: Color32) -> Response {
        Frame::new()
            .fill(self.soft(highlight, 0.18))
            .stroke(Stroke::new(1.0, mix(self.card_bg, highlight, 0.55)))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.label(RichText::new(text).size(11.0).strong().color(self.text))
            })
            .response
    }

    /// Standard button with hover, press and disabled states.
    pub fn button(&self, ui: &mut Ui, label: &str, primary: bool, enabled: bool) -> Response {
        let text_color = if enabled {
            self.text
        } else {
            self.text_secondary
        };
        let galley = ui
            .painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(14.0), text_color);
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
        let border = if hovered {
            self.focus
        } else if primary {
            self.accent_start
        } else {
            self.border_color
        };
        let painter = ui.painter();
        if primary {
            let (start, end) = if !enabled {
                (
                    mix(self.card_bg, self.accent_start, 0.35),
                    mix(self.card_bg, self.accent_end, 0.35),
                )
            } else if down {
                (self.primary_active(), self.primary_hover())
            } else if hovered {
                (self.primary_hover(), self.accent_end)
            } else {
                (self.accent_start, self.accent_end)
            };
            paint_gradient_rect(painter, rect, 8.0, start, end);
        } else {
            let bg = if !enabled {
                self.card_bg
            } else if down {
                self.soft(self.accent_start, 0.32)
            } else if hovered {
                self.hover
            } else {
                self.card_bg
            };
            painter.rect_filled(rect, CornerRadius::same(8), bg);
        }
        painter.rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        if enabled && response.has_focus() {
            painter.rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.5, self.focus),
                StrokeKind::Inside,
            );
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(14.0),
            text_color,
        );
        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }

    /// Large primary Play button used on the home page (accent gradient fill).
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
        let (start, end) = if !enabled {
            (
                mix(self.card_bg, self.accent_start, 0.35),
                mix(self.card_bg, self.accent_end, 0.35),
            )
        } else if down {
            (self.primary_active(), self.primary_hover())
        } else if hovered {
            (self.primary_hover(), self.accent_end)
        } else {
            (self.accent_start, self.accent_end)
        };
        let border = if hovered { self.focus } else { self.accent_start };
        let painter = ui.painter();
        paint_gradient_rect(painter, rect, 12.0, start, end);
        painter.rect_stroke(
            rect,
            CornerRadius::same(12),
            Stroke::new(if hovered { 2.0 } else { 1.0 }, border),
            StrokeKind::Inside,
        );
        if enabled && response.has_focus() {
            painter.rect_stroke(
                rect,
                CornerRadius::same(12),
                Stroke::new(1.5, self.focus),
                StrokeKind::Inside,
            );
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(24.0),
            if enabled { self.text } else { self.text_secondary },
        );
        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }

    /// Sidebar navigation item with active gradient and hover states.
    pub fn nav_item(&self, ui: &mut Ui, label: &str, active: bool) -> Response {
        let width = ui.available_width().max(120.0);
        let (rect, response) = ui.allocate_exact_size(vec2(width, 42.0), Sense::click());
        let hovered = response.hovered();
        let painter = ui.painter();
        if active {
            self.gradient_rect(painter, rect, 8.0);
        } else if hovered {
            painter.rect_filled(rect, CornerRadius::same(8), self.hover);
        }
        if active {
            let bar = Rect::from_min_size(
                egui::pos2(rect.left() + 2.0, rect.top() + 8.0),
                vec2(3.0, rect.height() - 16.0),
            );
            painter.rect_filled(bar, CornerRadius::same(2), self.text);
        }
        painter.text(
            egui::pos2(rect.left() + 16.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(15.0),
            if active || hovered {
                self.text
            } else {
                self.text_secondary
            },
        );
        if response.has_focus() {
            painter.rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.5, self.focus),
                StrokeKind::Inside,
            );
        }
        response.on_hover_cursor(CursorIcon::PointingHand)
    }

    /// Progress bar with an accent gradient fill.
    pub fn progress_bar(&self, ui: &mut Ui, fraction: f32, text: &str) -> Response {
        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(6), self.elevated);
        painter.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0, self.border_color),
            StrokeKind::Inside,
        );
        let fraction = fraction.clamp(0.0, 1.0);
        if fraction > 0.0 {
            let inner = rect.shrink(2.0);
            let fill_width = (inner.width() * fraction).max(2.0);
            let fill_rect = Rect::from_min_size(inner.min, vec2(fill_width, inner.height()));
            self.gradient_rect(painter, fill_rect, 4.0);
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(12.0),
            self.text,
        );
        response
    }

    /// Horizontal divider line in the theme border color.
    pub fn divider(&self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, self.border_color);
    }
}

fn classic_ui_theme() -> &'static Theme {
    static CLASSIC: LazyLock<Theme> = LazyLock::new(|| {
        let classic = core_theme::classic();
        let colors = &classic.colors;
        let parse = |value: &str| parse_hex_color(value).expect("classic tokens are valid hex");
        Theme {
            background: parse(&colors.background),
            sidebar: parse(&colors.sidebar),
            card_bg: parse(&colors.card),
            elevated: parse(&colors.elevated),
            text: parse(&colors.text),
            text_secondary: parse(&colors.text_secondary),
            border_color: parse(&colors.border),
            accent_start: parse(&colors.accent_start),
            accent_end: parse(&colors.accent_end),
            hover: parse(&colors.hover),
            focus: parse(&colors.focus),
            selection: parse(&colors.selection),
            success: parse(&colors.success),
            warning: parse(&colors.warning),
            error: parse(&colors.error),
        }
    });
    &CLASSIC
}

/// Paint a horizontal linear gradient inside a rounded rectangle.
pub fn paint_gradient_rect(
    painter: &Painter,
    rect: Rect,
    corner_radius: f32,
    start: Color32,
    end: Color32,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let radius = corner_radius
        .max(0.0)
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5);
    let color_at = |x: f32| {
        let t = ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        mix(start, end, t)
    };
    let mut mesh = Mesh::default();
    let center = rect.center();
    mesh.colored_vertex(center, color_at(center.x));
    if radius <= 0.5 {
        for point in [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ] {
            mesh.colored_vertex(point, color_at(point.x));
        }
    } else {
        const SEGMENTS: usize = 5;
        let corners = [
            (
                rect.left_top() + vec2(radius, radius),
                PI,
                1.5 * PI,
            ),
            (
                rect.right_top() + vec2(-radius, radius),
                1.5 * PI,
                2.0 * PI,
            ),
            (
                rect.right_bottom() + vec2(-radius, -radius),
                0.0,
                0.5 * PI,
            ),
            (
                rect.left_bottom() + vec2(radius, -radius),
                0.5 * PI,
                PI,
            ),
        ];
        for (center, from, to) in corners {
            for step in 0..=SEGMENTS {
                let t = step as f32 / SEGMENTS as f32;
                let angle = from + (to - from) * t;
                let point = center + vec2(radius * angle.cos(), radius * angle.sin());
                mesh.colored_vertex(point, color_at(point.x));
            }
        }
    }
    let perimeter = mesh.vertices.len() - 1;
    for i in 0..perimeter {
        let a = 1 + i as u32;
        let b = 1 + ((i + 1) % perimeter) as u32;
        mesh.add_triangle(0, a, b);
    }
    painter.add(egui::Shape::mesh(mesh));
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

/// Validate a hex color string for theme color fields.
pub fn is_valid_hex_color(value: &str) -> bool {
    parse_hex_color(value).is_some()
}

/// Validate every semantic color token in a theme.
pub fn validate_core_theme(theme: &CoreTheme) -> Result<(), String> {
    let colors = &theme.colors;
    let fields: [(&str, &String); 15] = [
        ("background", &colors.background),
        ("sidebar", &colors.sidebar),
        ("card", &colors.card),
        ("elevated", &colors.elevated),
        ("text", &colors.text),
        ("text_secondary", &colors.text_secondary),
        ("border", &colors.border),
        ("accent_start", &colors.accent_start),
        ("accent_end", &colors.accent_end),
        ("hover", &colors.hover),
        ("focus", &colors.focus),
        ("selection", &colors.selection),
        ("success", &colors.success),
        ("warning", &colors.warning),
        ("error", &colors.error),
    ];
    let invalid: Vec<&str> = fields
        .iter()
        .filter(|(_, value)| !is_valid_hex_color(value))
        .map(|(name, _)| *name)
        .collect();
    if invalid.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "invalid hex color for: {} (expected #rrggbb)",
            invalid.join(", ")
        ))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ThemeExport {
    format: String,
    version: u32,
    theme: CoreTheme,
}

/// Serialize a theme into the `vesper-theme` JSON envelope (version 1).
pub fn export_theme_json(theme: &CoreTheme) -> Result<String, String> {
    validate_core_theme(theme)?;
    serde_json::to_string_pretty(&ThemeExport {
        format: THEME_FORMAT.to_string(),
        version: THEME_VERSION,
        theme: theme.clone(),
    })
    .map_err(|err| format!("could not serialize theme: {err}"))
}

/// Parse and validate a `vesper-theme` JSON document (version 1).
pub fn import_theme_json(input: &str) -> Result<CoreTheme, String> {
    let envelope: ThemeExport =
        serde_json::from_str(input).map_err(|err| format!("invalid theme JSON: {err}"))?;
    if envelope.format != THEME_FORMAT {
        return Err(format!(
            "unsupported theme format `{}` (expected `{THEME_FORMAT}`)",
            envelope.format
        ));
    }
    if envelope.version != THEME_VERSION {
        return Err(format!(
            "unsupported theme version {} (expected {THEME_VERSION})",
            envelope.version
        ));
    }
    validate_core_theme(&envelope.theme)?;
    Ok(envelope.theme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vesper_core::theme::{PRESET_IDS, builtin, builtin_themes, classic};

    #[test]
    fn preset_lookup_covers_builtins() {
        let themes = builtin_themes();
        assert_eq!(themes.len(), PRESET_IDS.len());
        for id in PRESET_IDS {
            let theme = builtin(id).unwrap_or_else(|| panic!("missing built-in preset `{id}`"));
            assert_eq!(theme.id, *id);
            assert_eq!(theme.preset.as_deref(), Some(*id));
            assert!(theme.is_builtin());
            let resolved = Theme::from_core(&theme);
            assert_eq!(
                resolved.background,
                parse_hex_color(&theme.colors.background).unwrap()
            );
            assert_eq!(
                resolved.accent_start,
                parse_hex_color(&theme.colors.accent_start).unwrap()
            );
        }
        assert!(builtin("not-a-preset").is_none());
        assert_eq!(classic().id, "classic");
    }

    #[test]
    fn theme_import_export_roundtrip() {
        let mut theme = classic();
        theme.id = "custom-roundtrip".to_string();
        theme.name = "Roundtrip".to_string();
        theme.preset = None;
        theme.colors.accent_start = "#123456".to_string();
        theme.colors.accent_end = "#ABCDEF".to_string();

        let json = export_theme_json(&theme).expect("export succeeds");
        assert!(json.contains("\"format\": \"vesper-theme\""));
        assert!(json.contains("\"version\": 1"));
        let imported = import_theme_json(&json).expect("import succeeds");
        assert_eq!(imported, theme);

        let bad_format = json.replace("vesper-theme", "other-theme");
        assert!(import_theme_json(&bad_format).is_err());
        let bad_version = json.replace("\"version\": 1", "\"version\": 2");
        assert!(import_theme_json(&bad_version).is_err());
        let bad_color = json.replace("#123456", "not-hex");
        assert!(import_theme_json(&bad_color).is_err());
    }
}
