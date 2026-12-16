# Development

## Toolchain

- Rust stable (1.100 tested), `cargo`.
- JDK 17+ for the mods; Gradle via wrapper.
- SQLite 3.x.

## Checks

```bash
cargo check --workspace      # static check
cargo test --workspace       # Rust unit + integration tests
cd minecraft-mod && ./gradlew build   # Java builds + tests
```

## Conventions

- Errors: `thiserror` in `core::error`; every crate re-exports its own error.
- Persistence: SQLite for launcher state; JSON for per-instance sync.
- Atomic file writes everywhere user data is written (temp + rename).
- Paths: never hardcode; all portable data under the configurable data dir.
- Logs: redact tokens/emails; use structured `tracing`.

## Manual test checklist

Needs a real Microsoft account, GPU or native GUI:

1. Sign in (device code), verify ownership check.
2. Vanilla launch of a recent release.
3. Fabric launch with the Vesper mod; open mod menu, move HUD, set hotkeys.
4. Restart game → hotkeys/HUD persisted (launcher closed too).
5. Switch version/profile → compatible settings carried over.
6. Import a `.mrpack` and start it.
7. Move the portable folder and relaunch.
