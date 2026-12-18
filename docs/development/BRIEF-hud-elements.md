# Brief: Implement remaining HUD elements (feat/hud-elements)

You are in worktree branch `feat/hud-elements`. `git pull --ff-only origin main` first.

## Problem

The Java HUD renderers implement 10 of 18 HUD ids and print an honest but
unshippable `id + ": not implemented"` for 9 more. Implement all 9 with real,
live data. NO placeholders, NO "not implemented" strings, NO fake values.

## Files (edit only these)

- `minecraft-mod/fabric/src/main/java/dev/rosty/fabric/HudRenderer.java`
- `minecraft-mod/mojmap-shared/src/main/java/dev/rosty/mojmap/MojmapHudRenderer.java`

The full id list is in `minecraft-mod/common/src/main/java/dev/rosty/sync/Ids.java`
(already complete). The ids to implement are the ones currently falling into the
`default -> id + ": not implemented"` arm:

| id | real data |
|---|---|
| `COMPASS` | player yaw → cardinal heading, e.g. `"N 180°"` / `"NE 135°"`. Use `player.getYRot()` (mojmap) / `player.getYaw()` (fabric). |
| `KEYSTROKES` | WASD/Space/Sprint/Crouch down-state from the key mappings: `mc.options.keyUp.isDown()` etc. (mojmap `net.minecraft.client.KeyMapping`; fabric `net.minecraft.client.option.KeyBinding`). |
| `MODULES` | names of enabled client features from the module/config manager (find the existing enabled-feature list in this module; reuse it — do not invent a new one). |
| `POTIONS` | active mob effects: `player.getActiveEffects()` → name + amplifier (mojmap `MobEffectInstance`; fabric `StatusEffectInstance`). Empty → `"Potions -"`. |
| `ARMOR` | durability of the 4 armor slots (helmet/chest/leggings/boots): `player.getInventory().armor` (mojmap) / `player.getInventory().armor` (fabric). Show remaining durability. Empty slots skipped. |
| `ITEM_COUNTER` | held item stack count + total of that item across the whole inventory. |
| `INVENTORY_PREVIEW` | render a small slot grid (hotbar or armor + hotbar) using the existing `drawRoundedRect` helper and item textures via `graphics.renderItem`/`context.drawItem`. No text needed beyond maybe `"Inv"`. |
| `SERVER` | current server IP + online player count: `mc.getCurrentServer()` (mojmap) / `client.getCurrentServerEntry()` (fabric). Offline → `"Server -"`. |
| `CROSSHAIR` | draw a custom crosshair (small plus/gap cross) centered on the element anchor using screen-center math; respect the element color/alpha already passed in. |

## Constraints

- Keep the two renderers API-identical in behavior (mojmap vs fabric mappings
  differ, logic must match).
- Reuse the existing per-element color/alpha/scale plumbing already in
  `drawElement`/`computeLayout`. Do not change the layout/theme contracts.
- All text must be locale-safe (`Locale.ROOT` where formatting).
- Remove the `default -> id + ": not implemented"` arm; make unknown ids render
  nothing (skip) instead — but every id in `Ids.Hud.ALL` must now be implemented.
- Do NOT touch `sync.rs` in the Rust side or `Ids.java` (they are already complete).

## Acceptance

- `cd minecraft-mod && ./gradlew :common:test` green (existing tests).
- `./gradlew :fabric:build :forge:build :neoforge:build` compile (loader JARs build).
- `grep -rn "not implemented" minecraft-mod --include=*.java` returns NOTHING
  except comments — remove the marker strings entirely.
- Report: per-id approach (one line each), build result, test result, commit SHA.

Commit: `git add -A && git commit -m "feat(mod): implement all 18 HUD elements (compass, keystrokes, modules, potions, armor, item counter, inventory preview, server, crosshair)"`.
