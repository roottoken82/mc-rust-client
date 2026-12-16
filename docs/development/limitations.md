# Remaining limitations

Honest, up-to-date list of what is not yet done or cannot be done.

## Not implemented yet

- Full HUD element rendering set (fps/ping/coords implemented; compass,
  inventory preview, potion effects, armor status pending per-loader).
- Settings profiles and preset import/export inside the mod.
- CurseForge modpack import beyond the documented API subset.
- Online features (friends, presence, cosmetics, voice): APIs specified but no
  backend service shipped.
- Quilt-specific loader adapter (extensible interface only).

## Structural / legal

- No universal mod compatibility is possible; conflicts are detected and shown,
  not auto-resolved.
- Microsoft/CurseForge APIs require the operator's own registered app and API
  key; keys are never committed.
- Launching the actual game requires a valid, owned Minecraft account; not
  testable in CI.

## Untested (needs real account / GPU / native GUI)

- Real Microsoft sign-in and game launch.
- Native GUI interaction on Windows.
- Cross-compiled Windows binary runtime behavior (compiles; not run here).

## Platform

- OS-credential storage (Windows DPAPI / Linux secret service) not yet wired;
  tokens stored in the data dir with file permissions, with optional
  passphrase encryption planned.
