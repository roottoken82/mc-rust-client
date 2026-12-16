# Brief: Java theme mirror + application (feat/theme-java)

You are in worktree branch `feat/theme-java`. The Rust theme contract is the
source of truth: `launcher/crates/core/src/theme.rs` (Theme, ThemeColors with 15
semantic tokens, 8 built-in presets, THEME_VERSION, THEME_FORMAT) and
`launcher/crates/core/src/sync.rs` (sync payload has `theme: Theme`).

## Tasks

1. Read `launcher/crates/core/src/theme.rs` carefully — mirror the EXACT types,
   field names, JSON shape (snake_case) and the EXACT 15 token hex values of all
   8 presets into `minecraft-mod/common/src/main/java/dev/vesper/sync/`.
   Create `Theme.java` (id, name, preset, colors) and `ThemeColors.java`
   (background, sidebar, card, elevated, text, textSecondary, border,
   accentStart, accentEnd, hover, focus, selection, success, warning, error),
   plus a `Presets.java` with the 8 built-ins and `classic()` default.
2. Replace the old `ThemeSettings.java` (6 fields) with the new Theme; update
   `VesperConfig.java` (config field + fromSync/toSync) and `SyncPayload.java`
   (`theme` field) accordingly. Keep Gson serialization matching the Rust JSON
   exactly (snake_case via @SerializedName, tolerate missing/null fields).
3. Apply the theme in the mod UI: `VesperTheme.java` (fabric) / the shared
   mojmap theme used by forge/neoforge must derive all UI colors from the active
   Theme's semantic tokens (background, card, elevated, text, textSecondary,
   border, accent gradient, hover, focus, selection, status colors). Apply to
   the mod menu, HUD editor, and notifications. Custom HUD element colors stay
   independent (do NOT override them); status colors keep their meaning.
4. `./gradlew build` (or `./gradlew :common:test`) must pass; add/adjust a unit
   test asserting the 8 preset color values match the Rust contract (spot-check
   a few tokens + count).

## Report

Report what changed, test result, and commit SHA. Commit:
`git add -A && git commit -m "feat(java): theme mirror + in-game theme application"`.
