# Status & feature matrix

Legend: ✅ implemented + tested · 🟡 implemented, not yet verified end-to-end ·
🔶 partially implemented · ⬜ planned

## Launcher

| Feature | Status |
|---------|--------|
| egui GUI + design system | ✅ |
| Skin manager + 3D player model preview (software cuboid rasterizer) | 🟡 upload needs a real account/token |
| Profile create/edit/duplicate/delete/import/export | ✅ |
| SQLite storage + migrations | ✅ |
| Microsoft OAuth Authorization Code + PKCE + auto-login | 🟡 needs operator client id + MCE approval |
| Version manifest + version list | ✅ |
| Library/asset resolution + download | 🟡 |
| Managed Java runtime (Temurin) + manual selection | 🟡 |
| Download manager (progress/resume/checksum/cancel) | ✅ |
| Launch command construction + process supervision | ✅ |
| Modrinth search/install + .mrpack import | 🟡 |
| CurseForge API | 🔶 |
| Keybind conflict detection | ✅ |
| Sync file (launcher ⇄ mod) | ✅ |
| Portable mode (Windows/Linux) | ✅ |

## In-game mod (common + loaders)

| Feature | Status |
|---------|--------|
| Sync contract mirror (common, model/merge/atomic IO/tests) | ✅ |
| Mod menu (features, key rebinding, graphics, conflicts; opened by keybind) | 🟡 |
| Feature enable/disable (zoom, cps, toggle sprint, fullbright) | ✅ |
| HUD editor (drag/drop, scale, anchor, colors, background) | 🟡 |
| Keybindings (persistent, launcher-synced) | ✅ |
| Auto-save config + disk reconcile | ✅ |
| Main/pause menu integration | ⬜ keybind-only entrypoint (no Mod Menu API integration) |
| HUD elements (fps, ping, coords, cps, clock, memory, speed, direction, playtime) | 🟡 |
| HUD elements (compass, keystrokes, modules, potions, armor, inventory preview, server, crosshair) | ⬜ explicit "not implemented" marker |
| Fabric / Forge / NeoForge builds | ✅ build-verified (not launched in a real client) |
| Settings profiles | 🔶 |
| Presets + export/import | 🔶 |

## Online features (backend-dependent, separate)

⬜ friends, presence, cosmetics, voice — APIs defined, no backend service shipped.

## Known limitations

See `docs/development/limitations.md` and `minecraft-mod/README.md` (loader
status table, runtime verification notes, and stubbed HUD ids).
