# GUI test matrix

Legend: ✅ BESTANDEN · ❌ FEHLGESCHLAGEN · ⛔ BLOCKIERT · ➖ NICHT GETESTET

| # | Test | Linux (WSLg) | Windows | Notes |
|---|------|--------------|---------|-------|
| 1 | Launcher window opens | ✅ | ➖ | X11/Xwayland (`WAYLAND_DISPLAY` unset): `xdotool search --class vesper` → 6291458, title `Vesper Client`, 1180×760. Native Wayland launch (`WAYLAND_DISPLAY=wayland-0`) creates no X11 window visible to xdotool/scrot. Shot `01-home.png` |
| 2 | Sidebar navigation | ✅ | ➖ | Clicked Home, Profiles, Mods, Modpacks, Accounts, Downloads, Logs, Settings; each page renders. Home "Open Profiles" button also navigates. Shots `01-home.png` … `08-settings.png`, `13-open-profiles.png` |
| 3 | Home: profile card + version selector | ➖ | ➖ | Empty state ("No profiles yet") renders; version selector not shown without a profile. Shot `01-home.png` |
| 4 | Profiles: create/edit/duplicate/delete | ➖ | ➖ | Create-profile form renders with Name/Game version/Channel/Loader/Java/Memory/JVM args; not submitted. Shot `02-profiles.png` |
| 5 | Profiles: import/export | ➖ | ➖ | Section visible below fold; not exercised. |
| 6 | Accounts: device-code display | ⛔ | ➖ | Clicked "Sign in with Microsoft": shows `Microsoft client id is not configured (set VESPER_MS_CLIENT_ID)`; no device code issued because `VESPER_MS_CLIENT_ID` is unset. Shot `05-accounts.png`, `09-accounts-signin.png` |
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

## Run environment / method

- Date: 2026-12-16; OS: Fedora Linux 44 (WSL), kernel 6.18.58.1-microsoft-standard-WSL2, WSLg, 3840×1080.
- GPU: llvmpipe software Vulkan (Mesa 26.2.3); `MESA-EGL` DRI3/EGL init warnings, app falls back to Vulkan/llvmpipe. Rendering itself succeeded.
- Input: `xdotool` (mousemove/click/windowsize/windowfocus) at absolute coords + window-relative offset.
- Capture: `scrot` of root window is blank under Xwayland (12 KiB, 1 color) and `xdotool` only sees X11 windows, so the app was launched with `WAYLAND_DISPLAY` unset (X11 backend on Xwayland) and captured per-window with `import -window <id>` (ImageMagick). Native Wayland rendering is not verified by this run.

## Runs

| Date | Build | Commit | OS | Passed | Failed | Blocked | Notes |
|------|-------|--------|----|--------|--------|---------|-------|
| 2026-12-16 | debug `launcher/target/debug/vesper` | `c77b51b` | Fedora 44 WSL (WSLg) | 3 | 0 | 4 | Steps 1-6 + scroll/Open Profiles; X11/Xwayland backend forced; 1 open layout bug (#1) |
| 2026-12-17 | release `launcher/target/release/vesper` | `821fc2e` | Fedora 44 WSL (WSLg) | 3 | 0 | 4 | Regression re-test after security fixes (X11/Xwayland forced): Home/Profiles/Settings render and navigate. Bug #1 confirmed fixed at 900×600 — footer (Data path, v0.1.0) visible, sidebar scrolls to Active profile/Account. No regression. Shots `release-821fc2e-*.png` |

## Bugs

| # | Repro steps | Sanitized shot | Status |
|---|-------------|----------------|--------|
| 1 | Launch at 1180×760, `xdotool windowsize <win> 900 600` → sidebar bottom footer (Account label, Data path, version) clipped at 600 px height; sidebar has no scroll. Product bug, minor layout. | `10-resize-900x600.png`, `14-sidebar-scroll-900x600.png` | FIXED `fe9328c` — footer pinned to bottom, content in ScrollArea |
