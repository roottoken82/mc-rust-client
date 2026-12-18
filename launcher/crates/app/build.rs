use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

const EXPECTED_WIDTH: u32 = 1920;
const EXPECTED_HEIGHT: u32 = 1080;
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const FONT_WEIGHTS: &[&str] = &["light", "regular", "bold"];

const EXPECTED_THEMES: [(&str, &str); 10] = [
    ("classic", "backgrounds/classic.png"),
    ("dracula", "backgrounds/dracula.png"),
    ("tokyo_night", "backgrounds/tokyo-night.png"),
    ("catppuccin_mocha", "backgrounds/catppuccin-mocha.png"),
    ("nord", "backgrounds/nord.png"),
    ("oceanic", "backgrounds/oceanic.png"),
    ("ultraviolet", "backgrounds/ultraviolet.png"),
    ("porcelain", "backgrounds/porcelain.png"),
    ("frutiger_aero", "backgrounds/frutiger-aero.png"),
    ("glass", "backgrounds/glass.png"),
];

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let pack_dir = manifest_dir.join("../../../rosty-theme-pack");
    let manifest_path = pack_dir.join("themes.json");
    println!("cargo:rerun-if-changed={}", manifest_path.display());

    for (_, relative) in EXPECTED_THEMES {
        println!(
            "cargo:rerun-if-changed={}",
            pack_dir.join(relative).display()
        );
    }

    let manifest_raw = fs::read_to_string(&manifest_path).unwrap_or_else(|err| {
        panic!(
            "Rosty theme pack manifest is missing or unreadable at {}: {err}",
            manifest_path.display()
        )
    });
    let manifest: Value = serde_json::from_str(&manifest_raw).unwrap_or_else(|err| {
        panic!(
            "Rosty theme pack manifest {} is not valid JSON: {err}",
            manifest_path.display()
        )
    });
    let entries = manifest.as_object().unwrap_or_else(|| {
        panic!(
            "Rosty theme pack manifest {} must be a JSON object keyed by preset id",
            manifest_path.display()
        )
    });
    if entries.len() != EXPECTED_THEMES.len() {
        panic!(
            "Rosty theme pack manifest {} must contain exactly the 10 built-in themes (found {}): expected {:?}",
            manifest_path.display(),
            entries.len(),
            EXPECTED_THEMES.map(|(id, _)| id)
        );
    }

    for (id, expected_background) in EXPECTED_THEMES {
        let entry = entries.get(id).unwrap_or_else(|| {
            panic!(
                "Rosty theme pack manifest {} is missing required preset `{id}`",
                manifest_path.display()
            )
        });
        let background = entry
            .get("background")
            .and_then(Value::as_str)
            .unwrap_or_else(|| {
                panic!(
                    "Rosty theme pack manifest entry `{id}` must have a string `background` field"
                )
            });
        if background != expected_background {
            panic!(
                "Rosty theme pack manifest entry `{id}` maps background `{background}` but expected `{expected_background}`"
            );
        }
        let gradient = entry
            .get("accent_gradient")
            .and_then(Value::as_array)
            .unwrap_or_else(|| {
                panic!(
                    "Rosty theme pack manifest entry `{id}` must have an `accent_gradient` array"
                )
            });
        if gradient.len() != 2 || gradient.iter().any(|stop| !stop.is_string()) {
            panic!(
                "Rosty theme pack manifest entry `{id}` `accent_gradient` must contain exactly two hex color strings"
            );
        }
        let font_weight = entry
            .get("font_weight")
            .and_then(Value::as_str)
            .unwrap_or_else(|| {
                panic!("Rosty theme pack manifest entry `{id}` must have a `font_weight` string")
            });
        if !FONT_WEIGHTS.contains(&font_weight) {
            panic!(
                "Rosty theme pack manifest entry `{id}` has unsupported font_weight `{font_weight}` (expected one of {FONT_WEIGHTS:?})"
            );
        }

        let png_path = pack_dir.join(background);
        validate_background(id, &png_path);
    }
}

fn validate_background(id: &str, path: &Path) {
    let bytes = fs::read(path).unwrap_or_else(|err| {
        panic!(
            "Missing theme background `{id}` at {} — run the theme pack asset generator or restore rosty-theme-pack/backgrounds/: {err}",
            path.display()
        )
    });
    if bytes.is_empty() {
        panic!("Theme background `{id}` at {} is empty", path.display());
    }
    if bytes.len() < 24 || &bytes[..8] != PNG_SIGNATURE {
        panic!(
            "Theme background `{id}` at {} is not a valid PNG file",
            path.display()
        );
    }
    if &bytes[12..16] != b"IHDR" {
        panic!(
            "Theme background `{id}` at {} is missing a PNG IHDR header",
            path.display()
        );
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width != EXPECTED_WIDTH || height != EXPECTED_HEIGHT {
        panic!(
            "Theme background `{id}` at {} must be {EXPECTED_WIDTH}x{EXPECTED_HEIGHT}, found {width}x{height}",
            path.display()
        );
    }
}
