# Compatibility matrix

## Loaders

| Loader | Support | Versions | Notes |
|--------|---------|----------|-------|
| Vanilla | ✅ full | all releases (snapshots optional) | no in-game features, plain start |
| Fabric | ✅ full | per Fabric loader availability | primary mod build target |
| Forge | ✅ adapter | per Forge availability | mod builds via ForgeGradle |
| NeoForge | ✅ adapter | per NeoForge availability | mod builds via NeoGradle |
| Quilt | 🔶 extensible | per Quilt availability | via Fabric-compatible loader interface |

In-game features (mod menu, HUD, keybindings) require a supported loader. The
launcher clearly marks which features need a loader; Vanilla always starts.

## Java runtime requirements

| Minecraft version | Required Java |
|-------------------|---------------|
| ≤ 1.16.5 | Java 8 |
| 1.17 | Java 16 |
| 1.18 – 1.20.4 | Java 17 |
| 1.20.5+ | Java 21 |

The launcher resolves the Java version automatically from the version metadata
and downloads a managed runtime (Temurin) for Windows and Linux, or uses a
manually selected installation.

## Mod loaders vs. Java

| Loader | Java requirement (typical) |
|--------|----------------------------|
| Fabric 0.14+/1.x | Java 17+ (21 for 1.20.5+) |
| Forge 1.17+ | Java 17+ |
| NeoForge 1.20.2+ | Java 17+ (21 for 1.20.5+) |

## Tested combinations

Tracked per-profile; see `docs/development/STATUS.md`. Untested combinations are
marked as such and shown as "untested" rather than "unsupported". Concrete
incompatibilities (e.g. a mod requiring a missing dependency or a newer loader)
are surfaced with an explanation and suggested resolution before launch.

No claim of universal mod compatibility is made: conflicts are detected and
reported, not silently resolved.
