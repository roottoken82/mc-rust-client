# Brief: Rust launcher theme system (feat/theme-app)

You are in worktree branch `feat/theme-app`. The core theme contract is ready in
`launcher/crates/core/src/theme.rs` (Theme, ThemeColors with 15 semantic tokens,
8 built-in presets, THEME_VERSION, THEME_FORMAT). The sync payload now has
`theme: Theme` (see `core/src/sync.rs`). The app crate currently references the
REMOVED `ThemeSettings` and does NOT compile — fix that as part of this work.

## Tasks

1. Read `core/src/theme.rs` and `core/src/sync.rs` to understand the contract.
2. Refactor `app/src/theme.rs` (the design system) to build its egui visuals
   purely from `core::theme::Theme` semantic tokens: background, sidebar, card,
   elevated, text, text_secondary, border, accent_start, accent_end, hover,
   focus, selection, success, warning, error. NO hardcoded colors outside core
   theme definitions. Apply the accent_start→accent_end gradient to: Play
   button, active navigation, progress bars, logo accents, selected items.
3. In `app/src/state.rs`, change `client_theme` from `ThemeSettings` to
   `core::theme::Theme`; persist the active theme id and the custom themes list
   via `storage::SettingsStore` (keys `theme_active` and `custom_themes`).
   Persist across restart.
4. Settings → Appearance section: a theme gallery of visual preview cards for
   all 8 built-ins + user themes, instant switching without restart, active
   theme marker, per-color editing (incl. gradient start/end) with hex
   validation, "create custom theme" (copy active, editable name+colors),
   "save" (into custom_themes), import/export a theme as JSON (format
   `vesper-theme`, version 1), and "reset to Classic".
5. Write the active theme into the profile sync payload
   (`client_settings.theme`) on save so the mod receives it.
6. `cargo build -p app` must succeed. Add a unit test for theme import/export
   roundtrip and preset lookup. No todo!/unimplemented!/hardcoded UI colors.

## Report

Report what changed, the test result, and the commit SHA. Commit:
`git add -A && git commit -m "feat(app): theme system — semantic tokens, appearance gallery, live switching, custom themes"`.
