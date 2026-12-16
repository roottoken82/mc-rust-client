# Architecture

Vesper is a modular monorepo split into a Rust launcher and Java mods.

## Rust launcher

Crate boundaries (layered, dependencies point inward):

```
app ──► profiles ──► storage ──► core
  │         │           │
  │         ▼           ▼
  │      minecraft   (rusqlite)
  │         │
  ├──► downloads ──► core
  ├──► modpacks  ──► downloads, minecraft, storage
  ├──► auth      ──► core, storage
  └──► platform  ──► core
```

- `core` — domain types, unified errors, the versioned sync contract.
- `storage` — SQLite (rusqlite) with numbered, forward-only migrations.
- `profiles` — profile CRUD, defaults + per-profile overrides, keybind conflict
  detection, import/export.
- `auth` — Microsoft OAuth device-code flow, token refresh, secure storage.
- `downloads` — queue-based download manager: progress, resume, checksum,
  cancel/retry, integrity check.
- `minecraft` — version manifest, version JSON, library/asset resolution, Java
  runtime selection (managed + manual), game launch command construction.
- `modpacks` — Modrinth + CurseForge APIs, `.mrpack` import, dependency
  resolution, conflict detection, safe ZIP extraction, backup/restore.
- `platform` — portable vs. standard data dirs, OS detection, process
  supervision, path handling (spaces/Unicode).
- `app` — egui/eframe GUI, design system, all pages, launch flow wiring.

## Java mods

```
common ──► (pure Minecraft-agnostic core + loader-neutral glue)
  ▲  ▲  ▲
  │  │  └─ fabric   (Fabric Loader + Fabric API)
  │  └──── forge    (Forge)
  └─────── neoforge (NeoForge)
```

`common` holds the mod menu model, HUD model, keybinding registry, config
schema, atomic JSON persistence and the sync-file reader/writer. Loader
adapters only translate events, key handling, screen registration and mod-list
discovery.

## Cross-language contract

The launcher and the mod exchange settings through an atomically-written,
versioned JSON file per instance: `vesper-sync.json` in the game directory.
The format and well-known IDs are defined in `launcher/crates/core/src/sync.rs`
and mirrored in `minecraft-mod/common/src/main/java/dev/vesper/sync/`.

Rules:

- `schema_version` is bumped on any breaking change; both sides implement a
  migration for the previous version.
- Atomic writes: write to a temp file in the same directory, then rename.
- The mod persists its own config even when the launcher is closed; the
  launcher ingests it on next launch (timestamp + source-aware merge so stale
  launcher data never clobbers newer in-game edits).

## Data model

- Global settings and profiles live in SQLite at the data dir root.
- Each profile has an isolated game directory (`.minecraft` layout) for
  version-specific assets, mods, configs and worlds.
- Portable mode keeps everything under one folder; standard mode uses the OS
  user directories.
