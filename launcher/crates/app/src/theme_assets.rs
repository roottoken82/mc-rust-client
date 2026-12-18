//! Compile-time embedded theme pack: PNG backgrounds and `themes.json`.
//!
//! The build script validates that all 10 backgrounds and manifest entries
//! exist before Rust compilation; this module only reads bytes compiled into
//! the binary and never touches the repository path at runtime.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use egui::{
    Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions, Vec2, pos2,
};
use rosty_core::theme as core_theme;
use serde::Deserialize;

use crate::theme::{Theme, ThemePreset};

/// One entry in `rosty-theme-pack/themes.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct ThemeManifestEntry {
    /// Path relative to the theme pack root, e.g. `backgrounds/classic.png`.
    pub background: String,
    /// Accent gradient stops (`[start, end]`).
    pub accent_gradient: [String; 2],
    /// Suggested font weight (`light`, `regular`, or `bold`).
    pub font_weight: String,
}

/// Parsed `themes.json`, keyed by the shared built-in preset id.
pub type ThemeManifest = BTreeMap<String, ThemeManifestEntry>;

static MANIFEST: LazyLock<ThemeManifest> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../rosty-theme-pack/themes.json"))
        .expect("embedded themes.json must be valid (validated by build.rs)")
});

static EMBEDDED_BACKGROUNDS: [(&str, &[u8]); 10] = [
    (
        "backgrounds/classic.png",
        include_bytes!("../../../../rosty-theme-pack/backgrounds/classic.png"),
    ),
    (
        "backgrounds/dracula.png",
        include_bytes!("../../../../rosty-theme-pack/backgrounds/dracula.png"),
    ),
    (
        "backgrounds/tokyo-night.png",
        include_bytes!("../../../../rosty-theme-pack/backgrounds/tokyo-night.png"),
    ),
    (
        "backgrounds/catppuccin-mocha.png",
        include_bytes!("../../../../rosty-theme-pack/backgrounds/catppuccin-mocha.png"),
    ),
    (
        "backgrounds/nord.png",
        include_bytes!("../../../../rosty-theme-pack/backgrounds/nord.png"),
    ),
    (
        "backgrounds/oceanic.png",
        include_bytes!("../../../../rosty-theme-pack/backgrounds/oceanic.png"),
    ),
    (
        "backgrounds/ultraviolet.png",
        include_bytes!("../../../../rosty-theme-pack/backgrounds/ultraviolet.png"),
    ),
    (
        "backgrounds/porcelain.png",
        include_bytes!("../../../../rosty-theme-pack/backgrounds/porcelain.png"),
    ),
    (
        "backgrounds/frutiger-aero.png",
        include_bytes!("../../../../rosty-theme-pack/backgrounds/frutiger-aero.png"),
    ),
    (
        "backgrounds/glass.png",
        include_bytes!("../../../../rosty-theme-pack/backgrounds/glass.png"),
    ),
];

/// The embedded manifest, parsed once from compile-time included JSON.
pub fn manifest() -> &'static ThemeManifest {
    &MANIFEST
}

fn preset_id(preset: ThemePreset) -> &'static str {
    match preset {
        ThemePreset::Classic => core_theme::PRESET_CLASSIC,
        ThemePreset::Dracula => core_theme::PRESET_DRACULA,
        ThemePreset::TokyoNight => core_theme::PRESET_TOKYO_NIGHT,
        ThemePreset::CatppuccinMocha => core_theme::PRESET_CATPPUCCIN_MOCHA,
        ThemePreset::Nord => core_theme::PRESET_NORD,
        ThemePreset::Oceanic => core_theme::PRESET_OCEANIC,
        ThemePreset::Ultraviolet => core_theme::PRESET_ULTRAVIOLET,
        ThemePreset::Porcelain => core_theme::PRESET_PORCELAIN,
        ThemePreset::FrutigerAero => core_theme::PRESET_FRUTIGER_AERO,
        ThemePreset::Glass => core_theme::PRESET_GLASS,
    }
}

/// PNG bytes for a built-in preset, resolved through the embedded manifest.
pub fn background_bytes(preset: ThemePreset) -> Option<&'static [u8]> {
    let entry = manifest().get(preset_id(preset))?;
    let path = entry.background.as_str();
    EMBEDDED_BACKGROUNDS
        .iter()
        .find(|(embedded_path, _)| *embedded_path == path)
        .map(|(_, bytes)| *bytes)
}

/// Per-context cache of decoded theme background textures.
#[derive(Default)]
pub struct BackgroundCache {
    textures: HashMap<ThemePreset, Option<TextureHandle>>,
}

/// Compute the normalized UV crop for `cover` scaling (proportional crop,
/// centered) of an image with `image_size` into a `target_size` rect.
pub fn cover_uv(image_size: Vec2, target_size: Vec2) -> Rect {
    if image_size.x <= 0.0 || image_size.y <= 0.0 || target_size.x <= 0.0 || target_size.y <= 0.0 {
        return Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    }
    let cover_scale = (target_size.x / image_size.x).max(target_size.y / image_size.y);
    let crop_width = (target_size.x / cover_scale / image_size.x).clamp(0.0, 1.0);
    let crop_height = (target_size.y / cover_scale / image_size.y).clamp(0.0, 1.0);
    let min = pos2((1.0 - crop_width) * 0.5, (1.0 - crop_height) * 0.5);
    Rect::from_min_max(min, pos2(min.x + crop_width, min.y + crop_height))
}

fn load_texture(ctx: &Context, preset: ThemePreset) -> Option<TextureHandle> {
    let bytes = background_bytes(preset)?;
    let rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color_image = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some(ctx.load_texture(
        format!("rosty_theme_background_{}", preset_id(preset)),
        color_image,
        TextureOptions::LINEAR,
    ))
}

/// Paint the active theme background image stretched with cover semantics
/// into `rect`, caching decoded textures per preset in `cache`.
pub fn paint_home_background(
    ctx: &Context,
    cache: &mut BackgroundCache,
    theme: &Theme,
    painter: &Painter,
    rect: Rect,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let texture = cache
        .textures
        .entry(theme.preset)
        .or_insert_with(|| load_texture(ctx, theme.preset))
        .clone();
    let Some(texture) = texture else {
        return;
    };
    let image_size = texture.resolution_vec2();
    if image_size.x <= 0.0 || image_size.y <= 0.0 {
        return;
    }
    let uv = cover_uv(image_size, rect.size());
    painter.image(texture.id(), rect, uv, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Theme, contrast_ratio};
    use egui::vec2;
    use rosty_core::theme::{PRESET_IDS, builtin};

    fn preset_for(id: &str) -> ThemePreset {
        Theme::from_core(&builtin(id).expect("builtin theme exists")).preset
    }

    #[test]
    fn manifest_maps_exactly_the_ten_builtin_presets() {
        let manifest = manifest();
        assert_eq!(manifest.len(), PRESET_IDS.len());
        for id in PRESET_IDS {
            assert!(manifest.contains_key(*id), "manifest missing `{id}`");
            let preset = preset_for(id);
            assert_eq!(preset_id(preset), *id);
            assert!(
                background_bytes(preset).is_some(),
                "no embedded background bytes for `{id}`"
            );
            let entry = &manifest[*id];
            assert!(entry.background.starts_with("backgrounds/"));
            assert!(entry.background.ends_with(".png"));
            assert!(
                entry.font_weight == "light"
                    || entry.font_weight == "regular"
                    || entry.font_weight == "bold"
            );
            assert!(
                entry
                    .accent_gradient
                    .iter()
                    .all(|stop| stop.starts_with('#') && stop.len() == 7)
            );
        }
    }

    #[test]
    fn embedded_backgrounds_decode_to_1920x1080_png() {
        for id in PRESET_IDS {
            let preset = preset_for(id);
            let bytes = background_bytes(preset).expect("embedded background exists");
            assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "{id} is not a PNG");
            let image = image::load_from_memory(bytes).expect("embedded background decodes");
            assert_eq!(image.width(), 1920, "{id} width");
            assert_eq!(image.height(), 1080, "{id} height");
        }
    }

    #[test]
    fn cover_uv_crops_proportionally_and_centers() {
        let image = vec2(1920.0, 1080.0);
        let exact = cover_uv(image, vec2(1920.0, 1080.0));
        assert!((exact.width() - 1.0).abs() < 1e-5);
        assert!((exact.height() - 1.0).abs() < 1e-5);

        // Square target crops horizontally (~56.25% width), full height.
        let square = cover_uv(image, vec2(800.0, 800.0));
        assert!((square.width() - 0.5625).abs() < 1e-5);
        assert!((square.height() - 1.0).abs() < 1e-5);
        assert!((square.left() - 0.21875).abs() < 1e-5);
        assert!((square.right() - 0.78125).abs() < 1e-5);

        // Ultra-wide target crops vertically (500/1080), full width.
        let wide = cover_uv(image, vec2(1920.0, 500.0));
        assert!((wide.width() - 1.0).abs() < 1e-5);
        assert!((wide.height() - 500.0 / 1080.0).abs() < 1e-5);
        assert!((wide.top() - (1.0 - 500.0 / 1080.0) * 0.5).abs() < 1e-5);
    }

    fn composite_overlay_pixel(top: Color32, bottom: Color32, t: f32, pixel: [u8; 3]) -> Color32 {
        let inv = 1.0 - t;
        // egui vertex colors are premultiplied; interpolation happens in
        // premultiplied space and the GPU blends `src + dst * (1 - alpha)`.
        let r = top.r() as f32 * inv + bottom.r() as f32 * t;
        let g = top.g() as f32 * inv + bottom.g() as f32 * t;
        let b = top.b() as f32 * inv + bottom.b() as f32 * t;
        let a = top.a() as f32 * inv + bottom.a() as f32 * t;
        let dst_weight = 1.0 - a / 255.0;
        let channel = |overlay: f32, dst: u8| {
            (overlay + dst as f32 * dst_weight)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Color32::from_rgb(
            channel(r, pixel[0]),
            channel(g, pixel[1]),
            channel(b, pixel[2]),
        )
    }

    #[test]
    fn home_overlay_keeps_secondary_text_at_wcag_aa_for_every_theme() {
        for id in PRESET_IDS {
            let theme = Theme::from_core(&builtin(id).expect("builtin theme exists"));
            let bytes = background_bytes(theme.preset).expect("embedded background exists");
            let rgba = image::load_from_memory(bytes)
                .expect("embedded background decodes")
                .to_rgba8();
            let (top, bottom) = theme.home_overlay_colors();
            let width = rgba.width() as usize;
            let height = rgba.height() as usize;
            let mut min_ratio = f32::INFINITY;
            let mut worst = Color32::BLACK;
            for y in (0..height).step_by(8) {
                let t = y as f32 / (height.saturating_sub(1).max(1)) as f32;
                for x in (0..width).step_by(8) {
                    let p = rgba.get_pixel(x as u32, y as u32);
                    let background = composite_overlay_pixel(top, bottom, t, [p[0], p[1], p[2]]);
                    let ratio = contrast_ratio(theme.text_secondary, background);
                    if ratio < min_ratio {
                        min_ratio = ratio;
                        worst = background;
                    }
                }
            }
            assert!(
                min_ratio >= 4.5,
                "theme `{id}` secondary text contrast {min_ratio:.2} on {worst:?} is below WCAG AA 4.5"
            );
        }
    }
}
