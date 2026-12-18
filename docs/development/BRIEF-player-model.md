# Brief: Player model overhaul (feat/player-model)

You are in worktree branch `feat/player-model`. `git pull --ff-only origin main` first.

## Goal

Make the 3D player preview in `launcher/crates/app/src/skin_render.rs` match
Lunar/NoRisk quality: a real, complete Minecraft model rendered cleanly, large
and centered, with correct proportions, lighting and interactions. Keep it
CPU-only (no new deps), keep the Minecraft pixel look.

## Rendering

1. **Model**: head / body / both arms / both legs as separate cuboids with
   correct VANILLA proportions and joint positions (head 8×8×8, body 8×12×4,
   arms 4×12×4, legs 4×12×4; arm pivot at shoulder, leg pivot at hip). Correct
   Classic/Wide AND Slim arm widths (slim arms 3px wide).
2. **Texture**: pixel-accurate, nearest-neighbor sampling (skin pixels stay
   crisp and unaltered). Second skin layer (hat/jacket/sleeves/pants) rendered
   with a correct small spatial OFFSET, not coplanar.
3. **Camera**: perspective 3/4 start view (yaw ~-30°, pitch ~-8°), large
   centered model filling ~70% of the panel height at default zoom.
4. **Lighting**: key light from top + one side, subtle ambient/rim light from
   the opposite side, soft contact shadow under the feet. No blown-out faces,
   no flat shading.
5. **Edges**: geometry edges anti-aliased/smooth (no jagged silhouette), but
   skin texture stays nearest-neighbor crisp.
6. No clipping at any zoom/scale; no jitter or flicker.

## Animation + interaction

- Slow continuous auto-rotation.
- Gentle idle animation (slight arm sway + subtle body bob), smooth, no jitter.
- Mouse-drag rotation with natural damping/inertia (velocity decays after
  release).
- Smooth scroll zoom (clamped).
- Instant skin switch (crossfade already exists — keep it working).
- Responsive: re-fit on window resize.

## Default states

- No account → Steve (brown hair, blue shirt; procedural). If no valid Steve
  texture → full grey 3D avatar. The model is ALWAYS visible.

## Theme-aware stage

The preview stage must tint its lighting/backdrop per active theme:
- Classic → subtle red-orange rim light.
- Frutiger Aero → soft warm daylight.
- Glass → layered translucent backdrop panels.
- Others → a neutral tint derived from the theme accent.

The stage background comes from the active theme (the theme-backgrounds
feature may land in parallel — do NOT depend on it; keep the stage self-reliant
with a procedural backdrop derived from the current theme accent).

Do NOT change the public `show(...)` signature used by `pages/home.rs` unless
unavoidable; if you must, update the single call site.

## Acceptance

- `cargo check -p app` clean; `cargo clippy -p app --all-targets` 0 warnings.
- `cargo test -p app` green.
- Report: per-item approach (one line each), what you verified statically,
  commit SHA. (Real window render is verified separately by GUI-QA.)

Commit: `git add -A && git commit -m "feat(app): player model overhaul — vanilla proportions, second-layer offset, lighting, damped camera, theme-aware stage"`.
