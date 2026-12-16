# Vesper Minecraft Mod

Java side of Vesper: an in-game mod menu, drag-and-drop HUD editor, HUD
renderer, persistent keybindings and a settings sync file shared with the Rust
launcher. Minecraft stays unmodified Mojang Java Edition; the mods only run as
normal Fabric/Forge/NeoForge mods.

The cross-language contract is mirrored from
`launcher/crates/core/src/sync.rs`, `launcher/crates/core/src/ids.rs` and
`launcher/crates/profiles/src/defaults.rs`. Do not edit `launcher/` from this
tree; changing the sync schema requires bumping `SCHEMA_VERSION` on both sides
and adding a migration.

## Structure

```
minecraft-mod/
├── settings.gradle / build.gradle / gradle.properties
├── gradlew, gradle/wrapper/          Gradle 8.14.2 wrapper
├── common/                           Pure Java 21 library, no Minecraft dependency
│   └── src/main/java/dev/vesper/
│       ├── sync/                     SyncPayload, model types, Ids, Defaults, SyncFile
│       ├── config/                   VesperConfig (listeners, auto-save, fromSync/toSync)
│       ├── hud/                      HudElementModel
│       └── keybind/                  KeyBinding domain + KeyConflictDetector
│   └── src/test/java/                JUnit 5 tests
├── fabric/                           Fabric Loom adapter (primary target)
│   └── src/main/java/dev/vesper/fabric/
│       ├── VesperFabricClient.java   Entrypoint, keybindings, tick, graphics, persistence
│       ├── HudRenderer.java          Live HUD renderer
│       ├── VesperModMenuScreen.java  Features, key rebinding, graphics, conflict display
│       ├── HudEditorScreen.java      Drag/drop, scale, anchor, colors, background
│       ├── ClickStats.java           CPS sliding window
│       └── mixin/MouseMixin.java     Raw mouse-button presses for CPS
├── mojmap-shared/                    Shared Mojang-mapped client code for Forge + NeoForge
│   └── src/main/java/dev/vesper/mojmap/
│       ├── MojmapClient.java         Config, key mappings, tick, graphics, HUD
│       ├── MojmapHudRenderer.java    Live HUD renderer
│       ├── MojmapModMenuScreen.java  Mod menu
│       ├── MojmapHudEditorScreen.java HUD editor
│       ├── MojmapClickStats.java     CPS counters
│       └── MojmapTheme.java          Theme color parsing
├── forge/                            Forge 1.21.1 adapter (entrypoint + event wiring)
├── neoforge/                         NeoForge 1.21.1 adapter (entrypoint + event wiring)
└── .gradle-dist/                     Local Gradle bootstrap download (gitignored)
```

`common` is consumed as a plain Java library jar. Fabric embeds it with Loom's
jar-in-jar (`include project(':common')`); Forge and NeoForge embed its compiled
classes into their mod jars. Gson is `compileOnly` in `common` because Minecraft
1.21.1 already ships Gson 2.10.1 at runtime.

## Building

Requirements: JDK 21. The wrapper pins Gradle 8.14.2.

```bash
cd minecraft-mod

# Full multi-project build (common tests + all four modules)
./gradlew build

# Individually
./gradlew :common:test
./gradlew :fabric:build        # -> fabric/build/libs/vesper-fabric-0.1.0.jar
./gradlew :forge:build         # -> forge/build/libs/vesper-forge-0.1.0.jar
./gradlew :neoforge:build      # -> neoforge/build/libs/vesper-neoforge-0.1.0.jar
```

Bootstrap without a system Gradle (already done in this tree; `.gradle-dist`
is gitignored):

```bash
mkdir -p .gradle-dist && cd .gradle-dist
curl -fLO https://services.gradle.org/distributions/gradle-8.14.2-bin.zip
unzip gradle-8.14.2-bin.zip
cd .. && .gradle-dist/gradle-8.14.2/bin/gradle wrapper --gradle-version 8.14.2
```

### Toolchain versions

| Component | Version |
|-----------|---------|
| Gradle wrapper | 8.14.2 |
| Java | 21 |
| Minecraft | 1.21.1 |
| Fabric Loom | 1.10.5 |
| Yarn mappings | `1.21.1+build.3` (v2) |
| Fabric Loader | 0.16.14 |
| Fabric API | 0.107.0+1.21.1 |
| ForgeGradle | 6.0.54 |
| Forge | 1.21.1-52.1.21 |
| ModDevGradle | 2.0.150 |
| NeoForge | 21.1.268 |
| Gson | 2.10.1 (provided by Minecraft) |
| JUnit | 5.11.4 |

Build notes:

- Fabric Loom downloads and remaps Minecraft 1.21.1 on first build.
- Forge uses official Mojang mappings.
- NeoForge ModDevGradle runs NeoFormRuntime and NeoForge binary patches on
  first build. On WSL/9p mounts (`/mnt/c/...`), the bundled streaming decoder
  stalls reading its patch archive from the mount; `neoforge/build.gradle`
  keeps that intermediate `workDirectory` on the local system temp filesystem
  (`java.io.tmpdir`). Final build outputs still land under `neoforge/build/`.

## The sync contract (`vesper-sync.json`)

File location: `<game/instance directory>/vesper-sync.json`.

Schema (mirrors `launcher/crates/core/src/sync.rs`):

- `schema_version`: integer, currently `1`. Loader rejects a larger version
  (`SyncFile.UnsupportedSchemaException`) and migrates older versions forward.
- `written_by`: `"launcher"` or `"mod"`.
- `updated_at`: RFC 3339 timestamp.
- `hotkeys`: map of action id -> `{key, modifiers[]}`.
- `hud`: map of element id -> `{enabled, x, y, scale, anchor, color{r,g,b,a}, background{enabled, color{r,g,b,a}, radius, border}}`.
  Anchors are `top_left`, `top_right`, `bottom_left`, `bottom_right`, `center`.
  Colors are normalized `0..1` floats; positions are normalized `0..1`.
- `features`: map of feature id -> `{enabled, settings{}}`.
- `graphics`: `{fps_limit, vsync, render_distance_multiplier}`.
- `theme`: `{id, name, preset, colors}` where `colors` has the 15 semantic tokens
  `{background, sidebar, card, elevated, text, text_secondary, border, accent_start,
  accent_end, hover, focus, selection, success, warning, error}` (all `#RRGGBB`).
  Mirrors the 8 built-in presets from `launcher/crates/core/src/theme.rs`.

Well-known ids live in `dev.vesper.sync.Ids` (mirrors `launcher/crates/core/src/ids.rs`).
Defaults live in `dev.vesper.sync.Defaults` (mirrors
`launcher/crates/profiles/src/defaults.rs`).

Semantics:

- **Merge** (`SyncFile.merge`): map fields (`hotkeys`, `hud`, `features`) merge
  per key, incoming wins on collision, base keeps keys absent from incoming.
  Scalars, `written_by`, `updated_at`, `graphics` and `theme` come from
  incoming. `SyncFile.mergeByTimestamp` chooses the newer `updated_at` as
  incoming; `SyncFile.reconcile` applies that against the on-disk file.
- **Atomic writes** (`SyncFile.save`): write `.<name>.tmp-<pid>` in the same
  directory, then `Files.move(..., ATOMIC_MOVE, REPLACE_EXISTING)` (falling back
  to `REPLACE_EXISTING` only when the filesystem does not support atomic moves).
- **Persistence**: the mod loads the file on client start, creates defaults when
  missing, writes atomically on every mutation (auto-save) and periodically
  reconciles newer launcher edits from disk without restarting. Everything keeps
  working with the launcher closed; `written_by` is `"mod"` for mod writes.

## Controls

Default keybindings (same as launcher defaults):

| Action | Default key | Behavior |
|--------|-------------|----------|
| Open mod menu | Right Shift | Opens the Vesper menu screen |
| Open HUD editor | O | Opens drag-and-drop HUD editor |
| Toggle HUD | H | Shows/hides the HUD |
| Zoom | C (hold) | Lowers FOV while held (feature `zoom` enabled) |
| Toggle sprint | R | Toggles the persistent sprint feature |
| Fullbright | unbound by default | Toggles gamma boost feature |

Keybindings can be rebound in the mod menu; the UI shows conflicts using the
same key+modifier rules as the launcher. Bindings and HUD layout persist in
`vesper-sync.json` across restarts.

## Feature status

Legend: ✅ implemented · 🟡 implemented, build-verified only (not launched in a
real game client here) · ⬜ stubbed with an explicit marker.

### `common`

| Feature | Status | Notes |
|---------|--------|-------|
| Sync model + exact JSON schema | ✅ | Gson serialization, snake_case field names, lowercase writer, snake_case anchors |
| Theme contract mirror (Theme, ThemeColors, 8 presets) | ✅ | Exact preset hex values + JSON shape, unit-tested |
| Atomic save / load / reject future schema / migrate older | ✅ | Unit-tested |
| `merge` + timestamp merge/reconcile | ✅ | Unit-tested |
| Ids + Defaults mirrors | ✅ | Unit-tested against Rust values |
| `VesperConfig` listeners, auto-save, `fromSync`/`toSync`, disk reconcile | ✅ | Unit-tested |
| `HudElementModel` clamping/editing | ✅ | Unit-tested |
| Key conflict detection | ✅ | Unit-tested |

### Fabric (`vesper-fabric-0.1.0.jar`)

| Feature | Status | Notes |
|---------|--------|-------|
| Fabric Loader entrypoint + `fabric.mod.json` | ✅ | Minecraft 1.21.1, client-only |
| Keybindings (`KeyBindingHelper` + `ClientTickEvents`) | ✅ | Registered for all six actions, rebindable in menu |
| Config load/auto-save/periodic reconcile | ✅ | Uses `vesper-sync.json` in game dir |
| Mod menu screen via right-shift keybind | ✅ | Features, key rebinding, conflict display, graphics controls, HUD editor button |
| ModMenuApi integration | ⬜ | Not wired (avoids extra Mod Menu dependency); custom keybind screen is the entry point |
| Drag-and-drop HUD editor | ✅ | Drag position, scroll/buttons scale, anchor cycle, text/bg color cycle, background/border toggles, add missing elements |
| HUD: FPS | ✅ | `MinecraftClient.getCurrentFps()` |
| HUD: coordinates | ✅ | Live player X/Y/Z |
| HUD: ping | ✅ | Server player list latency (0 when unavailable/singleplayer) |
| HUD: CPS | ✅ | Raw mouse-button mixin on `Mouse#onMouseButton`, left/right one-second windows |
| HUD: clock | ✅ | Local wall clock `HH:mm:ss` |
| HUD: memory | ✅ | JVM heap used/max MB |
| HUD: speed / direction / playtime | ✅ | Velocity blocks/s, horizontal facing, session playtime |
| HUD: compass, keystrokes, modules, potions, armor, item_counter, inventory_preview, server, crosshair | ⬜ | Rendered as `<id>: not implemented` when enabled; editor can add/layout them |
| Graphics: FPS limit, VSync, render-distance multiplier | ✅ | Applied via game options at startup/on config change (limit clamped 10–260, 0 -> 260; render distance clamped 2–32) |
| Features: zoom, fullbright, toggle sprint | ✅ | Zoom hold changes FOV; fullbright sets gamma with restore; toggle sprint persists feature |
| In-game runtime smoke test | 🟡 | Build/compile verified only; no GPU/account launch performed here |

### Forge (`vesper-forge-0.1.0.jar`) and NeoForge (`vesper-neoforge-0.1.0.jar`)

Both adapters share `mojmap-shared/` and expose the same menus, HUD renderer,
config/keybinding runtime and persistence as Fabric. They differ only in loader
wiring:

| Feature | Forge 1.21.1 | NeoForge 21.1 |
|---------|--------------|---------------|
| Gradle toolchain | ForgeGradle 6.0.54, official mappings, Forge 52.1.21 | ModDevGradle 2.0.150, NeoForge 21.1.268 |
| `@Mod` entrypoint | `VesperForge` + `VesperForgeClient` | `VesperNeoForge` |
| Key mapping registration | mod bus `RegisterKeyMappingsEvent` | mod bus `RegisterKeyMappingsEvent` |
| Client tick | `TickEvent.ClientTickEvent.Post` (Forge bus) | `ClientTickEvent.Post` (game bus) |
| HUD hook | mod bus `AddGuiOverlayLayersEvent` adds a `ForgeLayeredDraw` layer | `RenderGuiEvent.Post` (`getGuiGraphics()`) |
| Mouse CPS tracking | `InputEvent.MouseButton.Pre` | `InputEvent.MouseButton.Pre` |
| Mod menu + HUD editor | ✅ shared screens (compile-verified) | ✅ shared screens (compile-verified) |
| Keybindings + HUD persistence | ✅ shared `VesperConfig` (compile-verified) | ✅ shared `VesperConfig` (compile-verified) |
| HUD live values (FPS/coords/ping/CPS/clock/memory + speed/direction/playtime) | ✅ compile-verified | ✅ compile-verified |
| Remaining HUD ids | ⬜ explicit "not implemented" marker | ⬜ explicit "not implemented" marker |
| Graphics/zoom/fullbright/toggle sprint | ✅ compile-verified | ✅ compile-verified |
| Build result | ✅ `:forge:build` succeeded (compiled, jarred) | ✅ `:neoforge:build` succeeded (compiled, jarred) |
| In-game runtime test | 🟡 not launched in a real client | 🟡 not launched in a real client |

Honest limitations for all loaders:

- No real Minecraft client was launched in this environment (no GPU/account);
  compile/build verification is all that was run for loader code. Runtime
  behavior relies on standard 1.21.1 APIs verified with `javap` against the
  mapped Minecraft jars.
- HUD ids without a real data source render `<id>: not implemented` rather than
  fake values. FPS, coordinates, ping, CPS, clock, memory are live; speed,
  direction and session playtime are also live.
- The HUD editor writes atomically on each drag/mutation event; no debounce.
- Mod Menu (third-party) integration is not installed; the keybind screen is the
  mod menu.
