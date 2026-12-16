# Vesper

A modern, fully independent Minecraft Java Edition client.

- **Launcher** — Rust (egui GUI, SQLite storage, Microsoft auth, download
  manager, version/Java management, Modrinth/CurseForge/mrpack modpacks,
  isolated profiles).
- **Mods** — own Java mods for Forge, NeoForge and Fabric: in-game mod menu,
  HUD editor, persistent keybindings, bidirectional settings sync with the
  launcher.

The game remains the original Minecraft Java Edition, launched with an
appropriate JVM. Vesper adds its own identity, design, menus, HUD and settings.

## Status

See [`docs/development/STATUS.md`](docs/development/STATUS.md) for the live
feature matrix, known issues and the list of remaining limitations.

## Building

```bash
# Rust launcher (Linux)
cd launcher
cargo build --release

# Rust launcher (Windows, cross-compiled from Linux)
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu

# Java mods (needs JDK 17+)
cd minecraft-mod
./gradlew build
```

## Docs

- [Architecture](docs/architecture/overview.md)
- [Compatibility matrix](docs/compatibility/matrix.md)
- [Development](docs/development/overview.md)
- [User guide](docs/development/user-guide.md)

## License

See [LICENSE](LICENSE). Vesper does not distribute any Minecraft, Mojang,
Forge, NeoForge, Fabric, CurseForge or Modrinth files.
