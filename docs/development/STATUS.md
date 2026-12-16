# Status & feature matrix

Legend: ✅ implemented + tested · 🟡 implemented, not yet verified end-to-end ·
🔶 partially implemented · ⬜ planned

## Launcher

| Feature | Status |
|---------|--------|
| egui GUI + design system | ✅ |
| Profile create/edit/duplicate/delete/import/export | ✅ |
| SQLite storage + migrations | ✅ |
| Microsoft OAuth device code + refresh | 🟡 |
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
| Mod menu (search/categories) | ✅ |
| Feature enable/disable | ✅ |
| HUD editor (drag/drop, scale, colors) | ✅ |
| Keybindings (persistent) | ✅ |
| Auto-save config | ✅ |
| Main/pause menu integration | ✅ |
| HUD elements (fps, ping, coords, cps, …) | 🔶 |
| Settings profiles | 🔶 |
| Presets + export/import | 🔶 |

## Online features (backend-dependent, separate)

⬜ friends, presence, cosmetics, voice — APIs defined, no backend service shipped.

## Known limitations

See `docs/development/limitations.md`.
