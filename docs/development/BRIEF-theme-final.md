# Brief: Finalize theme system (feat/theme-final)

You are in worktree branch `feat/theme-final`. `git pull --ff-only origin main` first.

## Goal

Only the 10 built-in themes remain active. Remove custom themes entirely. Give
each theme a distinct visual identity (surfaces, accents, backgrounds,
animations). No new external assets: `rosty-theme-pack/` does not exist, so
generate backgrounds procedurally in Rust.

## Part A — Remove custom themes completely

Files: `launcher/crates/app/src/state.rs`, `launcher/crates/app/src/pages/settings.rs`.

Remove the custom-theme feature end to end:
- `state.rs`: remove field `custom_themes`, `KEY_CUSTOM_THEMES`,
  `create_custom_theme`, `import_theme`, `export`/`delete` custom helpers, and
  their load/save lines. Keep profile/settings/hotkeys persistence intact.
  Old `custom_themes` JSON in the DB is simply ignored (do not crash).
- `settings.rs` (Appearance page): remove the "Create custom theme" button, the
  custom theme list section, the import/export UI, the "Custom" badge, and the
  "built-in or custom" copy. The gallery must show ONLY the 10 built-in themes.
- The gallery keeps: visual preview cards, instant switch, active-theme marker,
  "Reset to Classic".

## Part B — Per-theme visual identity

File: `launcher/crates/app/src/theme.rs` (the app-side `RostyTheme`/`ThemeStyle`
renderer, NOT `core/src/theme.rs` which only holds colors). Extend it so each
theme reads distinctly:

- **Classic** (default): pure black bg, white text, red→orange gradient
  (`#F01425`→`#FF7A18`) on play button, active nav, progress bars, selection.
  Subtle shadows, thin borders, sparse glow.
- **Frutiger Aero**: sky-blue→light gradient background, a green "meadow" band
  at the bottom, slow floating bubbles (animated), glossy/specular button
  highlights, translucent panels.
- **Glass**: translucent panels (alpha ~205 already exists), thin light borders,
  soft top-light reflections and a subtle refraction hint (offset sheen),
  fluid/rounded corners, iPhone-like.
- **Other 7 presets** (Dracula, Tokyo Night, Catppuccin Mocha, Nord, Oceanic,
  Ultraviolet, Porcelain): at minimum a distinct procedural background tint
  derived from their own palette (e.g. subtle vertical gradient of bg→surface)
  and theme-consistent selection/accent treatment. They may share the
  "Standard" surface style but must not look identical.

Implement a `fn paint_background(&self, ui/ctx/painter, rect)` used on every
page, and per-style button/card highlights. Reuse the existing
`selection_gradient` / `paint_gradient_rect` helpers.

## Acceptance

- `cargo check --workspace` + `cargo clippy --workspace --all-targets` clean
  (0 warnings).
- `grep -rn "custom_theme\|Custom theme\|create_custom\|import_theme\|export_theme" launcher/crates/app/src` returns NOTHING.
- `cargo test -p app` green.
- Report: what you removed, per-theme identity (one line each), test result,
  commit SHA.

Commit: `git add -A && git commit -m "feat(app): finalize 10 built-in themes, remove custom themes, per-theme identity (Classic/Aero/Glass)"`.
