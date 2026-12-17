# Brief: Fix theme bugs #2 and #3 (fix/theme-bugs)

You are in worktree branch `fix/theme-bugs` (base = main with theme system,
responsive UI and skins already merged). Two QA bugs from
`docs/testing/TEST-MATRIX.md` must be fixed without changing the user-specified
gradient color values.

## Bug #3 — contrast (fix this one first)

The accent gradient end colors are light/bright, so WHITE text on them fails
WCAG AA:
- Classic: white on `#FF7A18` = 2.61:1
- Porcelain: white on `#EA7635` = 2.94:1, accent on light bg = 2.65:1,
  secondary `#6E6A63` on sidebar `#ECEAE4` = 4.47:1 (marginal).

Do NOT change the theme color values (they are user-specified). Instead fix at
the rendering layer in `launcher/crates/app/src/theme.rs`:

1. **Gradient/primary button text**: make the button/play_button text color
   contrast-aware. Compute the relative luminance of the gradient END color
   (the lighter end) and choose a dark text color (e.g. near-black derived
   from the theme background, like `#0B0B0D`/`#000000`) when the end color is
   light, else keep the light `text`. Aim for >= 4.5:1 on both gradient ends.
   A small helper `contrast_text_on(accent_end, light_text, dark_text)` using
   WCAG relative luminance is fine.
2. **Selected/active pill & "Active" label**: ensure the selection color's
   text is contrast-aware too (same helper), so the Porcelain "Active" label
   is readable.
3. **Porcelain secondary**: render `text_secondary` with a slight darkening
   fallback when it is on the sidebar/card surface and contrast < 4.5:1 — OR
   bump only the RENDERED secondary (not the stored theme value) for the
   Porcelain preset's light surfaces. Prefer a rendering-side adjustment that
   is theme-agnostic (e.g. if secondary-on-surface contrast < 4.5:1, darken
   secondary until it passes).

## Bug #2 — theme gallery layout

The Appearance theme gallery preview cards previously grew progressively
taller and staggered downward (see `theme-gallery-classic.png`). The responsive
UI work added a `card_grid`/`grid_columns` helper — reuse it for the gallery so
that all preview cards are the SAME size, wrap into a grid (1–5 columns by
width), and the container scrolls vertically. At 1180×760 all 8 presets must be
reachable by scrolling, with uniform card heights.

## Acceptance

- `cargo build -p app` succeeds; `cargo clippy -p app` no errors.
- A unit test asserting `contrast_text_on` returns dark for `#FF7A18` and
  light for `#282A36` (and a couple more).
- No theme color values changed.

## Report

Report per-bug what changed + build/clippy/test result + commit SHA.
Commit: `git add -A && git commit -m "fix(app): theme gallery layout + contrast-aware accent text"`.
