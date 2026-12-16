# Brief: Dynamic UI polish (feat/dynamic-ui)

You are in worktree branch `feat/dynamic-ui`. Build on the NEW theme system
(theme-app branch may already be merged into main; pull latest first with
`git pull --ff-only origin main`).

## Goal

Make the launcher feel like a polished product. All visual motion must respect
the active theme (semantic tokens from `core::theme`) and an
"animations: reduced" toggle.

## Tasks (in `launcher/crates/app`)

1. **Hover scale** — cards and primary buttons scale up slightly (1.02–1.04) on
   hover with a short ease.
2. **Page transitions** — a quick fade/slide when switching sidebar pages.
3. **Animated sidebar** — sidebar collapses/expands smoothly (a hamburger
   toggle), with the content area reflowing.
4. **Responsive layout** — cards/columns reflow at narrow widths; no clipped
   text or overlapping elements at any size (verify at 640px width too).
5. **Animated gradients** — the Classic red-orange gradient (and other themes'
   gradients) subtly animate (shift) on the Play button and progress bars.
6. **Shadows/focus/glow** — subtle drop shadows on cards, visible focus rings
   on keyboard focus, sparse glow on primary controls.
7. **Animated dropdowns/dialogs** — combos and confirm dialogs fade/scale in.
8. **Skeleton loaders** — while a download/manifest fetch is in flight, show
   skeleton placeholders in Mods/Downloads rather than blank areas.
9. **Toast notifications** — use the existing notify system but render as
   transient toasts that slide in and auto-dismiss, with theme status colors.
10. **Animated progress** — smooth progress-bar animation (not steppy).
11. **Smooth scrolling** — egui scroll areas use smooth scroll.
12. **Reduced animations** — a settings toggle that disables all of the above.

Add a `ui/anim.rs` (or similar) module with an `Animations` flag + helper
easing functions. Use `ctx.animate_value_with_time` / `ctx.animate_bool`
where suitable.

## Acceptance

- `cargo build -p app` succeeds; `cargo clippy -p app` no errors.
- Every animation respects the reduced-motion toggle.
- No todo!/unimplemented!/hardcoded colors.

## Report

Report changed files, approach, build/clippy result, commit SHA.
Commit: `git add -A && git commit -m "feat(app): dynamic UI — animations, toasts, responsive layout, skeleton loaders"`.
