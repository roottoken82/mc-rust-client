# Remaining limitations

Honest, up-to-date list of what is not done or cannot be verified here.

## Verification status

| Area | Status |
|------|--------|
| Rust workspace (8 crates) | ✅ 47 tests pass; `cargo check`/`test`/`clippy` clean; Windows (gnu) cross-compiles |
| Launcher GUI | ✅ computer-control test: 8 pages render, navigation + resize verified (Linux WSLg/X11) |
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

## Platform / security

- Token storage: encrypted at rest (AES-256-GCM; machine key or passphrase).
  OS-keychain integration (Windows DPAPI / Linux secret service) not yet wired.
- Microsoft sign-in requires the operator's Azure AD public-client registration
  (`VESPER_MS_CLIENT_ID`); not bundled.

## Known review findings

See `docs/development/REVIEW-findings.md`; fixes tracked on
`fix/security-review-findings`.
