# Brief: Upgrade 3D skin preview stage (feat/3d-stage)

You are in worktree branch `feat/3d-stage`. `git pull --ff-only origin main` first.

## Goal

The renderer at `launcher/crates/app/src/skin_render.rs` already has real 3D
(rotation, pitch, perspective, zoom, per-face lighting, depth testing,
slim/wide arms, outer layers, idle bobbing, grey fallback). Upgrade it to a
high-quality, product-grade preview stage. Keep it CPU-only (no new deps), keep
the Minecraft pixel look (nearest-neighbor filtering), no excessive glow.

## Tasks (all in `skin_render.rs` unless noted)

1. **Stage**: draw a subtle ground ellipse/slab under the player and a soft
   contact shadow that scales slightly with zoom. The player must sit centered
   and large; no body parts clipped at any zoom/scale.
2. **Lighting**: add (a) a soft ambient/rim light from behind/above to give
   depth, (b) a subtle ground-bounce tint. Keep per-face shading; make the
   silhouette read clearly against both light and dark themes.
3. **Camera**: slightly rotated start view (e.g. yaw ~-30°, pitch ~-5°), slow
   auto-rotation, and mouse-drag rotation with **damping/inertia** (velocity
   decays after release). Scroll zoom already exists — keep it smooth.
4. **Idle animation**: refine to a gentle breathing/sway (small torso bob +
   arm sway), no jitter.
5. **Skin change**: crossfade already exists — verify it still triggers on
   account-skin switch and local import, and that the grey fallback stays
   visible on any texture error.
6. **Filtering**: confirm skin texture sampling is nearest-neighbor (pixel
   crisp). If not, switch to nearest.

Do NOT change the public `show(...)` signature used by `pages/home.rs` unless
absolutely necessary; if you must, update the single call site.

## Acceptance

- `cargo check --workspace` + `cargo clippy -p app --all-targets` clean.
- `cargo test -p app` green.
- Report: per-item approach (one line each), what you verified statically,
  commit SHA. (Note honestly that a real window render cannot be verified here
  without running the GUI — visual QA happens separately.)

Commit: `git add -A && git commit -m "feat(app): 3D preview stage — ground/socket, contact shadow, ambient/rim lighting, damped camera, idle refinement"`.
