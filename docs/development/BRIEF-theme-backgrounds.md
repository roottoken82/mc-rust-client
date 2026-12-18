# Brief: Theme backgrounds + themes.json (feat/theme-backgrounds)

You are in worktree branch `feat/theme-backgrounds`. `git pull --ff-only origin main` first.

## Goal

Give every one of the 10 built-in themes a real, visible background image on
the Home page, plus a `themes.json` manifest. Only the 10 themes are allowed.

## Part A — Generate assets (procedural, no foreign material)

Create `rosty-theme-pack/` at the repo root with:

`rosty-theme-pack/backgrounds/<name>.png` (1920×1080, PNG). Use ImageMagick
(`magick`/`convert`) or Python PIL (both available). Abstract, high-quality,
theme-matched gradients/patterns — NOT flat colors, NOT black placeholders:

| file | look |
|---|---|
| classic.png | deep black with a soft red→orange glow from one corner, subtle vignette |
| dracula.png | dark #282A36 with lavender/purple (#BD93F9) moonlight gradient + faint gothic diagonal streaks |
| tokyo-night.png | dark navy #1A1B26 with neon blue/magenta horizon lines (city glow) |
| catppuccin-mocha.png | dark #1E1E2E with soft pastel (mauve/peach) radial washes |
| nord.png | #2E3440 with a faint teal-green aurora band over dark ice planes |
| oceanic.png | deep teal #071B26 with layered wave-like horizontal light bands (#00C2C7→#3A82FF) |
| ultraviolet.png | near-black purple #100B1C with prismatic violet/magenta light edges |
| porcelain.png | LIGHT cream #F5F3EF with fine relief ridges (subtle warm highlights) |
| frutiger-aero.png | blue sky gradient top, green meadow band bottom, a few soft white bubbles |
| glass.png | dark translucent background with layered frosted panels + soft white sheen streaks |

Also create `rosty-theme-pack/themes.json`: a JSON manifest mapping each preset
id (`classic`, `dracula`, `tokyo_night`, `catppuccin_mocha`, `nord`, `oceanic`,
`ultraviolet`, `porcelain`, `frutiger_aero`, `glass`) to its background file,
accent gradient, and a font "weight" suggestion (e.g. `"bold"`, `"light"`,
`"regular"`). Use the SAME preset ids already defined in
`launcher/crates/core/src/theme.rs`.

## Part B — Wire into the app

1. Embed the PNGs at COMPILE TIME (no runtime dependency on the original
   project path). Use `include_bytes!` from `app/src` with a correct relative
   path, or a `build.rs` in the `app` crate. The `image` crate (png feature)
   is already a dependency — decode the bytes to `egui::ColorImage`/texture.
2. On the Home page, render the active theme's background behind the content,
   scaled to cover the panel with proportional crop (`cover` semantics), then
   draw a legibility overlay using the theme's own `card_bg`/`bg` at reduced
   alpha so text stays readable. Use the theme's palette for the overlay, NOT
   a hardcoded black.
3. Load `themes.json` only at build/compile time too (or mirror its mapping in
   code) — no runtime file I/O from the repo path.
4. Fail the build with a clear `compile_error!`/build.rs panic if any of the 10
   backgrounds is missing.
5. Keep exactly 10 themes; do not reintroduce custom themes.

## Acceptance

- All 10 PNGs + `themes.json` committed and non-empty.
- `cargo check -p app` clean; `cargo clippy -p app --all-targets` 0 warnings.
- `cargo test -p app` green.
- Report: how each background was generated (one line), bundling approach,
  overlay approach, build-missing-asset behavior, test result, commit SHA.

Commit: `git add -A && git commit -m "feat(app): theme backgrounds + themes.json (procedural, compile-time embedded)"`.
