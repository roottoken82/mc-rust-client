//! Skin library persistence, 64x64/64x32 PNG handling, thumbnails and the
//! official Minecraft profile skin upload request.
//!
//! Skins are stored under `<data_dir>/skins/` as `<id>.png` plus a
//! `library.json` metadata file. PNG decoding/encoding uses the `image` crate.
//! No credentials are logged; the Minecraft access token is only attached as a
//! bearer header on the upload request.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use chrono::Utc;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, ImageFormat};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const SKIN_SIZE: usize = 64;
pub const SKIN_UPLOAD_URL: &str = "https://api.minecraftservices.com/minecraft/profile/skins";
const SKIN_DIR_NAME: &str = "skins";
const LIBRARY_FILE: &str = "library.json";
const LIBRARY_VERSION: u32 = 1;

/// Minecraft player model variant. `Classic` is the wide (4px arm) model,
/// `Slim` is the Alex (3px arm) model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SkinVariant {
    #[default]
    Classic,
    Slim,
}

impl SkinVariant {
    /// Variant value accepted by the Minecraft profile skin endpoint.
    pub fn api_value(self) -> &'static str {
        match self {
            SkinVariant::Classic => "classic",
            SkinVariant::Slim => "slim",
        }
    }

    /// Human-readable selector label.
    pub fn label(self) -> &'static str {
        match self {
            SkinVariant::Classic => "Classic / Wide",
            SkinVariant::Slim => "Slim (Alex)",
        }
    }

    /// Arm width in model pixels.
    pub fn arm_width(self) -> usize {
        match self {
            SkinVariant::Classic => 4,
            SkinVariant::Slim => 3,
        }
    }
}

/// Metadata for one locally imported skin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub variant: SkinVariant,
    #[serde(default)]
    pub favorite: bool,
    /// Minecraft account UUIDs this skin was successfully applied to.
    #[serde(default)]
    pub applied_to: Vec<String>,
    #[serde(default)]
    pub created_at: String,
}

impl SkinEntry {
    pub fn is_applied_to(&self, account_uuid: Option<&str>) -> bool {
        account_uuid.is_some_and(|uuid| self.applied_to.iter().any(|id| id == uuid))
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct LibraryFile {
    #[serde(default = "default_library_version")]
    version: u32,
    #[serde(default)]
    skins: Vec<SkinEntry>,
}

fn default_library_version() -> u32 {
    LIBRARY_VERSION
}

/// Decoded 64x64 RGBA skin texture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinTexture {
    pixels: Vec<u8>,
}

impl SkinTexture {
    pub fn from_rgba(pixels: Vec<u8>) -> Result<Self, String> {
        if pixels.len() != SKIN_SIZE * SKIN_SIZE * 4 {
            return Err("decoded skin texture must be 64x64 RGBA".to_string());
        }
        Ok(Self { pixels })
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Nearest-neighbour sample at pixel-space texture coordinates.
    pub fn sample(&self, u: f32, v: f32) -> [u8; 4] {
        if !u.is_finite() || !v.is_finite() {
            return [0, 0, 0, 0];
        }
        let x = (u.floor() as i32).clamp(0, SKIN_SIZE as i32 - 1) as usize;
        let y = (v.floor() as i32).clamp(0, SKIN_SIZE as i32 - 1) as usize;
        let idx = (y * SKIN_SIZE + x) * 4;
        [
            self.pixels[idx],
            self.pixels[idx + 1],
            self.pixels[idx + 2],
            self.pixels[idx + 3],
        ]
    }
}

/// Fill an axis-aligned rectangle in the 64x64 RGBA skin image.
fn fill_skin_rect(
    pixels: &mut [u8],
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    color: [u8; 4],
) {
    for row in y..y + height {
        for col in x..x + width {
            let idx = (row * SKIN_SIZE + col) * 4;
            pixels[idx..idx + 4].copy_from_slice(&color);
        }
    }
}

/// Paint all six faces of one cuboid in the standard Minecraft box UV layout:
/// top/bottom strips plus right/front/left/back side faces.
#[allow(clippy::too_many_arguments)]
fn paint_cuboid_uv(
    pixels: &mut [u8],
    u0: usize,
    v0: usize,
    w: usize,
    h: usize,
    d: usize,
    top: [u8; 4],
    bottom: [u8; 4],
    right: [u8; 4],
    front: [u8; 4],
    left: [u8; 4],
    back: [u8; 4],
) {
    fill_skin_rect(pixels, u0 + d, v0, w, d, top);
    fill_skin_rect(pixels, u0 + d + w, v0, w, d, bottom);
    fill_skin_rect(pixels, u0, v0 + d, d, h, right);
    fill_skin_rect(pixels, u0 + d, v0 + d, w, h, front);
    fill_skin_rect(pixels, u0 + d + w, v0 + d, d, h, left);
    fill_skin_rect(pixels, u0 + d + w + d, v0 + d, w, h, back);
}

/// Paint a horizontal band across the four side faces of a cuboid (sleeves,
/// shoes and other per-limb color breaks).
#[allow(clippy::too_many_arguments)]
fn paint_cuboid_side_band(
    pixels: &mut [u8],
    u0: usize,
    v0: usize,
    w: usize,
    d: usize,
    y_offset: usize,
    band_height: usize,
    color: [u8; 4],
) {
    let y = v0 + d + y_offset;
    fill_skin_rect(pixels, u0, y, d, band_height, color);
    fill_skin_rect(pixels, u0 + d, y, w, band_height, color);
    fill_skin_rect(pixels, u0 + d + w, y, d, band_height, color);
    fill_skin_rect(pixels, u0 + d + w + d, y, w, band_height, color);
}

/// Offline, procedurally generated default humanoid skin (our own generic
/// blocky look, not Mojang's copyrighted Steve texture). Fills the standard
/// 64x64 base UV regions with skin-tone, dark hair/eyes, blue shirt and jeans.
pub fn default_steve_texture() -> SkinTexture {
    const SKIN: [u8; 4] = [193, 145, 113, 255];
    const HAIR: [u8; 4] = [54, 37, 24, 255];
    const EYE: [u8; 4] = [33, 31, 35, 255];
    const SHIRT: [u8; 4] = [42, 108, 198, 255];
    const JEANS: [u8; 4] = [48, 74, 128, 255];
    const SHOES: [u8; 4] = [58, 56, 62, 255];

    let mut pixels = vec![0u8; SKIN_SIZE * SKIN_SIZE * 4];
    // Head (8x8x8 at 0,0).
    paint_cuboid_uv(
        &mut pixels,
        0,
        0,
        8,
        8,
        8,
        SKIN,
        SKIN,
        SKIN,
        SKIN,
        SKIN,
        SKIN,
    );
    paint_cuboid_side_band(&mut pixels, 0, 0, 8, 8, 0, 2, HAIR);
    fill_skin_rect(&mut pixels, 24, 8, 8, 6, HAIR);
    fill_skin_rect(&mut pixels, 9, 12, 2, 2, EYE);
    fill_skin_rect(&mut pixels, 13, 12, 2, 2, EYE);
    fill_skin_rect(&mut pixels, 11, 14, 2, 1, HAIR);
    // Body (8x12x4 at 16,16).
    paint_cuboid_uv(
        &mut pixels,
        16,
        16,
        8,
        12,
        4,
        SHIRT,
        SHIRT,
        SHIRT,
        SHIRT,
        SHIRT,
        SHIRT,
    );
    // Right arm (at 40,16) and left arm (at 32,48): shirt sleeves, skin hands.
    for (u0, v0) in [(40, 16), (32, 48)] {
        paint_cuboid_uv(
            &mut pixels,
            u0,
            v0,
            4,
            12,
            4,
            SHIRT,
            SKIN,
            SHIRT,
            SHIRT,
            SHIRT,
            SHIRT,
        );
        paint_cuboid_side_band(&mut pixels, u0, v0, 4, 4, 4, 8, SKIN);
    }
    // Right leg (at 0,16) and left leg (at 16,48): jeans with dark shoes.
    for (u0, v0) in [(0, 16), (16, 48)] {
        paint_cuboid_uv(
            &mut pixels,
            u0,
            v0,
            4,
            12,
            4,
            JEANS,
            SHOES,
            JEANS,
            JEANS,
            JEANS,
            JEANS,
        );
        paint_cuboid_side_band(&mut pixels, u0, v0, 4, 4, 10, 2, SHOES);
    }
    SkinTexture { pixels }
}

/// Offline grey fallback humanoid skin. Base cuboids are opaque mid-grey and
/// the full outer layer (hat/jacket/sleeves/pants) is a lighter translucent
/// grey so the second geometry layer stays visible without any external asset.
pub fn grey_fallback_texture() -> SkinTexture {
    const BASE: [u8; 4] = [128, 132, 140, 255];
    const OUTER: [u8; 4] = [176, 181, 190, 190];
    let mut pixels = vec![0u8; SKIN_SIZE * SKIN_SIZE * 4];
    let parts = [
        // (u_base, v_base, u_outer, v_outer, w, h, d)
        (0, 0, 32, 0, 8, 8, 8),
        (16, 16, 16, 32, 8, 12, 4),
        (40, 16, 40, 32, 4, 12, 4),
        (32, 48, 48, 48, 4, 12, 4),
        (0, 16, 0, 32, 4, 12, 4),
        (16, 48, 0, 48, 4, 12, 4),
    ];
    for (u0, v0, ou0, ov0, w, h, d) in parts {
        paint_cuboid_uv(
            &mut pixels,
            u0,
            v0,
            w,
            h,
            d,
            BASE,
            BASE,
            BASE,
            BASE,
            BASE,
            BASE,
        );
        paint_cuboid_uv(
            &mut pixels,
            ou0,
            ov0,
            w,
            h,
            d,
            OUTER,
            OUTER,
            OUTER,
            OUTER,
            OUTER,
            OUTER,
        );
    }
    SkinTexture { pixels }
}

/// Shared default Steve texture for the 3D preview.
pub fn default_steve_shared() -> Arc<SkinTexture> {
    static STEVE: LazyLock<Arc<SkinTexture>> = LazyLock::new(|| Arc::new(default_steve_texture()));
    Arc::clone(&STEVE)
}

/// Shared grey fallback texture for missing/corrupt skins.
pub fn grey_fallback_shared() -> Arc<SkinTexture> {
    static GREY: LazyLock<Arc<SkinTexture>> = LazyLock::new(|| Arc::new(grey_fallback_texture()));
    Arc::clone(&GREY)
}

/// Persisted local skin library rooted at `<data_dir>/skins`.
#[derive(Debug, Clone)]
pub struct SkinStore {
    root: PathBuf,
    entries: Vec<SkinEntry>,
}

impl SkinStore {
    /// Load the library from disk, creating the skins directory if needed.
    pub fn load(data_dir: &Path) -> Result<Self, String> {
        let root = data_dir.join(SKIN_DIR_NAME);
        fs::create_dir_all(&root).map_err(|e| format!("create {}: {e}", root.display()))?;
        let path = root.join(LIBRARY_FILE);
        let mut entries = Vec::new();
        if path.exists() {
            let text =
                fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
            let parsed: LibraryFile = serde_json::from_str(&text)
                .map_err(|e| format!("parse {}: {e}", path.display()))?;
            if parsed.version > LIBRARY_VERSION {
                return Err(format!(
                    "skin library version {} is newer than supported version {LIBRARY_VERSION}",
                    parsed.version
                ));
            }
            entries = parsed
                .skins
                .into_iter()
                .filter(|entry| {
                    is_safe_id(&entry.id) && root.join(format!("{}.png", entry.id)).is_file()
                })
                .collect();
        }
        Ok(Self { root, entries })
    }

    /// Empty in-memory store rooted at `<data_dir>/skins` (used when the
    /// existing library file cannot be read).
    pub fn empty(data_dir: &Path) -> Self {
        Self {
            root: data_dir.join(SKIN_DIR_NAME),
            entries: Vec::new(),
        }
    }

    pub fn entries(&self) -> &[SkinEntry] {
        &self.entries
    }

    pub fn entry(&self, id: &str) -> Option<&SkinEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn png_path(&self, id: &str) -> Result<PathBuf, String> {
        if !is_safe_id(id) {
            return Err("invalid skin id".to_string());
        }
        Ok(self.root.join(format!("{id}.png")))
    }

    /// Read the stored normalized 64x64 PNG bytes for a skin.
    pub fn png_bytes(&self, id: &str) -> Result<Vec<u8>, String> {
        if self.entry(id).is_none() {
            return Err(format!("skin `{id}` is not in the library"));
        }
        let path = self.png_path(id)?;
        fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))
    }

    /// Import a PNG file from disk. The file name stem becomes the skin name.
    pub fn import_path(&mut self, path: &Path) -> Result<SkinEntry, String> {
        let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or("Imported skin")
            .to_string();
        self.import_bytes(&bytes, &name)
    }

    /// Validate and import raw PNG bytes. 64x32 legacy skins are converted to
    /// 64x64 before being stored.
    pub fn import_bytes(&mut self, bytes: &[u8], name: &str) -> Result<SkinEntry, String> {
        let (_texture, normalized_png) = normalize_png(bytes)?;
        let id = Uuid::new_v4().simple().to_string();
        let trimmed = name.trim();
        let name = if trimmed.is_empty() {
            "Imported skin".to_string()
        } else {
            trimmed.to_string()
        };
        let path = self.root.join(format!("{id}.png"));
        write_atomic(&path, &normalized_png)?;
        let entry = SkinEntry {
            id,
            name,
            variant: SkinVariant::Classic,
            favorite: false,
            applied_to: Vec::new(),
            created_at: Utc::now().to_rfc3339(),
        };
        let previous = self.entries.clone();
        self.entries.push(entry.clone());
        if let Err(err) = self.save() {
            self.entries = previous;
            let _ = fs::remove_file(&path);
            return Err(err);
        }
        Ok(entry)
    }

    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let previous = self.entries.clone();
        self.entries.retain(|entry| entry.id != id);
        if self.entries.len() == previous.len() {
            return Err(format!("skin `{id}` is not in the library"));
        }
        if let Err(err) = self.save() {
            self.entries = previous;
            return Err(err);
        }
        if let Ok(path) = self.png_path(id) {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }

    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("skin name cannot be empty".to_string());
        }
        let previous = self.entries.clone();
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) else {
            return Err(format!("skin `{id}` is not in the library"));
        };
        entry.name = trimmed.to_string();
        if let Err(err) = self.save() {
            self.entries = previous;
            return Err(err);
        }
        Ok(())
    }

    pub fn set_variant(&mut self, id: &str, variant: SkinVariant) -> Result<(), String> {
        let previous = self.entries.clone();
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) else {
            return Err(format!("skin `{id}` is not in the library"));
        };
        entry.variant = variant;
        if let Err(err) = self.save() {
            self.entries = previous;
            return Err(err);
        }
        Ok(())
    }

    pub fn toggle_favorite(&mut self, id: &str) -> Result<bool, String> {
        let previous = self.entries.clone();
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) else {
            return Err(format!("skin `{id}` is not in the library"));
        };
        entry.favorite = !entry.favorite;
        let now = entry.favorite;
        if let Err(err) = self.save() {
            self.entries = previous;
            return Err(err);
        }
        Ok(now)
    }

    /// Mark a skin as applied to an account, clearing that account's previous
    /// applied marker. Callers persist only after a successful upload.
    pub fn mark_applied(&mut self, skin_id: &str, account_uuid: &str) -> Result<(), String> {
        if self.entry(skin_id).is_none() {
            return Err(format!("skin `{skin_id}` is not in the library"));
        }
        let previous = self.entries.clone();
        for entry in &mut self.entries {
            entry.applied_to.retain(|uuid| uuid != account_uuid);
        }
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == skin_id) {
            entry.applied_to.push(account_uuid.to_string());
        }
        if let Err(err) = self.save() {
            self.entries = previous;
            return Err(err);
        }
        Ok(())
    }

    /// Restore the applied marker for an account to `previous_skin_id` (or
    /// none) after a failed upload. The Mojang PUT is atomic, so the previous
    /// server-side skin is still active on error.
    pub fn restore_applied(
        &mut self,
        account_uuid: &str,
        previous_skin_id: Option<&str>,
    ) -> Result<(), String> {
        let previous = self.entries.clone();
        for entry in &mut self.entries {
            entry.applied_to.retain(|uuid| uuid != account_uuid);
        }
        if let Some(skin_id) = previous_skin_id
            && let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == skin_id)
        {
            entry.applied_to.push(account_uuid.to_string());
        }
        if let Err(err) = self.save() {
            self.entries = previous;
            return Err(err);
        }
        Ok(())
    }

    pub fn applied_for(&self, account_uuid: &str) -> Option<&SkinEntry> {
        self.entries
            .iter()
            .find(|entry| entry.is_applied_to(Some(account_uuid)))
    }

    fn save(&self) -> Result<(), String> {
        fs::create_dir_all(&self.root)
            .map_err(|e| format!("create {}: {e}", self.root.display()))?;
        let payload = LibraryFile {
            version: LIBRARY_VERSION,
            skins: self.entries.clone(),
        };
        let json = serde_json::to_string_pretty(&payload)
            .map_err(|e| format!("serialize skin library: {e}"))?;
        write_atomic(&self.root.join(LIBRARY_FILE), json.as_bytes())
    }
}

fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("invalid path {}", path.display()))?;
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = parent.join(format!(
        ".{file_name}.tmp-{}-{}",
        std::process::id(),
        Utc::now().timestamp_millis()
    ));
    fs::write(&tmp, bytes).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("rename {}: {e}", path.display())
    })
}

/// Decode a skin PNG into a 64x64 texture. Accepts 64x64 and legacy 64x32
/// (upscaled to 64x64).
pub fn decode_png(bytes: &[u8]) -> Result<SkinTexture, String> {
    let format =
        image::guess_format(bytes).map_err(|e| format!("unrecognized image format: {e}"))?;
    if format != ImageFormat::Png {
        return Err("skin must be a PNG image".to_string());
    }
    let image = image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .map_err(|e| format!("decode PNG: {e}"))?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    let raw = rgba.into_raw();
    let pixels = match (width, height) {
        (64, 64) => raw,
        (64, 32) => convert_legacy_64x32(&raw),
        _ => {
            return Err(format!(
                "skin must be 64x64 or 64x32 pixels (got {width}x{height})"
            ));
        }
    };
    SkinTexture::from_rgba(pixels)
}

/// Decode and re-encode a skin as a normalized 64x64 PNG.
pub fn normalize_png(bytes: &[u8]) -> Result<(SkinTexture, Vec<u8>), String> {
    let texture = decode_png(bytes)?;
    let png = encode_png(texture.pixels())?;
    Ok((texture, png))
}

fn encode_png(rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut out, CompressionType::Fast, PngFilterType::Adaptive);
    encoder
        .write_image(rgba, 64, 64, ExtendedColorType::Rgba8)
        .map_err(|e| format!("encode PNG: {e}"))?;
    Ok(out)
}

/// Convert a legacy 64x32 skin into the 64x64 layout. The top half is copied
/// verbatim; left arm and left leg are mirrored from the right limbs as
/// Minecraft's own legacy skin converter does.
fn convert_legacy_64x32(src: &[u8]) -> Vec<u8> {
    let mut dest = vec![0u8; SKIN_SIZE * SKIN_SIZE * 4];
    // Copy rows 0..32.
    let top_len = SKIN_SIZE * 32 * 4;
    dest[..top_len].copy_from_slice(&src[..top_len]);
    copy_flipped_block(src, 0, 16, &mut dest, 16, 48, 16, 16);
    copy_flipped_block(src, 40, 16, &mut dest, 32, 48, 16, 16);
    dest
}

#[allow(clippy::too_many_arguments)]
fn copy_flipped_block(
    src: &[u8],
    sx: usize,
    sy: usize,
    dst: &mut [u8],
    dx: usize,
    dy: usize,
    width: usize,
    height: usize,
) {
    for y in 0..height {
        for x in 0..width {
            let src_idx = ((sy + y) * SKIN_SIZE + (sx + x)) * 4;
            let dst_idx = ((dy + y) * SKIN_SIZE + (dx + (width - 1 - x))) * 4;
            dst[dst_idx..dst_idx + 4].copy_from_slice(&src[src_idx..src_idx + 4]);
        }
    }
}

/// Build a small front-facing 2D character thumbnail from the skin texture.
/// Used for the library grid so thumbnails do not require a 3D render.
pub fn front_thumbnail(texture: &SkinTexture, variant: SkinVariant) -> egui::ColorImage {
    const CW: usize = 16;
    const CH: usize = 32;
    let mut canvas = vec![0u8; CW * CH * 4];
    let arm_w = variant.arm_width();
    let right_arm_x = 4 - arm_w;
    let left_arm_x = 12;

    // Legs.
    blit(&mut canvas, CW, CH, texture, 4, 20, 4, 12, 4, 20);
    blit(&mut canvas, CW, CH, texture, 4, 36, 4, 12, 4, 20);
    blit(&mut canvas, CW, CH, texture, 20, 52, 4, 12, 8, 20);
    blit(&mut canvas, CW, CH, texture, 4, 52, 4, 12, 8, 20);
    // Arms.
    blit(
        &mut canvas,
        CW,
        CH,
        texture,
        44,
        20,
        arm_w,
        12,
        right_arm_x,
        8,
    );
    blit(
        &mut canvas,
        CW,
        CH,
        texture,
        44,
        36,
        arm_w,
        12,
        right_arm_x,
        8,
    );
    blit(
        &mut canvas,
        CW,
        CH,
        texture,
        36,
        52,
        arm_w,
        12,
        left_arm_x,
        8,
    );
    blit(
        &mut canvas,
        CW,
        CH,
        texture,
        52,
        52,
        arm_w,
        12,
        left_arm_x,
        8,
    );
    // Body.
    blit(&mut canvas, CW, CH, texture, 20, 20, 8, 12, 4, 8);
    blit(&mut canvas, CW, CH, texture, 20, 36, 8, 12, 4, 8);
    // Head.
    blit(&mut canvas, CW, CH, texture, 8, 8, 8, 8, 4, 0);
    blit(&mut canvas, CW, CH, texture, 40, 8, 8, 8, 4, 0);

    // Upscale 4x for a crisp 64x128 thumbnail.
    const SCALE: usize = 4;
    let out_w = CW * SCALE;
    let out_h = CH * SCALE;
    let mut out = vec![0u8; out_w * out_h * 4];
    for y in 0..CH {
        for x in 0..CW {
            let p = &canvas[(y * CW + x) * 4..(y * CW + x) * 4 + 4];
            for dy in 0..SCALE {
                for dx in 0..SCALE {
                    let idx = ((y * SCALE + dy) * out_w + (x * SCALE + dx)) * 4;
                    out[idx..idx + 4].copy_from_slice(p);
                }
            }
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([out_w, out_h], &out)
}

#[allow(clippy::too_many_arguments)]
fn blit(
    dst: &mut [u8],
    dw: usize,
    dh: usize,
    src: &SkinTexture,
    su: usize,
    sv: usize,
    sw: usize,
    sh: usize,
    dx: usize,
    dy: usize,
) {
    for y in 0..sh {
        let ty = dy + y;
        if ty >= dh {
            continue;
        }
        for x in 0..sw {
            let tx = dx + x;
            if tx >= dw {
                continue;
            }
            let src_px = src.sample((su + x) as f32, (sv + y) as f32);
            if src_px[3] == 0 {
                continue;
            }
            let idx = (ty * dw + tx) * 4;
            composite_over(&mut dst[idx..idx + 4], src_px);
        }
    }
}

fn composite_over(dst: &mut [u8], src: [u8; 4]) {
    let sa = src[3] as u32;
    if sa == 0 {
        return;
    }
    if sa == 255 {
        dst.copy_from_slice(&src);
        return;
    }
    let da = dst[3] as u32;
    let out_a = sa + da * (255 - sa) / 255;
    if out_a == 0 {
        return;
    }
    for channel in 0..3 {
        let s = src[channel] as u32;
        let d = dst[channel] as u32;
        dst[channel] = ((s * sa + d * da * (255 - sa) / 255) / out_a) as u8;
    }
    dst[3] = out_a as u8;
}

/// Build the multipart/form-data body used by the official skin endpoint.
/// The `url` field is deliberately not used; raw PNG bytes are uploaded as
/// the `file` part with `variant` set to `classic` or `slim`.
pub fn multipart_body(boundary: &str, variant: SkinVariant, png: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(png.len() + 256);
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n{}\r\n",
            variant.api_value()
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(png);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

/// Extract a concise, token-free error message from a Mojang API response.
pub fn skin_error_message(status: u16, body: &str) -> String {
    if status == 401 || status == 403 {
        return format!(
            "Minecraft session rejected the skin upload (HTTP {status}); sign in again and retry"
        );
    }
    let parsed = serde_json::from_str::<serde_json::Value>(body).ok();
    let detail = parsed
        .as_ref()
        .and_then(|value| {
            ["errorMessage", "message", "error", "path"]
                .iter()
                .find_map(|key| value.get(*key).and_then(|v| v.as_str()))
        })
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| body.trim().chars().take(200).collect());
    if detail.is_empty() {
        format!("skin upload failed (HTTP {status})")
    } else {
        format!("skin upload failed (HTTP {status}): {detail}")
    }
}

/// Upload a skin PNG to the official Minecraft profile skin endpoint.
/// `access_token` is only sent in the Authorization header and never logged.
pub async fn upload_skin(
    client: &reqwest::Client,
    access_token: &str,
    variant: SkinVariant,
    png: &[u8],
) -> Result<(), String> {
    if access_token.trim().is_empty() {
        return Err("no Minecraft access token available; sign in again".to_string());
    }
    let boundary = format!("----VesperSkin{}", Uuid::new_v4().simple());
    let body = multipart_body(&boundary, variant, png);
    let response = client
        .put(SKIN_UPLOAD_URL)
        .bearer_auth(access_token)
        .header(
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(body)
        .send()
        .await
        .map_err(|e| format!("skin upload request failed: {e}"))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if status.is_success() {
        return Ok(());
    }
    Err(skin_error_message(status.as_u16(), &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_png_bytes(width: u32, height: u32) -> Vec<u8> {
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&[120, 80, 200, 255]);
        }
        let mut out = Vec::new();
        let encoder =
            PngEncoder::new_with_quality(&mut out, CompressionType::Fast, PngFilterType::NoFilter);
        encoder
            .write_image(&rgba, width, height, ExtendedColorType::Rgba8)
            .unwrap();
        out
    }

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vesper-skins-{label}-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rejects_wrong_dimensions_and_non_png() {
        let bad = solid_png_bytes(32, 32);
        let err = decode_png(&bad).unwrap_err();
        assert!(err.contains("64x64 or 64x32"));
        assert!(decode_png(b"not a png").is_err());
    }

    #[test]
    fn accepts_64x64_and_converts_64x32() {
        let png = solid_png_bytes(64, 64);
        let texture = decode_png(&png).unwrap();
        assert_eq!(texture.sample(0.0, 0.0), [120, 80, 200, 255]);

        let legacy = solid_png_bytes(64, 32);
        let texture = decode_png(&legacy).unwrap();
        // Converted left leg/arm regions are populated from the right limbs.
        assert_eq!(texture.sample(20.0, 50.0), [120, 80, 200, 255]);
        assert_eq!(texture.sample(40.0, 50.0), [120, 80, 200, 255]);
    }

    #[test]
    fn library_persists_import_metadata_and_files() {
        let dir = temp_dir("library");
        let png = solid_png_bytes(64, 64);
        let mut store = SkinStore::load(&dir).unwrap();
        assert!(store.entries().is_empty());
        let entry = store.import_bytes(&png, "Hero").unwrap();
        assert_eq!(entry.name, "Hero");
        assert_eq!(entry.variant, SkinVariant::Classic);
        store.rename(&entry.id, "Renamed").unwrap();
        store.set_variant(&entry.id, SkinVariant::Slim).unwrap();
        assert!(store.toggle_favorite(&entry.id).unwrap());
        store.mark_applied(&entry.id, "account-1").unwrap();

        let reopened = SkinStore::load(&dir).unwrap();
        let loaded = reopened.entry(&entry.id).unwrap();
        assert_eq!(loaded.name, "Renamed");
        assert_eq!(loaded.variant, SkinVariant::Slim);
        assert!(loaded.favorite);
        assert!(loaded.is_applied_to(Some("account-1")));

        let decoded = decode_png(&reopened.png_bytes(&entry.id).unwrap()).unwrap();
        assert_eq!(decoded.sample(0.0, 0.0), [120, 80, 200, 255]);

        let mut store = reopened;
        store
            .restore_applied("account-1", Some("other-skin"))
            .unwrap();
        assert!(
            !store
                .entry(&entry.id)
                .unwrap()
                .is_applied_to(Some("account-1"))
        );
        store.remove(&entry.id).unwrap();
        assert!(store.entry(&entry.id).is_none());
        assert!(!dir.join("skins").join(format!("{}.png", entry.id)).exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn multipart_body_contains_variant_and_png_bytes() {
        let png = solid_png_bytes(64, 64);
        let body = multipart_body("BOUNDARY", SkinVariant::Slim, &png);
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("name=\"variant\""));
        assert!(text.contains("\r\n\r\nslim\r\n"));
        assert!(text.contains("name=\"file\"; filename=\"skin.png\""));
        assert!(text.contains("Content-Type: image/png"));
        assert!(!text.contains("name=\"url\""));
        assert!(body.windows(4).any(|window| window == b"\x89PNG"));
    }

    #[test]
    fn error_message_is_concise_and_redacts_nothing_sensitive() {
        assert!(skin_error_message(401, "whatever").contains("sign in again"));
        assert!(
            skin_error_message(400, r#"{"errorMessage":"Texture must be 64x64"}"#)
                .contains("Texture must be 64x64")
        );
    }

    #[test]
    fn front_thumbnail_is_64x128() {
        let png = solid_png_bytes(64, 64);
        let texture = decode_png(&png).unwrap();
        let thumb = front_thumbnail(&texture, SkinVariant::Classic);
        assert_eq!(thumb.resolution(), [64, 128]);
    }

    #[test]
    fn generated_textures_cover_base_and_outer_uv_regions() {
        let steve = default_steve_texture();
        assert_eq!(steve.sample(8.0, 8.0), [54, 37, 24, 255], "hair");
        assert_eq!(steve.sample(12.0, 10.0), [193, 145, 113, 255], "face");
        assert_eq!(steve.sample(20.0, 20.0), [42, 108, 198, 255], "shirt");
        assert_eq!(steve.sample(44.0, 28.0), [193, 145, 113, 255], "hand");
        assert_eq!(steve.sample(4.0, 20.0), [48, 74, 128, 255], "jeans");

        let grey = grey_fallback_texture();
        assert_eq!(grey.sample(20.0, 20.0), [128, 132, 140, 255], "grey base");
        assert_eq!(
            grey.sample(40.0, 8.0),
            [176, 181, 190, 190],
            "outer hat layer"
        );
        assert_eq!(
            grey.sample(24.0, 40.0),
            [176, 181, 190, 190],
            "jacket layer"
        );
    }
}
