# Brief: 3D Steve default + Frutiger Aero/Glass themes (feat/steve-themes)

You are in worktree branch `feat/steve-themes` (base = current main). Pull
latest first.

## Part A — 3D Steve model when no account is connected

The home page already renders a 3D player via `skin_render` / `home_skin_preview`
but shows an error placeholder when no skin/account exists. Change it so the
first launch (no account) shows a real rendered 3D "Steve" model:

1. When no account/skin is available, render a default humanoid model with a
   GENERATED placeholder texture (skin-tone body, dark hair/eyes, blue shirt,
   blue jeans — a generic blocky look). Do NOT bundle or hotlink Mojang's
   copyrighted Steve texture; generate the 64x64 texture procedurally in code
   (a small function that fills the head/body/limb UV regions with neutral
   colors) so it is our own asset.
2. The model must: auto-rotate slowly, support mouse drag to rotate, scroll to
   zoom, have lighting/shading, an idle bob animation, responsive scaling.
   These already exist in `skin_render`; just feed the default texture instead
   of erroring.
3. Show the name "Steve" and status "No account connected" on the home page in
   that state, plus a discreet "Sign in" button.
4. Smooth transition: when the user later signs in, swap to their real skin
   without a jarring reset (fade or immediate is acceptable if simple).

## Part B — Frutiger Aero + Glass themes (add two presets)

Add two new built-in presets to the theme system
(`launcher/crates/core/src/theme.rs` + the Java mirror in
`minecraft-mod/common/src/main/java/dev/rosty/sync/Presets.java`), keeping all
existing presets and the custom-theme feature intact.

1. **Frutiger Aero** — glossy 2000s look: sky-blue gradients, light glassy
   surfaces. Tokens (semantic): background `#BDE3F5`, sidebar `#D8EEF8`,
   card `#EAF6FB`, elevated `#FFFFFF`, text `#0B3B54`, text_secondary
   `#4A7285`, border `#A8D4E8`, accent_start `#3FA9F5`, accent_end `#7FE0C3`,
   hover `#D2EEFA`, focus `#0B8ED0`, selection `#3FA9F5`, success/warning/error
   keep semantic hues readable on light bg.
2. **Glass** (glassmorphism) — dark translucent feel: background `#0F1117`,
   sidebar `#161A24`, card `#1C2230`, elevated `#242B3D`, text `#F4F6FB`,
   text_secondary `#9AA5B8`, border `#2E3648`, accent_start `#5EEAD4`,
   accent_end `#818CF8`, hover `#242B3D`, focus `#5EEAD4`, selection `#5EEAD4`.
3. Give both a distinct visual identity: Frutiger Aero uses glossy/skeuomorphic
   card shading; Glass uses translucent/blurred panels and thin borders. If
   full blur is infeasible in egui, approximate with layered translucent fills
   and a subtle gradient (document the approximation).
4. Add them to `PRESET_IDS` in display order after Porcelain, and update the
   Java `Presets.java` mirror identically (exact hex values).
5. Update any theme-count assertion/tests.

## Acceptance

- `cargo build -p app` + `cargo test -p app` green; Java `:common:test` green.
- Both themes switch and persist; Classic stays default.
- Home page shows the generated Steve model when logged out.

## Report

Report: Steve texture approach, theme tokens, visual effects implemented,
test results, commit SHA.
Commit: `git add -A && git commit -m "feat(app): default 3D Steve model + Frutiger Aero and Glass themes"`.
