# Brief: Vesper Java mod (minecraft-mod)

You are the Java mod team. Build the entire `minecraft-mod/` tree. Work ONLY in
`minecraft-mod/` and `docs/`. Do not touch `launcher/`.

## Context

Vesper is a Minecraft Java Edition client: a Rust launcher plus Java mods. The
mods provide an in-game mod menu, a HUD editor, and persistent keybindings that
sync with the launcher. The game stays original Mojang Minecraft.

Read `AGENTS.md` and `docs/architecture/overview.md` first. The cross-language
contract is `launcher/crates/core/src/sync.rs` (Rust) — you must MIRROR it in
Java. Read that file and `launcher/crates/core/src/ids.rs` carefully; they
define the exact JSON schema and the well-known ids.

## The contract (must match exactly)

Sync file: `vesper-sync.json` in the game/instance directory.

- `schema_version`: int, currently **1**. On load, reject a larger version;
  migrate older ones.
- `written_by`: `"launcher"` | `"mod"`.
- `updated_at`: RFC 3339 string.
- `hotkeys`: map action-id → `{key, modifiers[]}`.
- `hud`: map element-id → `{enabled, x, y, scale, anchor, color{r,g,b,a}, background{enabled,color{r,g,b,a},radius,border}}`.
  - `anchor`: `"top_left" | "top_right" | "bottom_left" | "bottom_right" | "center"`.
  - `x`,`y` normalized 0..1, `scale` float, `color`/`background.color` are `{r,g,b,a}` floats 0..1.
- `features`: map feature-id → `{enabled, settings{}}`.
- `graphics`: `{fps_limit:int, vsync:bool, render_distance_multiplier:float}`.
- `theme`: `{background, surface, primary, accent, text, text_secondary}` hex strings.

Well-known ids are in `launcher/crates/core/src/ids.rs` (hud element ids, feature
ids, action ids). Mirror them as Java constants in a `dev.vesper.sync.Ids`
class. Default hotkeys/HUD are in `launcher/crates/profiles/src/defaults.rs`;
mirror them in `dev.vesper.sync.Defaults`.

Merge semantics (mirror `merge()` in `sync.rs`): map fields merge per-key
(incoming wins on collision, base keeps absent keys); scalars come from incoming.

Atomic writes: write to a temp file in the same directory, then
`Files.move(..., ATOMIC_MOVE)`.

## Toolchain

- JDK 21 is on PATH as `java`/`javac`/`jar` (works). `java -version` prints 21.
- No Gradle installed. Bootstrap it yourself: download a Gradle 8.x
  distribution (e.g. `https://services.gradle.org/distributions/gradle-8.14.2-bin.zip`),
  unzip under `minecraft-mod/.gradle-dist/` (gitignored), and use
  `./gradle` via a wrapper you generate (`gradle wrapper`), OR commit the
  wrapper files. Network is available.

## What to build

Gradle multi-project with modules `common`, `fabric`, `forge`, `neoforge`.

### common (no Minecraft dependency; pure Java + a JSON lib)

Package `dev.vesper.*`. Contains:
- `dev.vesper.sync.SyncPayload` + all record/class types above, with Gson or
  Jackson serialization matching the JSON schema exactly. Choose one JSON lib
  and use it consistently.
- `dev.vesper.sync.SyncFile` — load/save/merge + `SyncFile.reconcile` helpers.
- `dev.vesper.sync.Ids`, `dev.vesper.sync.Defaults`.
- `dev.vesper.config.VesperConfig` — in-memory config (hotkeys, hud, features,
  graphics, theme) with change listeners, auto-save, and `fromSync`/`toSync`.
- `dev.vesper.hud.HudElementModel`, `dev.vesper.keybind.KeyBinding` domain types.
- Unit tests for merge, roundtrip, defaults, key-conflict detection.

### fabric (buildable; primary target)

Fabric Loom setup for a recent stable Minecraft (1.21.x). `fabric.mod.json`,
a `ClientModInitializer` entrypoint, and:
- Register a `ModMenuApi`-compatible mod menu if feasible; otherwise a simple
  in-game config screen. MUST open via a keybind (default right-shift).
- Keybinding system using Fabric's `KeyBindingHelper` + `ClientTickEvents`.
- HUD renderer using `HudRenderCallback` (draw text/boxes for at least: FPS,
  coords, ping, CPS, clock, memory). Others may be stubs with an honest
  "not implemented" marker, but FPS/coords/clock/ping/CPS must render real data.
- Drag-and-drop HUD editor screen (scale, position, color, background toggles).
- Persistent config: load `vesper-sync.json` on start, write atomically on
  change, and keep working with the launcher closed.
- `ClientTickEvents` to apply `graphics.fps_limit`/`vsync` where possible.

### forge + neoforge (adapters)

Set up the correct Gradle toolchains (`net.minecraftforge.gradle` for Forge,
`net.neoforged.gradle` for NeoForge) with the same `common` code as a
dependency (`common` as a plain Java library / jar). Provide the entrypoint
(`@Mod` annotation class), keybinding registration, and HUD hook using each
loader's event bus. These two may be less complete than fabric — document
exactly what compiles vs. what is stubbed in a `minecraft-mod/README.md`.

## Acceptance (must all be true)

1. `./gradlew build` (or your wrapper) completes successfully for `common` and
   `fabric` at minimum; forge/neoforge builds attempted and any failure
   documented with the exact cause.
2. `common` unit tests pass (merge, roundtrip, defaults, conflict detection).
3. `minecraft-mod/README.md` documents the structure, how to build each loader,
   and an honest table of implemented vs. stubbed features.
4. No placeholders: FPS/coords/clock/ping/CPS render real values; the mod menu
   and HUD editor are functional; keybindings and HUD persist across restarts.

## Report back

When done (or blocked), summarize: what builds, what tests passed, the exact
Gradle version used, and any forge/neoforge blockers. Keep the output factual.
