# Brief: Vesper launcher GUI (crates/app)

You are the GUI team. Build the egui/eframe desktop launcher in
`launcher/crates/app/`. Work ONLY in that crate (and `docs/` if needed). The
backend crates are provided as contracts — READ their `src/lib.rs` doc comments
and use exactly those public APIs. Do not change backend signatures.

## Contract (read these first)

- `vesper_core` — domain types (`Profile`, `LoaderKind`, `Channel`, …), the
  sync contract (`SyncPayload`, `Writer`, `SCHEMA_VERSION`, ids in
  `vesper_core::ids::{hud,feature,action,loader}`), `find_key_conflicts`.
- `storage` — `Database`, `ProfileStore`, `SettingsStore`.
- `profiles` — `ProfileManager`, `defaults`, `bundle::{import_from_file,export_to_file}`,
  `file_sync::{read,write,reconcile}`.
- `platform` — `Paths`, `DataDirMode`, `current_os`, `spawn_detached`,
  `redirect_to_log`.
- `auth` — `AuthManager`, `FileTokenStore`, `Account`, `DeviceCodeResponse`,
  `PollResult`, `TokenStore`, `AccountStore`.
- `downloads` — `DownloadManager`, `DownloadRequest`, `Checksum`, `DownloadProgress`.
- `minecraft` — `VersionManifest`, `VersionDetails`, `build_launch_command`,
  `LaunchContext`, `library_path`, `natives_classifier`, `AssetIndexFile`.
- `modpacks` — `ModrinthClient`, `install_mrpack`, `safe_extract`,
  `detect_conflicts`, `MrpackImportResult`.

NOTE: the backend bodies are being implemented in parallel; you code against
the signatures. They compile today (stubs); final integration happens later.

## Design system

Colors (use them everywhere, no others):
- background `#10121B`, surface `#191D2B`, primary `#8B5CF6`, accent `#22D3EE`,
  text `#F1F5F9`, secondary `#94A3B8`.

Modern, dark, consistent: a left sidebar, content area, consistent padding
(16px), a large primary Play button (accent/primary), rounded corners, hover
states, subtle borders. Support window resizing and DPI scaling (eframe native).

## Architecture (modules you own)

```
src/main.rs   — eframe::run_native, tracing-subscriber init, tokio runtime
src/lib.rs    — VesperApp: eframe::App, owns state, routes to pages
src/theme.rs  — Theme struct + egui Visuals + color constants + helpers
src/state.rs  — AppState: Paths, Database(ProfileStore+SettingsStore),
                ProfileManager, DownloadManager, AuthManager(FileTokenStore),
                VersionManifest cache, selected profile, active page,
                download jobs, status messages
src/launch.rs — the launch flow (below)
src/pages/{home,profiles,mods,modpacks,settings,accounts,downloads,logs}.rs
```

Use `tokio::runtime` (multi-thread) in state; egui runs on the main thread and
sends commands to async tasks via `tokio::sync::mpsc` channels. Progress events
flow back to the UI through shared `Arc<Mutex<…>>` state polled each frame
(egui is immediate mode). Keep it simple and correct — no fake data.

## Launch flow (launch.rs) — must be real and correct

1. Resolve `Paths` (portable by default; settings can switch to standard/custom).
2. `VersionManifest::fetch` (cache in state). Build the version list.
3. On Play: ensure the profile's game dir exists; fetch `VersionDetails`;
   compute required Java major; resolve a java executable (managed runtime dir
   under `paths.runtimes_dir`, or profile `JavaSource::Manual`).
4. Construct `LaunchContext` from the profile + active account (auth tokens).
5. `build_launch_command`, `redirect_to_log` to `paths.logs_dir/latest.log`,
   `spawn_detached`.
6. `profile_manager.touch_played(id)`; write the sync file
   (`file_sync::reconcile`) so the mod picks up hotkeys/HUD.
7. Show a status banner (downloading/running/failed) with a real error message.

Downloads of libraries/assets use `DownloadManager::download` with progress
reported to the UI. This path may be partially stubbed if the backend is still
stubs at your build time — but structure it correctly and mark clearly with a
comment `// wired: downloads::DownloadManager` rather than faking data.

## Pages (all must be functional, no empty buttons)

- **home**: big Play button (launch active profile), profile summary card,
  version/loader selector, recent status.
- **profiles**: list, create (name/version/loader/java/memory), edit,
  duplicate, delete (with confirm; locked profiles warn), import/export via
  file dialogs (egui has no native dialog — use a text field for path, or
  `rfd` is NOT available, so use a path text field + confirm).
- **mods**: Modrinth search box + results grid + "install into profile".
- **modpacks**: list local modpacks, import `.mrpack` (path field), show
  conflicts via `detect_conflicts`, install.
- **settings**: theme colors, launcher prefs, data-dir mode, Java options.
- **accounts**: sign in (device code: show user_code + verification_uri, poll
  with a spinner, handle Pending/Succeeded/Declined/Expired), list accounts,
  set active, logout.
- **downloads**: live progress bars for active jobs.
- **logs**: show the latest launch log (tail of the log file).

## Acceptance

1. `cargo build -p app` succeeds (against the current contract stubs).
2. `cargo clippy -p app` has no errors (warnings acceptable but minimize).
3. The app launches (you cannot open a window here — note that honestly) and
   the code paths are complete: no `todo!()`, `unimplemented!()`, empty
   closures, or dead buttons.
4. Every button triggers a real state change or an async call.
5. `cargo fmt` clean.

## Commit & report

`git add -A && git commit -m "feat(app): egui launcher UI, pages, launch flow"`.
Report: build status, clippy result, a one-line description of each page, and
the commit SHA. Be factual about what you could not run (no window/GUI here).
