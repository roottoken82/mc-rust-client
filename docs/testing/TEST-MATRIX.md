# GUI test matrix

Legend: ✅ BESTANDEN · ❌ FEHLGESCHLAGEN · ⛔ BLOCKIERT · ➖ NICHT GETESTET

| # | Test | Linux (WSLg) | Windows | Notes |
|---|------|--------------|---------|-------|
| 1 | Launcher window opens | ✅ | ➖ | X11/Xwayland (`WAYLAND_DISPLAY` unset): `xdotool search --class rosty` → 6291458, title `Rosty Client`, 1180×760. Native Wayland launch (`WAYLAND_DISPLAY=wayland-0`) creates no X11 window visible to xdotool/scrot. Shot `01-home.png` |
| 2 | Sidebar navigation | ✅ | ➖ | Clicked Home, Profiles, Mods, Modpacks, Accounts, Downloads, Logs, Settings; each page renders. Home "Open Profiles" button also navigates. Shots `01-home.png` … `08-settings.png`, `13-open-profiles.png` |
| 3 | Home: profile card + version selector | ➖ | ➖ | Empty state ("No profiles yet") renders; version selector not shown without a profile. Shot `01-home.png` |
| 4 | Profiles: create/edit/duplicate/delete | ➖ | ➖ | Create-profile form renders with Name/Game version/Channel/Loader/Java/Memory/JVM args; not submitted. Shot `02-profiles.png` |
| 5 | Profiles: import/export | ➖ | ➖ | Section visible below fold; not exercised. |
| 6 | Accounts: device-code display | ⛔ | ➖ | Clicked "Sign in with Microsoft": shows `Microsoft client id is not configured (set ROSTY_MS_CLIENT_ID)`; no device code issued because `ROSTY_MS_CLIENT_ID` is unset. Shot `05-accounts.png`, `09-accounts-signin.png` |
| 7 | Settings: theme/data-dir/java | ➖ | ➖ | Page renders: Data directory radio, Resolved paths, memory/Java/JVM prefs, Java options, Theme colors; scrolling works. Controls not exercised. Shots `08-settings.png`, `12-settings-scrolled.png` |
| 8 | Mods: Modrinth search | ➖ | ➖ | Page renders search field + Search button; not submitted. Shot `03-mods.png` |
| 9 | Modpacks: import .mrpack | ➖ | ➖ | Page renders local library, Inspect, Install into profile; not exercised. Shot `04-modpacks.png` |
| 10 | Downloads: progress display | ➖ | ➖ | Empty state `0 active · 0 finished`; no download jobs started. Shot `06-downloads.png` |
| 11 | Logs: tail latest.log | ➖ | ➖ | Empty state "No launch log yet"; Auto-refresh checked; Refresh not clicked. Shot `07-logs.png` |
| 12 | Launch: version download + java resolve | ➖ | ➖ | Not exercised (no profile created / Play not clicked). |
| 13 | Launch: real Minecraft main menu | ⛔ | ⛔ | needs account |
| 14 | In-game: mod menu open/close | ⛔ | ⛔ | needs MC session |
| 15 | In-game: HUD edit + persistence | ⛔ | ⛔ | needs MC session |
| 16 | Window resize / DPI / scroll | ✅ | ➖ | `xdotool windowsize` 900×600 and 1400×900; layout reflows. Wheel scroll works on Settings. DPI scale = 1 (not changed). Shot `10-resize-900x600.png`, `11-resize-1400x900.png`. Bug #1: sidebar footer clipped at 900×600 |
| 17 | Theme: fresh data dir defaults to Classic | ✅ | ➖ | Fresh portable dir (`launcher/target/debug-theme-qa/data`): Home rendered Classic red-orange chrome; Appearance gallery shows Classic with "Active" marker/border. Shots `theme-00-fresh-classic-home.png`, `theme-gallery-classic.png` |
| 18 | Theme gallery: 8 preset cards + active marker | ✅ | ➖ | Re-tested `863a15d` at 1180×760: 2-column grid × 4 rows (Classic/Dracula, Tokyo Night/Catppuccin Mocha, Nord/Oceanic, Ultraviolet/Porcelain), all 8 cards identical height, no staggering, all reachable via page scroll, no horizontal overflow. Bug #2 fixed. Shots `theme-fix-gallery-top.png`, `theme-fix-gallery-bottom.png` |
| 19 | Theme presets: click each changes colors | ✅ | ➖ | Clicked Classic, Dracula, Tokyo Night, Catppuccin Mocha, Nord, Oceanic, Ultraviolet, Porcelain; background/sidebar/card/text/gradient changed and persisted `theme_active` each time. Shots `theme-preset-dracula.png`, `theme-preset-tokyo-night.png`, `theme-preset-catppuccin-mocha.png`, `theme-preset-nord.png`, `theme-preset-oceanic.png`, `theme-preset-ultraviolet.png`, `theme-preset-porcelain.png` |
| 20 | Theme: Classic red-orange Play gradient | ✅ | ➖ | Reset to Classic + created profile: Home Play button shows red-orange gradient (`#F01425`→`#FF7A18`) with dark Play label/icon (contrast 4.83–8.05:1, retested `863a15d`); active sidebar and "Open Profiles" use same gradient. Shot `theme-fix-classic-play.png` |
| 21 | Theme: Create custom theme | ✅ | ➖ | Clicked "Create custom theme" from Porcelain and Classic; editor switched to Custom badge, name "Porcelain Custom"/"Classic Custom", banner shown; not persisted until Save. Shots `theme-custom-created.png`, `theme-custom-edit.png` |
| 22 | Theme: edit color, Save, relaunch persistence | ✅ | ➖ | Edited Background to `#1E3A5F` (valid swatch), clicked "Save theme" → banner "Theme saved / Active theme persisted"; DB `theme_active="custom-classic"`, `custom_themes` contains background `#1E3A5F`. Relaunch: Home background blue `#1E3A5F`; Appearance shows Custom / Classic Custom / `#1E3A5F`. Shots `theme-custom-edit.png`, `theme-custom-saved.png`, `theme-custom-persisted-after-relaunch.png` |
| 23 | Theme: Reset to Classic | ✅ | ➖ | Clicked "Reset to Classic" → banner "Reset to Classic", UI colors reverted to black/red-orange Classic; DB `theme_active="classic"`, custom theme retained in `custom_themes`. Shot `theme-reset-classic.png` |
| 24 | Theme: readability/contrast Classic + Porcelain | ✅ | ➖ | Re-tested `863a15d`: Classic Play dark text on gradient black vs `#F01425`–`#FF7A18` = 4.83–8.05:1. Porcelain Active pill white on `#C54B32` = 4.74:1; primary button labels black (Save theme rendered min 4.79:1 under glyphs, Play 5.45:1+; theme test 7.14:1 on accent end). Note: raw gradient stop `#C54B32` vs black = 4.43:1 (<4.5) in the 14px left padding, not under text. Secondary Porcelain rendered text meets ≥4.5:1 on all surfaces (stored token `#6E6A63` unchanged). Bug #3 fixed. Shots `theme-fix-classic-play.png`, `theme-fix-porcelain-active.png`, `theme-fix-porcelain-primary.png`, `theme-fix-porcelain-play.png` |

## Run environment / method

- Date: 2026-12-16; OS: Fedora Linux 44 (WSL), kernel 6.18.58.1-microsoft-standard-WSL2, WSLg, 3840×1080.
- GPU: llvmpipe software Vulkan (Mesa 26.2.3); `MESA-EGL` DRI3/EGL init warnings, app falls back to Vulkan/llvmpipe. Rendering itself succeeded.
- Input: `xdotool` (mousemove/click/windowsize/windowfocus) at absolute coords + window-relative offset.
- Capture: `scrot` of root window is blank under Xwayland (12 KiB, 1 color) and `xdotool` only sees X11 windows, so the app was launched with `WAYLAND_DISPLAY` unset (X11 backend on Xwayland) and captured per-window with `import -window <id>` (ImageMagick). Native Wayland rendering is not verified by this run.

## Runs

| Date | Build | Commit | OS | Passed | Failed | Blocked | Notes |
|------|-------|--------|----|--------|--------|---------|-------|
| 2026-12-16 | debug `launcher/target/debug/rosty` | `c77b51b` | Fedora 44 WSL (WSLg) | 3 | 0 | 4 | Steps 1-6 + scroll/Open Profiles; X11/Xwayland backend forced; 1 open layout bug (#1) |
| 2026-12-17 | release `launcher/target/release/rosty` | `821fc2e` | Fedora 44 WSL (WSLg) | 3 | 0 | 4 | Regression re-test after security fixes (X11/Xwayland forced): Home/Profiles/Settings render and navigate. Bug #1 confirmed fixed at 900×600 — footer (Data path, v0.1.0) visible, sidebar scrolls to Active profile/Account. No regression. Shots `release-821fc2e-*.png` |
| 2026-12-17 | debug `launcher/target/debug/rosty` (copied to fresh portable dir `launcher/target/debug-theme-qa/`) | `cd2a173` | Fedora 44 WSL (WSLg) | 6 | 2 | 0 | Theme system test: `cargo build -p app` clean; X11/Xwayland forced; fresh portable data dir; Classic default, 8 presets, custom create → edit `#1E3A5F` → Save → relaunch persistence, Reset to Classic. Bugs: #2 theme gallery card layout broken; #3 contrast failures Classic/Porcelain. Shots `theme-*.png` |
| 2026-12-17 | debug `launcher/target/debug/rosty` (fresh portable dir `launcher/target/debug-themefix-qa/`) | `863a15d` | Fedora 44 WSL (WSLg) | 2 | 0 | 0 | Theme bug re-test: `cargo build -p app` clean; X11/Xwayland forced; fresh portable data dir. Bug #2 fixed — 8 cards uniform height in 2×4 grid, all reachable by page scroll at 1180×760, no horizontal overflow. Bug #3 fixed — Classic Play dark text 4.83–8.05:1; Porcelain Active pill 4.74:1 and primary button labels ≥4.5:1 (Save theme min 4.79:1 under glyphs; accent-start stop alone 4.43:1 in left padding). Palette values unchanged; stored tokens unchanged. No regressions. Shots `theme-fix-*.png` |

## Bugs

| # | Repro steps | Sanitized shot | Status |
|---|-------------|----------------|--------|
| 1 | Launch at 1180×760, `xdotool windowsize <win> 900 600` → sidebar bottom footer (Account label, Data path, version) clipped at 600 px height; sidebar has no scroll. Product bug, minor layout. | `10-resize-900x600.png`, `14-sidebar-scroll-900x600.png` | FIXED `fe9328c` — footer pinned to bottom, content in ScrollArea |
| 2 | Settings → Appearance → Theme gallery: preview cards grow progressively taller and start lower for each subsequent preset (Classic ~170px, Porcelain >600px); row overflows card horizontally. At 1180×760 only 4 cards visible, no horizontal scroll; all 8 only reachable in a wide (2300×800) window. | `theme-fix-gallery-top.png`, `theme-fix-gallery-bottom.png` | FIXED `863a15d` — fixed-height header/preview/gradient bar; uniform 2×4 grid at 1180×760, page scroll reaches all 8, no horizontal overflow |
| 3 | Contrast issues: Classic/Play & primary buttons white text on gradient orange end `#FF7A18` = 2.61:1 (Classic), `#EA7635` = 2.94:1 (Porcelain) — below 3:1 large-text and 4.5:1 normal-text WCAG AA; Porcelain accent `#EA7635` on light bg/card = 2.65/2.94:1 (small "Active" label); Porcelain secondary `#6E6A63` on sidebar `#ECEAE4` = 4.47:1 (marginal). | `theme-fix-classic-play.png`, `theme-fix-porcelain-active.png`, `theme-fix-porcelain-primary.png`, `theme-fix-porcelain-play.png` | FIXED `863a15d` — contrast-aware accent/selection text; Classic Play black 4.83–8.05:1, Porcelain Active pill white 4.74:1, primary labels 4.79:1+ under glyphs (accent-start stop 4.43:1 only in unused left padding); Porcelain rendered secondary ≥4.5:1 |
