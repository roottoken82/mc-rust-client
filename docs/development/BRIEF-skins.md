# Brief: Skin manager + 3D player model (feat/skins)

You are in worktree branch `feat/skins`. Build on the latest main (pull first).
This is the hardest visual feature — be pragmatic but real.

## Goal

A home-page 3D player preview + a full Skin manager page in the launcher.

## Tasks (in `launcher/crates/app`)

### A. 3D player model (home page)

Render a Minecraft player model from a 64x64 skin PNG:
- 6 cuboid parts (head, body, left/right arm, left/right leg) with correct
  skin UV mapping and outer (hat/jacket/sleeve/pant) layers.
- Slim (Alex, 3px arms) vs wide (Steve, 4px arms) support.
- Auto slow rotation; drag to rotate; scroll to zoom.
- Subtle lighting/shading; idle bobbing animation; smooth transition when the
  skin changes; model size scales with the window.
- Show an error placeholder when no skin is available.

Implementation guidance: decoding the PNG via the `image` crate is required.
For rendering, prefer a real 3D approach using eframe's renderer: an
`egui::PaintCallback` backed by a small wgpu/glow mesh pass, OR render the
model to an offscreen texture and redraw on input. If a full GPU 3D pipeline
is not feasible in this environment, fall back to a software-rendered
(cpu) cuboid rasterizer producing a texture — this is acceptable as long as
rotation/zoom/lighting are real. Document which approach you took in code
comments.

### B. Skin manager page (Skins)

- Import a PNG skin (validate 64x64 or 64x32, upscale 64x32→64x64).
- 3D preview before applying; Classic/Wide and Slim selection.
- Local skin library with thumbnail previews, naming, favorites, delete.
- Layer toggle (show/hide outer layers).
- Apply to the signed-in Minecraft account via the official endpoint:
  `PUT https://api.minecraftservices.com/minecraft/profile/skins` (auth:
  Bearer <minecraft access token>; body variant `classic` or `slim`, `url`
  is NOT used — you upload the raw PNG bytes). Handle success/error states
  and restore the previous skin on error.
- Persist the library (skins + metadata) to disk under the data dir; survive
  restart. Cache decoded textures.
- Clearly mark each skin as "local preview only" vs "applied to account".
- No credentials logged; no unofficial bypasses.

## Acceptance

- `cargo build -p app` succeeds; `cargo clippy -p app` no errors.
- Skin import/library/apply flow works end-to-end (account apply requires a
  real token; handle missing-token with a clear message, never fake success).
- Home page shows the 3D model without obscuring the Play button.

## Report

Report the rendering approach chosen, what works vs what is stubbed, build
result, commit SHA. Be honest about the 3D fidelity achieved.
Commit: `git add -A && git commit -m "feat(app): skin manager + 3D player model"`.
