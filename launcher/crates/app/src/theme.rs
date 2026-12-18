//! Rosty design system: egui visuals, frames, gradients and reusable controls.
//!
//! Every color is resolved from the shared [`rosty_core::theme::Theme`]
//! semantic tokens. No palette values live here.

use std::f32::consts::PI;
use std::sync::LazyLock;
use std::time::Duration;

use egui::epaint::RectShape;
use egui::style::{Selection, WidgetVisuals, Widgets};
use egui::{
    Align2, Color32, Context, CornerRadius, CursorIcon, FontId, Frame, InnerResponse, Margin, Mesh,
    Painter, Rect, Response, RichText, Sense, Shadow, Stroke, StrokeKind, TextStyle, Ui, Visuals,
    pos2, vec2,
};
use rosty_core::theme::{self as core_theme, Theme as CoreTheme};

use crate::ui::anim;

/// Inner padding of the central content panel.
pub const PAGE_MARGIN: i8 = 16;
/// Opacity of the footer scrim painted over decorative sidebar bands.
pub const SIDEBAR_FOOTER_SCRIM_ALPHA: u8 = 238;
/// Legibility overlay opacity at the top of the Home background image.
pub const HOME_OVERLAY_TOP_ALPHA: u8 = 205;
/// Legibility overlay opacity at the bottom of the Home background image.
pub const HOME_OVERLAY_BOTTOM_ALPHA: u8 = 240;

/// Per-preset visual treatment layered on top of the semantic color tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeStyle {
    #[default]
    Standard,
    /// Glossy 2000s look: sky gradients, highlighted cards, stronger shadows.
    FrutigerAero,
    /// Glassmorphism approximation. egui has no backdrop-blur pass, so this
    /// uses a translucent frame fill layered with a subtle gradient, a light
    /// top sheen and hairline inner borders instead of real blurred panels.
    Glass,
}

/// Built-in preset identity driving per-theme procedural backgrounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ThemePreset {
    #[default]
    Classic,
    Dracula,
    TokyoNight,
    CatppuccinMocha,
    Nord,
    Oceanic,
    Ultraviolet,
    Porcelain,
    FrutigerAero,
    Glass,
}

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
    pub style: ThemeStyle,
    pub preset: ThemePreset,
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
        let mut resolved = Self {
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
            style: ThemeStyle::Standard,
            preset: ThemePreset::Classic,
        };
        resolved.preset = match theme.preset.as_deref() {
            Some(core_theme::PRESET_DRACULA) => ThemePreset::Dracula,
            Some(core_theme::PRESET_TOKYO_NIGHT) => ThemePreset::TokyoNight,
            Some(core_theme::PRESET_CATPPUCCIN_MOCHA) => ThemePreset::CatppuccinMocha,
            Some(core_theme::PRESET_NORD) => ThemePreset::Nord,
            Some(core_theme::PRESET_OCEANIC) => ThemePreset::Oceanic,
            Some(core_theme::PRESET_ULTRAVIOLET) => ThemePreset::Ultraviolet,
            Some(core_theme::PRESET_PORCELAIN) => ThemePreset::Porcelain,
            Some(core_theme::PRESET_FRUTIGER_AERO) => ThemePreset::FrutigerAero,
            Some(core_theme::PRESET_GLASS) => ThemePreset::Glass,
            _ => ThemePreset::Classic,
        };
        resolved.style = match resolved.preset {
            ThemePreset::FrutigerAero => ThemeStyle::FrutigerAero,
            ThemePreset::Glass => ThemeStyle::Glass,
            _ => ThemeStyle::Standard,
        };
        // Rendered secondary text must remain readable on every theme surface
        // (including painted sidebar gradients and the scrimmed Aero footer)
        // without mutating the user-specified palette tokens.
        let surfaces = resolved.secondary_contrast_surfaces();
        resolved.text_secondary =
            ensure_surface_contrast(resolved.text_secondary, &surfaces, MIN_TEXT_CONTRAST);
        resolved
    }

    /// Semantic border token.
    pub fn border(&self) -> Color32 {
        self.border_color
    }

    fn sidebar_background_gradient(&self) -> (Color32, Color32) {
        match self.preset {
            ThemePreset::Classic => (self.sidebar, self.sidebar),
            ThemePreset::FrutigerAero => (
                mix(self.sidebar, self.accent_start, 0.20),
                mix(self.sidebar, self.elevated, 0.55),
            ),
            ThemePreset::Glass => (
                mix(self.sidebar, self.accent_start, 0.12),
                mix(self.sidebar, self.background, 0.45),
            ),
            _ => (
                mix(self.sidebar, self.accent_start, 0.05),
                mix(self.sidebar, self.background, 0.45),
            ),
        }
    }

    fn aero_meadow_colors(&self) -> (Color32, Color32) {
        (
            mix(self.success, self.elevated, 0.50),
            mix(self.success, self.background, 0.25),
        )
    }

    /// Scrim painted over the Aero sidebar meadow band so footer text stays
    /// legible over the decorative green gradient.
    pub fn sidebar_footer_scrim(&self) -> Color32 {
        with_alpha(self.card_bg, SIDEBAR_FOOTER_SCRIM_ALPHA)
    }

    /// Every rendered background surface on which secondary text can appear,
    /// used both for contrast correction at resolve time and verification.
    fn secondary_contrast_surfaces(&self) -> Vec<Color32> {
        let mut surfaces = vec![self.background, self.sidebar, self.card_bg, self.elevated];
        let (sidebar_top, sidebar_bottom) = self.sidebar_background_gradient();
        surfaces.push(sidebar_top);
        surfaces.push(sidebar_bottom);
        if self.preset == ThemePreset::Glass {
            surfaces.push(composite_over(with_alpha(Color32::WHITE, 14), sidebar_top));
        }
        if self.preset == ThemePreset::FrutigerAero {
            let scrim = self.sidebar_footer_scrim();
            let (meadow_top, meadow_bottom) = self.aero_meadow_colors();
            for base in [sidebar_top, sidebar_bottom] {
                for (meadow, alpha) in [(meadow_top, 170u8), (meadow_bottom, 210u8)] {
                    let band = composite_over(with_alpha(meadow, alpha), base);
                    surfaces.push(composite_over(scrim, band));
                }
            }
        }
        surfaces
    }

    /// Overlay colors drawn over the active theme's Home background image.
    pub fn home_overlay_colors(&self) -> (Color32, Color32) {
        (
            with_alpha(self.card_bg, HOME_OVERLAY_TOP_ALPHA),
            with_alpha(
                mix(self.card_bg, self.background, 0.5),
                HOME_OVERLAY_BOTTOM_ALPHA,
            ),
        )
    }

    /// Paint the legibility overlay over the Home background image using the
    /// theme's own `card_bg`/`background` tokens at reduced alpha.
    pub fn paint_home_background_overlay(&self, painter: &Painter, rect: Rect) {
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        let (top, bottom) = self.home_overlay_colors();
        painter.add(vertical_gradient_shape(rect, top, bottom));
    }

    /// Primary button hover derived from the accent gradient.
    pub fn primary_hover(&self) -> Color32 {
        mix(self.accent_start, self.accent_end, 0.22)
    }

    /// Primary button pressed state derived from the accent gradient.
    pub fn primary_active(&self) -> Color32 {
        mix(self.accent_start, self.accent_end, 0.34)
    }

    /// Contrast-aware text color painted on accent gradient fills.
    pub fn accent_text(&self) -> Color32 {
        contrast_text_on(self.accent_end, self.text, Color32::BLACK)
    }

    /// Contrast-aware text color painted on selection-colored fills.
    pub fn selection_text(&self) -> Color32 {
        contrast_text_on(self.selection, Color32::WHITE, Color32::BLACK)
    }

    /// Soft tinted fill derived from a token.
    pub fn soft(&self, color: Color32, amount: f32) -> Color32 {
        mix(self.card_bg, color, amount)
    }

    /// Drop-shadow color derived from the background and text tokens. Dark
    /// themes use the background token itself; light themes shade toward text.
    pub fn shadow_color(&self) -> Color32 {
        let luminance = 0.299 * self.background.r() as f32
            + 0.587 * self.background.g() as f32
            + 0.114 * self.background.b() as f32;
        if luminance >= 128.0 {
            with_alpha(mix(self.background, self.text, 0.35), 110)
        } else {
            with_alpha(self.background, 200)
        }
    }

    /// Modal backdrop tint derived from theme tokens.
    pub fn backdrop_color(&self) -> Color32 {
        with_alpha(mix(self.background, self.text, 0.25), 150)
    }

    /// Muted text derived from the secondary text token.
    pub fn muted(&self) -> Color32 {
        with_alpha(self.text_secondary, 180)
    }

    /// Install the Rosty visual language on an egui context.
    pub fn apply(&self, ctx: &Context) {
        ctx.set_theme(egui::ThemePreference::Dark);
        let control_radius = self.control_radius();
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
        visuals.window_corner_radius = CornerRadius::same(self.card_radius());
        visuals.menu_corner_radius = CornerRadius::same(control_radius);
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
                corner_radius: CornerRadius::same(control_radius),
                expansion: 0.0,
            },
            inactive: WidgetVisuals {
                bg_fill: self.card_bg,
                weak_bg_fill: self.card_bg,
                bg_stroke: Stroke::new(1.0, self.border_color),
                fg_stroke: Stroke::new(1.0, self.text),
                corner_radius: CornerRadius::same(control_radius),
                expansion: 0.0,
            },
            hovered: WidgetVisuals {
                bg_fill: self.hover,
                weak_bg_fill: self.hover,
                bg_stroke: Stroke::new(1.0, self.focus),
                fg_stroke: Stroke::new(1.0, self.text),
                corner_radius: CornerRadius::same(control_radius),
                expansion: 0.0,
            },
            active: WidgetVisuals {
                bg_fill: self.selection,
                weak_bg_fill: self.selection,
                bg_stroke: Stroke::new(1.0, self.focus),
                fg_stroke: Stroke::new(1.0, self.selection_text()),
                corner_radius: CornerRadius::same(control_radius),
                expansion: 0.0,
            },
            open: WidgetVisuals {
                bg_fill: self.elevated,
                weak_bg_fill: self.elevated,
                bg_stroke: Stroke::new(1.0, self.focus),
                fg_stroke: Stroke::new(1.0, self.text),
                corner_radius: CornerRadius::same(control_radius),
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

    fn card_radius(&self) -> u8 {
        match self.style {
            ThemeStyle::FrutigerAero => 16,
            ThemeStyle::Glass => 20,
            ThemeStyle::Standard => 12,
        }
    }

    fn control_radius(&self) -> u8 {
        match self.style {
            ThemeStyle::FrutigerAero => 10,
            ThemeStyle::Glass => 16,
            ThemeStyle::Standard => 8,
        }
    }

    fn play_radius(&self) -> u8 {
        match self.style {
            ThemeStyle::FrutigerAero => 14,
            ThemeStyle::Glass => 20,
            ThemeStyle::Standard => 12,
        }
    }
    /// Rounded card container with 16px padding and a subtle drop shadow.
    ///
    /// Frutiger Aero cards get a glossy top sheen, inner highlight and soft
    /// blue shadow; Glass cards use a translucent fill, thin border, layered
    /// gradient and hairline inner rim (egui has no real backdrop blur).
    pub fn card(&self) -> CardFrame {
        let radius = self.card_radius();
        let fill = match self.style {
            ThemeStyle::FrutigerAero => with_alpha(self.card_bg, 228),
            ThemeStyle::Glass => with_alpha(self.card_bg, 205),
            ThemeStyle::Standard => self.card_bg,
        };
        let stroke = match self.style {
            ThemeStyle::FrutigerAero => Stroke::new(1.2, with_alpha(self.border_color, 235)),
            ThemeStyle::Glass => Stroke::new(
                0.8,
                with_alpha(mix(self.border_color, self.text, 0.18), 190),
            ),
            ThemeStyle::Standard => Stroke::new(1.0, self.border_color),
        };
        let shadow = match self.style {
            ThemeStyle::FrutigerAero => Shadow {
                offset: [0, 4],
                blur: 18,
                spread: 0,
                color: with_alpha(mix(self.shadow_color(), self.accent_start, 0.25), 120),
            },
            ThemeStyle::Glass => Shadow {
                offset: [0, 6],
                blur: 24,
                spread: 0,
                color: with_alpha(Color32::BLACK, 90),
            },
            ThemeStyle::Standard => Shadow {
                offset: [0, 3],
                blur: 12,
                spread: 0,
                color: self.shadow_color(),
            },
        };
        CardFrame {
            theme: *self,
            frame: Frame::new()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(CornerRadius::same(radius))
                .inner_margin(Margin::same(16))
                .shadow(shadow),
        }
    }

    /// Paint the styled page background behind page content. Called on every
    /// page through the central panel before the routed page is drawn.
    pub fn paint_background(&self, ui: &Ui, rect: Rect) {
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        match self.preset {
            ThemePreset::Classic => {
                ui.painter()
                    .rect_filled(rect, CornerRadius::ZERO, self.background);
            }
            ThemePreset::FrutigerAero => self.paint_aero_background(ui, rect),
            ThemePreset::Glass => self.paint_glass_background(ui, rect),
            _ => {
                let (top, bottom) = match self.preset {
                    ThemePreset::Dracula => (
                        mix(self.background, self.sidebar, 0.20),
                        mix(self.background, self.sidebar, 0.85),
                    ),
                    ThemePreset::TokyoNight => (
                        mix(self.background, self.accent_start, 0.05),
                        mix(self.background, self.elevated, 0.25),
                    ),
                    ThemePreset::CatppuccinMocha => (
                        mix(self.background, self.elevated, 0.08),
                        mix(self.background, self.accent_start, 0.10),
                    ),
                    ThemePreset::Nord => (
                        mix(self.background, self.accent_start, 0.06),
                        mix(self.background, self.sidebar, 0.80),
                    ),
                    ThemePreset::Oceanic => (
                        mix(self.background, self.accent_start, 0.06),
                        mix(self.background, self.accent_end, 0.12),
                    ),
                    ThemePreset::Ultraviolet => (
                        mix(self.background, self.accent_end, 0.08),
                        mix(self.background, self.accent_start, 0.08),
                    ),
                    ThemePreset::Porcelain => (
                        mix(self.background, self.elevated, 0.85),
                        mix(self.background, self.sidebar, 0.80),
                    ),
                    _ => (self.background, self.sidebar),
                };
                let painter = ui.painter();
                painter.add(vertical_gradient_shape(rect, top, bottom));
                let band = Rect::from_min_size(rect.min, vec2(rect.width(), 2.0));
                self.selection_gradient(painter, band, 0.0);
            }
        }
    }

    /// Paint the styled page background using the current page rect.
    pub fn paint_page_background(&self, ui: &Ui) {
        self.paint_background(ui, ui.max_rect());
    }

    fn paint_aero_background(&self, ui: &Ui, rect: Rect) {
        let painter = ui.painter();
        let sky_top = mix(self.background, self.accent_start, 0.42);
        let sky_bottom = mix(self.background, self.elevated, 0.78);
        painter.add(vertical_gradient_shape(rect, sky_top, sky_bottom));

        // Soft sun glow in the upper right.
        let sun = pos2(
            rect.right() - rect.width() * 0.18,
            rect.top() + rect.height() * 0.16,
        );
        let sun_radius = (rect.width().min(rect.height()) * 0.22).clamp(60.0, 180.0);
        for step in 0..3u8 {
            let scale = 1.0 - f32::from(step) * 0.22;
            painter.circle_filled(
                sun,
                sun_radius * scale,
                with_alpha(Color32::WHITE, 12 + step * 6),
            );
        }

        // Green meadow band along the bottom edge.
        let meadow_height = (rect.height() * 0.20)
            .clamp(64.0, 170.0)
            .min(rect.height() * 0.45);
        let meadow = Rect::from_min_max(pos2(rect.left(), rect.bottom() - meadow_height), rect.max);
        let meadow_top = mix(self.success, self.elevated, 0.48);
        let meadow_bottom = mix(self.success, self.background, 0.18);
        painter.add(vertical_gradient_shape(meadow, meadow_top, meadow_bottom));
        let horizon = Rect::from_min_size(meadow.min, vec2(meadow.width(), 1.5));
        painter.rect_filled(horizon, CornerRadius::ZERO, with_alpha(Color32::WHITE, 96));

        // Slow floating bubbles, static when reduced motion is enabled.
        let animations = anim::Animations::from_ctx(ui.ctx());
        let time = if animations.enabled() {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
            ui.ctx().input(|i| i.time) as f32
        } else {
            0.0
        };
        for index in 0..16u8 {
            let seed = f32::from(index) * 7.129 + 1.37;
            let r1 = ((seed * 12.9898).sin() * 43_758.547).rem_euclid(1.0);
            let r2 = ((seed * 78.233).sin() * 24_634.635).rem_euclid(1.0);
            let r3 = ((seed * 37.719).sin() * 14375.8543).rem_euclid(1.0);
            let radius = 3.0 + r3 * (rect.width().min(720.0) * 0.014).clamp(4.0, 14.0);
            let speed = 0.010 + r2 * 0.016;
            let travel = (r2 + time * speed).rem_euclid(1.0);
            let usable_w = (rect.width() - radius * 2.0).max(0.0);
            let usable_h = (rect.height() - radius * 2.0).max(0.0);
            let wobble = (time * 0.25 + f32::from(index) * 1.7).sin() * (4.0 + r3 * 6.0);
            let min_x = rect.left() + radius;
            let max_x = (rect.right() - radius).max(min_x);
            let x = (min_x + r1 * usable_w + wobble).clamp(min_x, max_x);
            let y = rect.bottom() - radius - travel * usable_h;
            let center = pos2(x, y);
            let fill = with_alpha(mix(self.elevated, self.accent_start, 0.35), 36);
            painter.circle_filled(center, radius, fill);
            painter.circle_stroke(
                center,
                radius,
                Stroke::new(1.0, with_alpha(Color32::WHITE, 110)),
            );
            painter.circle_filled(
                pos2(x - radius * 0.35, y - radius * 0.35),
                (radius * 0.22).max(1.0),
                with_alpha(Color32::WHITE, 150),
            );
        }
    }

    fn paint_glass_background(&self, ui: &Ui, rect: Rect) {
        let painter = ui.painter();
        let top = mix(self.background, self.accent_start, 0.10);
        let bottom = mix(self.background, self.accent_end, 0.14);
        painter.add(vertical_gradient_shape(rect, top, bottom));

        let min_dim = rect.width().min(rect.height());
        paint_soft_glow(
            painter,
            pos2(
                rect.right() - rect.width() * 0.15,
                rect.top() + rect.height() * 0.18,
            ),
            min_dim * 0.30,
            with_alpha(self.accent_start, 28),
        );
        paint_soft_glow(
            painter,
            pos2(
                rect.left() + rect.width() * 0.12,
                rect.bottom() - rect.height() * 0.15,
            ),
            min_dim * 0.36,
            with_alpha(self.accent_end, 24),
        );

        let reflection_height = (rect.height() * 0.20).clamp(40.0, 180.0).min(rect.height());
        let reflection = Rect::from_min_size(rect.min, vec2(rect.width(), reflection_height));
        painter.add(vertical_gradient_shape(
            reflection,
            with_alpha(Color32::WHITE, 22),
            with_alpha(Color32::WHITE, 0),
        ));
    }

    /// Paint the styled sidebar background behind navigation items.
    pub fn paint_sidebar_background(&self, ui: &Ui) {
        let rect = ui.max_rect();
        let painter = ui.painter();
        match self.preset {
            ThemePreset::Classic => {
                painter.rect_filled(rect, CornerRadius::ZERO, self.sidebar);
            }
            ThemePreset::FrutigerAero => {
                let (top, bottom) = self.sidebar_background_gradient();
                painter.add(vertical_gradient_shape(rect, top, bottom));
                let band_height = self.aero_meadow_band_height(rect.height());
                let band =
                    Rect::from_min_max(pos2(rect.left(), rect.bottom() - band_height), rect.max);
                let (meadow_top, meadow_bottom) = self.aero_meadow_colors();
                painter.add(vertical_gradient_shape(
                    band,
                    with_alpha(meadow_top, 170),
                    with_alpha(meadow_bottom, 210),
                ));
                let horizon = Rect::from_min_size(band.min, vec2(band.width(), 1.5));
                painter.rect_filled(horizon, CornerRadius::ZERO, with_alpha(Color32::WHITE, 96));
                // Keep the footer legible over the meadow band (bug #6).
                painter.rect_filled(band, CornerRadius::ZERO, self.sidebar_footer_scrim());
            }
            ThemePreset::Glass => {
                let (top, bottom) = self.sidebar_background_gradient();
                painter.add(vertical_gradient_shape(rect, top, bottom));
                let sheen_height = (rect.height() * 0.18).clamp(30.0, 120.0).min(rect.height());
                let sheen = Rect::from_min_size(rect.min, vec2(rect.width(), sheen_height));
                painter.add(vertical_gradient_shape(
                    sheen,
                    with_alpha(Color32::WHITE, 14),
                    with_alpha(Color32::WHITE, 0),
                ));
            }
            _ => {
                let (top, bottom) = self.sidebar_background_gradient();
                painter.add(vertical_gradient_shape(rect, top, bottom));
            }
        }
    }

    fn aero_meadow_band_height(&self, sidebar_height: f32) -> f32 {
        (sidebar_height * 0.12)
            .clamp(30.0, 100.0)
            .min(sidebar_height)
    }

    /// Card container that scales up subtly while the pointer is over it.
    pub fn hover_card<R>(
        &self,
        ui: &mut Ui,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R> {
        let ctx = ui.ctx().clone();
        let layer_id = ui.layer_id();
        let start = anim::layer_start(&ctx, layer_id);
        let inner = self.card().show(ui, add_contents);
        let end = anim::layer_end(&ctx, layer_id);
        let hovered = ui.rect_contains_pointer(inner.response.rect);
        let scale = anim::hover_scale(
            &ctx,
            inner.response.id.with("card_hover_scale"),
            hovered,
            0.02,
        );
        anim::scale_shapes(&ctx, layer_id, start, end, inner.response.rect, scale);
        inner
    }

    /// Modal dialog frame with card styling and a stronger shadow.
    pub fn modal_frame(&self) -> Frame {
        match self.style {
            ThemeStyle::FrutigerAero => Frame::new()
                .fill(self.elevated)
                .stroke(Stroke::new(1.2, self.border_color))
                .corner_radius(CornerRadius::same(18))
                .inner_margin(Margin::same(18))
                .shadow(Shadow {
                    offset: [0, 10],
                    blur: 28,
                    spread: 0,
                    color: with_alpha(mix(self.shadow_color(), self.accent_start, 0.25), 130),
                }),
            ThemeStyle::Glass => Frame::new()
                .fill(with_alpha(self.card_bg, 232))
                .stroke(Stroke::new(
                    0.8,
                    with_alpha(mix(self.border_color, self.text, 0.2), 210),
                ))
                .corner_radius(CornerRadius::same(24))
                .inner_margin(Margin::same(18))
                .shadow(Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: with_alpha(Color32::BLACK, 110),
                }),
            ThemeStyle::Standard => Frame::new()
                .fill(self.card_bg)
                .stroke(Stroke::new(1.0, mix(self.border_color, self.focus, 0.35)))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(18))
                .shadow(Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: self.shadow_color(),
                }),
        }
    }

    /// Sidebar panel container.
    pub fn sidebar_frame(&self) -> Frame {
        let stroke = match self.style {
            ThemeStyle::FrutigerAero => Stroke::new(1.2, with_alpha(self.border_color, 235)),
            ThemeStyle::Glass => Stroke::new(
                0.8,
                with_alpha(mix(self.border_color, self.text, 0.18), 190),
            ),
            ThemeStyle::Standard => Stroke::new(1.0, self.border_color),
        };
        Frame::new()
            .fill(self.sidebar)
            .stroke(stroke)
            .inner_margin(Margin::same(16))
    }

    /// Main content panel background with consistent 16px padding.
    pub fn page_frame(&self) -> Frame {
        Frame::new()
            .fill(self.background)
            .inner_margin(Margin::same(PAGE_MARGIN))
    }

    /// Accent strip used beside the wordmark.
    pub fn logo_accent(&self, ui: &mut Ui, width: f32) -> Response {
        let (rect, response) = ui.allocate_exact_size(vec2(width, 3.0), Sense::hover());
        self.gradient_rect(ui.painter(), rect, 1.5);
        response
    }

    /// Draw a muted section heading.
    pub fn section_heading(&self, ui: &mut Ui, text: &str) {
        ui.add(egui::Label::new(RichText::new(text).size(20.0).strong().color(self.text)).wrap());
    }

    /// Draw a small label/value pair, wrapping on narrow widths.
    pub fn field_row(&self, ui: &mut Ui, label: &str, value: &str) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(label).color(self.text_secondary));
            ui.add(egui::Label::new(RichText::new(value).color(self.text)).wrap());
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

    fn paint_button_highlight(
        &self,
        painter: &Painter,
        rect: Rect,
        radius: u8,
        primary: bool,
        enabled: bool,
    ) {
        if !enabled || rect.width() <= 2.0 || rect.height() <= 2.0 {
            return;
        }
        match self.style {
            ThemeStyle::FrutigerAero => {
                let sheen_height = (rect.height() * 0.46).clamp(2.0, rect.height() * 0.5);
                let sheen = Rect::from_min_size(
                    rect.min + vec2(1.0, 1.0),
                    vec2((rect.width() - 2.0).max(0.0), sheen_height),
                );
                let alpha = if primary { 92 } else { 60 };
                painter.add(egui::Shape::Rect(RectShape::filled(
                    sheen,
                    CornerRadius {
                        nw: radius.saturating_sub(1),
                        ne: radius.saturating_sub(1),
                        sw: radius / 2,
                        se: radius / 2,
                    },
                    with_alpha(Color32::WHITE, alpha),
                )));
                let spec = Rect::from_min_size(
                    rect.min + vec2(rect.width() * 0.12, 2.5),
                    vec2((rect.width() * 0.4).max(8.0), 1.5),
                );
                painter.rect_filled(spec, CornerRadius::same(1), with_alpha(Color32::WHITE, 160));
            }
            ThemeStyle::Glass => {
                let inset = f32::from(radius) * 0.6;
                let top_line = Rect::from_min_size(
                    rect.min + vec2(inset, 1.0),
                    vec2((rect.width() - inset * 2.0).max(0.0), 1.0),
                );
                painter.rect_filled(
                    top_line,
                    CornerRadius::same(1),
                    with_alpha(Color32::WHITE, 80),
                );
                if primary {
                    let gloss_height = (rect.height() * 0.42).clamp(2.0, rect.height() * 0.5);
                    let gloss = Rect::from_min_size(
                        rect.min + vec2(1.5, 1.5),
                        vec2((rect.width() - 3.0).max(0.0), gloss_height),
                    );
                    painter.add(egui::Shape::Rect(RectShape::filled(
                        gloss,
                        CornerRadius {
                            nw: radius.saturating_sub(2),
                            ne: radius.saturating_sub(2),
                            sw: 2,
                            se: 2,
                        },
                        with_alpha(Color32::WHITE, 36),
                    )));
                }
            }
            ThemeStyle::Standard => {}
        }
    }

    /// Standard button with hover, press and disabled states.
    pub fn button(&self, ui: &mut Ui, label: &str, primary: bool, enabled: bool) -> Response {
        let text_color = if !enabled {
            if primary {
                contrast_text_on(
                    mix(self.card_bg, self.accent_end, 0.35),
                    self.text,
                    Color32::BLACK,
                )
            } else {
                self.text_secondary
            }
        } else if primary {
            self.accent_text()
        } else {
            self.text
        };
        let galley =
            ui.painter()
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
        let focused = enabled && response.has_focus();
        let ctx = ui.ctx().clone();
        let scale = if primary && enabled {
            anim::hover_scale(&ctx, response.id.with("hover_scale"), hovered, 0.03)
        } else {
            1.0
        };
        let draw_rect = Rect::from_center_size(rect.center(), rect.size() * scale);
        let radius = self.control_radius();
        let border = if hovered || focused {
            self.focus
        } else if primary {
            self.accent_start
        } else {
            self.border_color
        };
        let painter = ui.painter();
        if primary && enabled {
            let glow = anim::animate_bool(
                &ctx,
                response.id.with("glow"),
                hovered || focused,
                anim::HOVER_TIME,
            );
            if glow > 0.01 {
                let shape = RectShape::filled(
                    draw_rect.expand(3.0),
                    CornerRadius::same(radius + 2),
                    with_alpha(self.accent_end, (90.0 * glow) as u8),
                )
                .with_blur_width(12.0);
                painter.add(egui::Shape::Rect(shape));
            }
        }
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
            paint_gradient_rect_phase(
                painter,
                draw_rect,
                f32::from(radius),
                start,
                end,
                anim::gradient_phase(&ctx),
            );
        } else {
            let (base_bg, hover_bg) = match self.style {
                ThemeStyle::Glass => (with_alpha(self.card_bg, 170), with_alpha(self.hover, 205)),
                ThemeStyle::FrutigerAero => {
                    (with_alpha(self.card_bg, 225), with_alpha(self.hover, 235))
                }
                ThemeStyle::Standard => (self.card_bg, self.hover),
            };
            let bg = if !enabled {
                base_bg
            } else if down {
                self.soft(self.accent_start, 0.32)
            } else if hovered {
                hover_bg
            } else {
                base_bg
            };
            painter.rect_filled(draw_rect, CornerRadius::same(radius), bg);
        }
        self.paint_button_highlight(painter, draw_rect, radius, primary, enabled);
        painter.rect_stroke(
            draw_rect,
            CornerRadius::same(radius),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        if focused {
            painter.rect_stroke(
                draw_rect.expand(2.0),
                CornerRadius::same(radius + 2),
                Stroke::new(2.0, self.focus),
                StrokeKind::Inside,
            );
        }
        painter.text(
            draw_rect.center(),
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
        let width = ui.available_width().clamp(180.0, 460.0);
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
        let focused = enabled && response.has_focus();
        let ctx = ui.ctx().clone();
        let scale = if enabled {
            anim::hover_scale(&ctx, response.id.with("hover_scale"), hovered, 0.03)
        } else {
            1.0
        };
        let draw_rect = Rect::from_center_size(rect.center(), rect.size() * scale);
        let glow = if enabled {
            anim::animate_bool(
                &ctx,
                response.id.with("glow"),
                hovered || focused,
                anim::HOVER_TIME,
            )
        } else {
            0.0
        };
        let painter = ui.painter();
        let radius = self.play_radius();
        if glow > 0.01 {
            let shape = RectShape::filled(
                draw_rect.expand(4.0),
                CornerRadius::same(radius + 2),
                with_alpha(self.accent_end, (110.0 * glow) as u8),
            )
            .with_blur_width(16.0);
            painter.add(egui::Shape::Rect(shape));
        }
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
        let border = if hovered || focused {
            self.focus
        } else {
            self.accent_start
        };
        paint_gradient_rect_phase(
            painter,
            draw_rect,
            f32::from(radius),
            start,
            end,
            anim::gradient_phase(&ctx),
        );
        self.paint_button_highlight(painter, draw_rect, radius, true, enabled);
        painter.rect_stroke(
            draw_rect,
            CornerRadius::same(radius),
            Stroke::new(if hovered || focused { 2.0 } else { 1.0 }, border),
            StrokeKind::Inside,
        );
        if focused {
            painter.rect_stroke(
                draw_rect.expand(2.0),
                CornerRadius::same(radius + 2),
                Stroke::new(2.0, self.focus),
                StrokeKind::Inside,
            );
        }
        painter.text(
            draw_rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(24.0),
            if enabled {
                self.accent_text()
            } else {
                contrast_text_on(
                    mix(self.card_bg, self.accent_end, 0.35),
                    self.text,
                    Color32::BLACK,
                )
            },
        );
        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }

    /// Sidebar navigation item with active gradient and hover states.
    pub fn nav_item(&self, ui: &mut Ui, label: &str, active: bool) -> Response {
        let width = ui.available_width().max(40.0);
        let (rect, response) = ui.allocate_exact_size(vec2(width, 42.0), Sense::click());
        let hovered = response.hovered();
        let painter = ui.painter();
        let radius = self.control_radius();
        let active_text = self.accent_text();
        if active {
            self.gradient_rect(painter, rect, f32::from(radius));
            self.paint_button_highlight(painter, rect, radius, true, true);
        } else if hovered {
            painter.rect_filled(rect, CornerRadius::same(radius), self.hover);
        }
        if active {
            let bar = Rect::from_min_size(
                egui::pos2(rect.left() + 2.0, rect.top() + 8.0),
                vec2(3.0, rect.height() - 16.0),
            );
            painter.rect_filled(bar, CornerRadius::same(2), active_text);
        }
        painter.text(
            egui::pos2(rect.left() + 16.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(15.0),
            if active {
                active_text
            } else if hovered {
                self.text
            } else {
                self.text_secondary
            },
        );
        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(2.0),
                CornerRadius::same(radius + 2),
                Stroke::new(2.0, self.focus),
                StrokeKind::Inside,
            );
        }
        response.on_hover_cursor(CursorIcon::PointingHand)
    }

    /// Square icon button used by the sidebar toggle and compact navigation.
    pub fn icon_button(&self, ui: &mut Ui, glyph: &str, tooltip: &str, active: bool) -> Response {
        let (rect, response) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
        let hovered = response.hovered();
        let focused = response.has_focus();
        let ctx = ui.ctx().clone();
        let painter = ui.painter();
        let radius = self.control_radius();
        if active {
            let phase = anim::gradient_phase(&ctx);
            paint_gradient_rect_phase(
                painter,
                rect,
                f32::from(radius),
                self.accent_start,
                self.accent_end,
                phase,
            );
            self.paint_button_highlight(painter, rect, radius, true, true);
        } else if hovered {
            painter.rect_filled(rect, CornerRadius::same(radius), self.hover);
        }
        painter.rect_stroke(
            rect,
            CornerRadius::same(radius),
            Stroke::new(
                1.0,
                if focused || hovered {
                    self.focus
                } else {
                    self.border_color
                },
            ),
            StrokeKind::Inside,
        );
        if focused {
            painter.rect_stroke(
                rect.expand(2.0),
                CornerRadius::same(radius + 2),
                Stroke::new(2.0, self.focus),
                StrokeKind::Inside,
            );
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            glyph,
            FontId::proportional(16.0),
            if active {
                self.accent_text()
            } else if hovered {
                self.text
            } else {
                self.text_secondary
            },
        );
        response
            .on_hover_text(tooltip.to_owned())
            .on_hover_cursor(CursorIcon::PointingHand)
    }

    /// Progress bar with an animated accent gradient fill and smooth updates.
    pub fn progress_bar(&self, ui: &mut Ui, fraction: f32, text: &str) -> Response {
        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
        let ctx = ui.ctx().clone();
        let target = fraction.clamp(0.0, 1.0);
        let fraction = anim::animate_value(
            &ctx,
            response.id.with("progress_fraction"),
            target,
            anim::PROGRESS_TIME,
        )
        .clamp(0.0, 1.0);
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(6), self.elevated);
        painter.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0, self.border_color),
            StrokeKind::Inside,
        );
        if fraction > 0.0 {
            let inner = rect.shrink(2.0);
            let fill_width = (inner.width() * fraction).max(2.0);
            let fill_rect = Rect::from_min_size(inner.min, vec2(fill_width, inner.height()));
            paint_gradient_rect_phase(
                painter,
                fill_rect,
                4.0,
                self.accent_start,
                self.accent_end,
                anim::gradient_phase(&ctx),
            );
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

/// Card container returned by [`Theme::card`]. For styled presets it inserts
/// background-only decoration shapes behind the card content.
pub struct CardFrame {
    theme: Theme,
    frame: Frame,
}

impl CardFrame {
    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        if self.theme.style == ThemeStyle::Standard {
            return self.frame.show(ui, add_contents);
        }
        let CardFrame { theme, frame } = self;
        let mut prepared = frame.begin(ui);
        // Reserve a paint slot after the frame fill but before child content.
        let decoration_idx = ui.painter().add(egui::Shape::Noop);
        let inner = add_contents(&mut prepared.content_ui);
        let response = prepared.end(ui);
        ui.painter()
            .set(decoration_idx, card_decoration(&theme, response.rect));
        InnerResponse::new(inner, response)
    }
}

fn card_decoration(theme: &Theme, rect: Rect) -> egui::Shape {
    let radius = theme.card_radius();
    let inner = rect.shrink(1.0);
    if inner.width() <= 4.0 || inner.height() <= 4.0 {
        return egui::Shape::Noop;
    }
    match theme.style {
        ThemeStyle::FrutigerAero => {
            let sheen_height = (inner.height() * 0.38).clamp(6.0, 34.0);
            let sheen_rect = Rect::from_min_size(
                inner.min + vec2(1.0, 1.0),
                vec2((inner.width() - 2.0).max(0.0), sheen_height),
            );
            let sheen = RectShape::filled(
                sheen_rect,
                CornerRadius {
                    nw: radius.saturating_sub(1),
                    ne: radius.saturating_sub(1),
                    sw: 8,
                    se: 8,
                },
                with_alpha(Color32::WHITE, 96),
            );
            let inset = radius as f32 + 2.0;
            let highlight = RectShape::filled(
                Rect::from_min_size(
                    inner.min + vec2(inset, 1.5),
                    vec2((inner.width() - inset * 2.0).max(0.0), 1.5),
                ),
                CornerRadius::same(1),
                with_alpha(Color32::WHITE, 185),
            );
            let bottom_shade = RectShape::filled(
                Rect::from_min_max(
                    pos2(inner.left() + 2.0, inner.bottom() - 7.0),
                    pos2(inner.right() - 2.0, inner.bottom() - 1.0),
                ),
                CornerRadius {
                    nw: 8,
                    ne: 8,
                    sw: radius.saturating_sub(1),
                    se: radius.saturating_sub(1),
                },
                with_alpha(theme.background, 32),
            );
            egui::Shape::Vec(vec![
                egui::Shape::Rect(bottom_shade),
                egui::Shape::Rect(sheen),
                egui::Shape::Rect(highlight),
            ])
        }
        ThemeStyle::Glass => {
            // egui has no backdrop blur; approximate glass with a translucent
            // fill plus layered gradient, sheen and a hairline inner rim.
            let mut shapes = Vec::new();
            if let Some(gradient) = gradient_mesh_shape(
                inner,
                radius as f32,
                with_alpha(theme.accent_start, 22),
                with_alpha(theme.accent_end, 10),
                0.0,
            ) {
                shapes.push(gradient);
            }
            let sheen_height = (inner.height() * 0.28).clamp(4.0, 24.0);
            shapes.push(egui::Shape::Rect(RectShape::filled(
                Rect::from_min_size(inner.min, vec2(inner.width(), sheen_height)),
                CornerRadius {
                    nw: radius,
                    ne: radius,
                    sw: 4,
                    se: 4,
                },
                with_alpha(Color32::WHITE, 16),
            )));
            // Offset refraction sheen: a narrower band shifted from the top
            // left so the panel reads as a curved, liquid glass surface.
            let offset_sheen = Rect::from_min_size(
                inner.min + vec2(4.0, 2.0),
                vec2(
                    (inner.width() - 16.0).max(0.0),
                    (inner.height() * 0.22).clamp(4.0, 16.0),
                ),
            );
            if let Some(shape) = gradient_mesh_shape(
                offset_sheen,
                radius.saturating_sub(4) as f32,
                with_alpha(Color32::WHITE, 30),
                with_alpha(Color32::WHITE, 0),
                0.0,
            ) {
                shapes.push(shape);
            }
            shapes.push(egui::Shape::Rect(RectShape::stroke(
                inner,
                CornerRadius::same(radius),
                Stroke::new(0.7, with_alpha(theme.text, 34)),
                StrokeKind::Inside,
            )));
            egui::Shape::Vec(shapes)
        }
        ThemeStyle::Standard => egui::Shape::Noop,
    }
}

fn paint_soft_glow(painter: &Painter, center: egui::Pos2, radius: f32, color: Color32) {
    const LAYERS: u8 = 6;
    let alpha = color.a();
    for layer in 0..LAYERS {
        let t = f32::from(layer + 1) / f32::from(LAYERS);
        let r = radius * (1.0 - t * 0.72);
        painter.circle_filled(center, r, with_alpha(color, (alpha / LAYERS).max(2)));
    }
}

fn vertical_gradient_shape(rect: Rect, top: Color32, bottom: Color32) -> egui::Shape {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    egui::Shape::mesh(mesh)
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
            style: ThemeStyle::Standard,
            preset: ThemePreset::Classic,
        }
    });
    &CLASSIC
}

const MIN_TEXT_CONTRAST: f32 = 4.5;

/// WCAG 2.x relative luminance of an sRGB color.
pub fn relative_luminance(color: Color32) -> f32 {
    fn linear(channel: u8) -> f32 {
        let value = channel as f32 / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
}

/// WCAG 2.x contrast ratio between two colors (>= 1.0).
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let luminance_a = relative_luminance(a);
    let luminance_b = relative_luminance(b);
    let (lighter, darker) = if luminance_a >= luminance_b {
        (luminance_a, luminance_b)
    } else {
        (luminance_b, luminance_a)
    };
    (lighter + 0.05) / (darker + 0.05)
}

/// Pick whichever of `light_text` / `dark_text` has the higher WCAG contrast
/// against `background`. Ties keep `light_text`.
pub fn contrast_text_on(background: Color32, light_text: Color32, dark_text: Color32) -> Color32 {
    if contrast_ratio(light_text, background) >= contrast_ratio(dark_text, background) {
        light_text
    } else {
        dark_text
    }
}

fn minimum_surface_contrast(color: Color32, surfaces: &[Color32]) -> f32 {
    surfaces
        .iter()
        .map(|surface| contrast_ratio(color, *surface))
        .fold(f32::INFINITY, f32::min)
}

fn search_contrast_color(
    color: Color32,
    target: Color32,
    surfaces: &[Color32],
    min_ratio: f32,
) -> Option<(f32, Color32)> {
    for step in 1..=64 {
        let t = step as f32 / 64.0;
        let candidate = mix(color, target, t);
        if minimum_surface_contrast(candidate, surfaces) >= min_ratio {
            return Some((t, candidate));
        }
    }
    None
}

/// Adjust a rendered text color toward black or white until it reaches
/// `min_ratio` on every surface, preferring the smaller adjustment. Used only
/// at render-resolution time; stored theme tokens stay untouched.
fn ensure_surface_contrast(color: Color32, surfaces: &[Color32], min_ratio: f32) -> Color32 {
    if surfaces.is_empty() || minimum_surface_contrast(color, surfaces) >= min_ratio {
        return color;
    }
    let darker = search_contrast_color(color, Color32::BLACK, surfaces, min_ratio);
    let lighter = search_contrast_color(color, Color32::WHITE, surfaces, min_ratio);
    match (darker, lighter) {
        (Some((dark_t, dark)), Some((light_t, light))) => {
            if dark_t <= light_t {
                dark
            } else {
                light
            }
        }
        (Some((_, dark)), None) => dark,
        (None, Some((_, light))) => light,
        (None, None) => {
            let black = mix(color, Color32::BLACK, 1.0);
            let white = mix(color, Color32::WHITE, 1.0);
            if minimum_surface_contrast(black, surfaces)
                >= minimum_surface_contrast(white, surfaces)
            {
                black
            } else {
                white
            }
        }
    }
}

/// Paint a horizontal linear gradient inside a rounded rectangle.
pub fn paint_gradient_rect(
    painter: &Painter,
    rect: Rect,
    corner_radius: f32,
    start: Color32,
    end: Color32,
) {
    paint_gradient_rect_phase(painter, rect, corner_radius, start, end, 0.0);
}

/// Build a horizontal rounded-rect gradient mesh, or `None` for empty rects.
fn gradient_mesh_shape(
    rect: Rect,
    corner_radius: f32,
    start: Color32,
    end: Color32,
    phase: f32,
) -> Option<egui::Shape> {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    let radius = corner_radius
        .max(0.0)
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5);
    let shift = 0.12 * (phase * std::f32::consts::TAU).sin();
    let color_at = |x: f32| {
        let t = ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let base = mix(start, end, t);
        if shift >= 0.0 {
            mix(base, end, shift)
        } else {
            mix(base, start, -shift)
        }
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
            (rect.left_top() + vec2(radius, radius), PI, 1.5 * PI),
            (rect.right_top() + vec2(-radius, radius), 1.5 * PI, 2.0 * PI),
            (rect.right_bottom() + vec2(-radius, -radius), 0.0, 0.5 * PI),
            (rect.left_bottom() + vec2(radius, -radius), 0.5 * PI, PI),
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
    Some(egui::Shape::mesh(mesh))
}

/// Paint a horizontal gradient whose color stops drift subtly with `phase`.
pub fn paint_gradient_rect_phase(
    painter: &Painter,
    rect: Rect,
    corner_radius: f32,
    start: Color32,
    end: Color32,
    phase: f32,
) {
    if let Some(shape) = gradient_mesh_shape(rect, corner_radius, start, end, phase) {
        painter.add(shape);
    }
}

/// Add an alpha channel to a theme color.
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Composite a (possibly translucent) `src` over an opaque `dst`, matching
/// egui's premultiplied-alpha framebuffer blend.
fn composite_over(src: Color32, dst: Color32) -> Color32 {
    let inverse = 1.0 - f32::from(src.a()) / 255.0;
    let blend = |over: u8, under: u8| {
        (f32::from(over) + f32::from(under) * inverse)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(
        blend(src.r(), dst.r()),
        blend(src.g(), dst.g()),
        blend(src.b(), dst.b()),
    )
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

#[cfg(test)]
mod tests {
    use super::*;
    use rosty_core::theme::{PRESET_IDS, builtin, builtin_themes, classic};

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
    fn contrast_text_switches_on_light_and_dark_accents() {
        let white = Color32::WHITE;
        let dark = parse_hex_color("#0B0B0D").unwrap();
        assert_eq!(
            contrast_text_on(parse_hex_color("#FF7A18").unwrap(), white, dark),
            dark
        );
        assert_eq!(
            contrast_text_on(parse_hex_color("#282A36").unwrap(), white, dark),
            white
        );
        assert_eq!(
            contrast_text_on(parse_hex_color("#EA7635").unwrap(), white, dark),
            dark
        );
        assert_eq!(
            contrast_text_on(parse_hex_color("#BB9AF7").unwrap(), white, dark),
            dark
        );
        assert_eq!(
            contrast_text_on(parse_hex_color("#111111").unwrap(), white, dark),
            white
        );
        assert!(contrast_ratio(white, Color32::BLACK) > 20.9);
        assert!((contrast_ratio(white, Color32::WHITE) - 1.0).abs() < 0.001);
    }

    #[test]
    fn porcelain_rendered_secondary_meets_contrast_on_all_surfaces() {
        let porcelain = Theme::from_core(&builtin("porcelain").expect("porcelain preset"));
        for surface in [
            porcelain.background,
            porcelain.sidebar,
            porcelain.card_bg,
            porcelain.elevated,
        ] {
            let ratio = contrast_ratio(porcelain.text_secondary, surface);
            assert!(
                ratio >= MIN_TEXT_CONTRAST,
                "secondary contrast {ratio:.2} below {MIN_TEXT_CONTRAST} on {surface:?}"
            );
        }
        // Stored token stays untouched.
        let core = builtin("porcelain").unwrap();
        assert_eq!(core.colors.text_secondary, "#6E6A63");
    }

    #[test]
    fn new_presets_tokens_style_and_contrast_match_contract() {
        let aero = builtin("frutiger_aero").expect("frutiger aero preset");
        assert_eq!(aero.name, "Frutiger Aero");
        assert_eq!(aero.colors.background, "#BDE3F5");
        assert_eq!(aero.colors.sidebar, "#D8EEF8");
        assert_eq!(aero.colors.card, "#EAF6FB");
        assert_eq!(aero.colors.elevated, "#FFFFFF");
        assert_eq!(aero.colors.text, "#0B3B54");
        assert_eq!(aero.colors.text_secondary, "#4A7285");
        assert_eq!(aero.colors.border, "#A8D4E8");
        assert_eq!(aero.colors.accent_start, "#3FA9F5");
        assert_eq!(aero.colors.accent_end, "#7FE0C3");
        assert_eq!(aero.colors.hover, "#D2EEFA");
        assert_eq!(aero.colors.focus, "#0B8ED0");
        assert_eq!(aero.colors.selection, "#3FA9F5");
        let aero_ui = Theme::from_core(&aero);
        assert_eq!(aero_ui.style, ThemeStyle::FrutigerAero);
        for color in [aero_ui.success, aero_ui.warning, aero_ui.error] {
            for surface in [
                aero_ui.background,
                aero_ui.sidebar,
                aero_ui.card_bg,
                aero_ui.elevated,
            ] {
                let ratio = contrast_ratio(color, surface);
                assert!(ratio >= MIN_TEXT_CONTRAST, "aero contrast {ratio:.2}");
            }
        }
        for surface in [
            aero_ui.background,
            aero_ui.sidebar,
            aero_ui.card_bg,
            aero_ui.elevated,
        ] {
            let ratio = contrast_ratio(aero_ui.text_secondary, surface);
            assert!(
                ratio >= MIN_TEXT_CONTRAST,
                "aero secondary contrast {ratio:.2}"
            );
        }

        let glass = builtin("glass").expect("glass preset");
        assert_eq!(glass.name, "Glass");
        assert_eq!(glass.colors.background, "#0F1117");
        assert_eq!(glass.colors.sidebar, "#161A24");
        assert_eq!(glass.colors.card, "#1C2230");
        assert_eq!(glass.colors.elevated, "#242B3D");
        assert_eq!(glass.colors.text, "#F4F6FB");
        assert_eq!(glass.colors.text_secondary, "#9AA5B8");
        assert_eq!(glass.colors.border, "#2E3648");
        assert_eq!(glass.colors.accent_start, "#5EEAD4");
        assert_eq!(glass.colors.accent_end, "#818CF8");
        assert_eq!(glass.colors.hover, "#242B3D");
        assert_eq!(glass.colors.focus, "#5EEAD4");
        assert_eq!(glass.colors.selection, "#5EEAD4");
        let glass_ui = Theme::from_core(&glass);
        assert_eq!(glass_ui.style, ThemeStyle::Glass);
        for color in [glass_ui.success, glass_ui.warning, glass_ui.error] {
            for surface in [
                glass_ui.background,
                glass_ui.sidebar,
                glass_ui.card_bg,
                glass_ui.elevated,
            ] {
                let ratio = contrast_ratio(color, surface);
                assert!(ratio >= MIN_TEXT_CONTRAST, "glass contrast {ratio:.2}");
            }
        }
        assert_eq!(
            Theme::from_core(&builtin("classic").unwrap()).style,
            ThemeStyle::Standard
        );
        assert_eq!(
            &PRESET_IDS[PRESET_IDS.len() - 2..],
            &["frutiger_aero", "glass"]
        );
    }

    #[test]
    fn accent_and_selection_text_are_contrast_aware() {
        let classic = Theme::from_core(&builtin("classic").unwrap());
        let porcelain = Theme::from_core(&builtin("porcelain").unwrap());
        assert!(contrast_ratio(classic.accent_text(), classic.accent_end) >= 4.5);
        assert!(contrast_ratio(porcelain.accent_text(), porcelain.accent_end) >= 4.5);
        assert!(contrast_ratio(classic.selection_text(), classic.selection) >= 4.5);
        assert!(contrast_ratio(porcelain.selection_text(), porcelain.selection) >= 4.5);
    }

    #[test]
    fn secondary_text_meets_wcag_on_painted_sidebar_and_footer_backgrounds() {
        for id in PRESET_IDS {
            let theme = Theme::from_core(&builtin(id).expect("builtin preset"));
            let surfaces = theme.secondary_contrast_surfaces();
            let min_ratio = surfaces
                .iter()
                .map(|surface| contrast_ratio(theme.text_secondary, *surface))
                .fold(f32::INFINITY, f32::min);
            assert!(
                min_ratio >= MIN_TEXT_CONTRAST,
                "theme `{id}` secondary text contrast {min_ratio:.2} below {MIN_TEXT_CONTRAST} on a painted sidebar surface"
            );
        }

        // Bug #6: Frutiger Aero footer text over the scrimmed meadow band.
        let aero = Theme::from_core(&builtin("frutiger_aero").expect("aero preset"));
        let (sidebar_top, sidebar_bottom) = aero.sidebar_background_gradient();
        let (meadow_top, meadow_bottom) = aero.aero_meadow_colors();
        let scrim = aero.sidebar_footer_scrim();
        let mut aero_footer_min = f32::INFINITY;
        for base in [
            sidebar_top,
            sidebar_bottom,
            mix(sidebar_top, sidebar_bottom, 0.5),
        ] {
            for (meadow, alpha) in [(meadow_top, 170u8), (meadow_bottom, 210u8)] {
                let band = composite_over(with_alpha(meadow, alpha), base);
                let footer = composite_over(scrim, band);
                aero_footer_min = aero_footer_min.min(contrast_ratio(aero.text_secondary, footer));
            }
        }
        assert!(
            aero_footer_min >= MIN_TEXT_CONTRAST,
            "Frutiger Aero footer contrast {aero_footer_min:.2} below {MIN_TEXT_CONTRAST}"
        );

        // Light-theme check: Porcelain secondary text on the painted sidebar gradient.
        let porcelain = Theme::from_core(&builtin("porcelain").expect("porcelain preset"));
        let (top, bottom) = porcelain.sidebar_background_gradient();
        let porcelain_min = [top, bottom, mix(top, bottom, 0.5)]
            .iter()
            .map(|surface| contrast_ratio(porcelain.text_secondary, *surface))
            .fold(f32::INFINITY, f32::min);
        assert!(
            porcelain_min >= MIN_TEXT_CONTRAST,
            "Porcelain secondary sidebar contrast {porcelain_min:.2} below {MIN_TEXT_CONTRAST}"
        );
    }

    #[test]
    fn home_overlay_uses_theme_palette_at_reduced_alpha() {
        for id in PRESET_IDS {
            let theme = Theme::from_core(&builtin(id).expect("builtin preset"));
            let (top, bottom) = theme.home_overlay_colors();
            assert!(top.a() > 0 && top.a() < 255);
            assert!(bottom.a() > 0 && bottom.a() < 255);
            let close = |a: u8, b: u8| a.abs_diff(b) <= 1;
            let top_rgb = top.to_srgba_unmultiplied();
            assert!(
                close(top_rgb[0], theme.card_bg.r())
                    && close(top_rgb[1], theme.card_bg.g())
                    && close(top_rgb[2], theme.card_bg.b()),
                "overlay top must use theme card_bg for `{id}`"
            );
            let expected_bottom = mix(theme.card_bg, theme.background, 0.5);
            let bottom_rgb = bottom.to_srgba_unmultiplied();
            assert!(
                close(bottom_rgb[0], expected_bottom.r())
                    && close(bottom_rgb[1], expected_bottom.g())
                    && close(bottom_rgb[2], expected_bottom.b()),
                "overlay bottom must use theme card_bg/background mix for `{id}`"
            );
            assert_ne!(top.a(), 255, "overlay must stay translucent for `{id}`");
            assert_ne!(bottom.a(), 255, "overlay must stay translucent for `{id}`");
        }
    }

    #[test]
    fn styled_cards_and_backgrounds_render_headlessly() {
        for id in PRESET_IDS {
            let ui_theme = Theme::from_core(&builtin(id).unwrap());
            let ctx = egui::Context::default();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
                    ..Default::default()
                },
                |ui| {
                    ui_theme.paint_background(ui, ui.max_rect());
                    ui_theme.paint_sidebar_background(ui);
                    ui_theme.card().show(ui, |ui| {
                        ui.label("styled card");
                    });
                    ui_theme.hover_card(ui, |ui| {
                        ui.label("hover card");
                    });
                    let _ = ui_theme.button(ui, "Primary", true, true);
                    let _ = ui_theme.button(ui, "Secondary", false, true);
                    let _ = ui_theme.play_button(ui, "Play", true);
                    let _ = ui_theme.nav_item(ui, "Home", true);
                    let _ = ui_theme.icon_button(ui, "X", "Tooltip", true);
                },
            );
            output.textures_delta.clear();
        }
    }

    #[test]
    fn every_preset_maps_to_distinct_identity() {
        assert_eq!(builtin_themes().len(), 10);
        let expected = [
            ("classic", ThemePreset::Classic, ThemeStyle::Standard),
            ("dracula", ThemePreset::Dracula, ThemeStyle::Standard),
            ("tokyo_night", ThemePreset::TokyoNight, ThemeStyle::Standard),
            (
                "catppuccin_mocha",
                ThemePreset::CatppuccinMocha,
                ThemeStyle::Standard,
            ),
            ("nord", ThemePreset::Nord, ThemeStyle::Standard),
            ("oceanic", ThemePreset::Oceanic, ThemeStyle::Standard),
            (
                "ultraviolet",
                ThemePreset::Ultraviolet,
                ThemeStyle::Standard,
            ),
            ("porcelain", ThemePreset::Porcelain, ThemeStyle::Standard),
            (
                "frutiger_aero",
                ThemePreset::FrutigerAero,
                ThemeStyle::FrutigerAero,
            ),
            ("glass", ThemePreset::Glass, ThemeStyle::Glass),
        ];
        let mut palettes = std::collections::HashSet::new();
        for (id, preset, style) in expected {
            let ui = Theme::from_core(&builtin(id).unwrap());
            assert_eq!(ui.preset, preset, "preset mismatch for {id}");
            assert_eq!(ui.style, style, "style mismatch for {id}");
            assert!(
                palettes.insert((ui.background, ui.accent_start, ui.accent_end)),
                "preset {id} shares an identical palette identity"
            );
        }
        assert_eq!(
            Theme::from_core(&builtin("classic").unwrap()).background,
            Color32::BLACK
        );
    }
}
