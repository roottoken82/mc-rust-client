# Remaining limitations

Honest, up-to-date list of what is not done or cannot be verified here.

## Verification status

| Area | Status |
|------|--------|
| Rust workspace (8 crates) | ✅ 79 tests pass; `cargo check`/`test`/`clippy` clean; Windows (gnu) cross-compiles |
| Launcher GUI | ✅ computer-control test: 8 pages render, navigation + resize verified (Linux WSLg/X11) |
| Theme system (10 presets + custom) | ✅ GUI-QA: all presets switch, contrast-aware text, uniform gallery, persistence |
| Responsive layout | ✅ breakpoints, sidebar collapse, window size/pos persistence (GUI-verified) |
| Skin manager + 3D model | 🟡 implemented + unit-tested; account upload needs a real token (not exercised) |
| Java mod (common) | ✅ 19 tests pass (sync contract + config) |
| Java mod (fabric/forge/neoforge) | 🟡 build-verified only — no real client launched here (no GPU/account) |
| Real Minecraft launch | ⛔ needs a valid owned account + interactive sign-in |
| In-game mod menu/HUD runtime | ⛔ needs a real MC session |
| Windows runtime behavior | 🟡 cross-compiles; not executed (no Windows host here) |

## Functional limitations

- **Online features** (friends, presence, cosmetics, voice) — API surface defined,
  no backend service shipped; none faked.
- **Quilt** — extensible loader interface only, no dedicated adapter.
- **Some HUD elements** (compass, keystrokes, modules, potions, armor, inventory
  preview, server, crosshair) render an explicit "not implemented" marker;
  the HUD editor can still position/style them.
- **Third-party Mod Menu (Fabric) integration** — the mod menu is opened by a
  keybind, not registered into the third-party Mod Menu API.
- **CurseForge** — documented API subset; modpack import via `.mrpack` is the
  primary path.
- **Settings profiles / preset export-import (in-game)** — partially implemented.
- **Theme backdrop blur** — egui exposes no backdrop-blur pass. The Glass
  preset approximates glassmorphism with layered translucent fills, a subtle
  gradient sheen and hairline borders; Frutiger Aero uses glossy card sheens
  and sky gradients.

## Offline / demo

- **Offline full-version launch without an account is NOT implemented** — the
  official Minecraft Java Edition requires a Microsoft account that owns the
  game (verified via the entitlements check). An offline "Steve" full launch
  would bypass that purchase check, which the project deliberately does not do.
  The launcher therefore shows "No account connected" + a sign-in prompt until
  a legitimate sign-in occurs.
- **Demo mode** — Minecraft's official demo requires a Microsoft demo account
  and separate demo-version files; it is not implemented. It is not a shortcut
  to the full version.

## Platform / security

- Token storage: encrypted at rest (AES-256-GCM; machine key or passphrase).
  OS-keychain integration (Windows DPAPI / Linux secret service) not yet wired.
- Microsoft sign-in requires the operator's Azure AD public-client registration
  (`ROSTY_MS_CLIENT_ID`); not bundled.

## Known review findings

See `docs/development/REVIEW-findings.md`; fixes tracked on
`fix/security-review-findings`.
