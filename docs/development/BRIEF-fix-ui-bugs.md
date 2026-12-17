# Brief: Fix UI bugs #4 and #5 (fix/ui-bugs)

Base = current main. Fix the two QA bugs from docs/testing/TEST-MATRIX.md.

## Bug #4 — Skins page clips at small width

launcher/crates/app/src/pages/skins.rs:43 uses unconditional `ui.columns(2)`.
At 900×600 the right column overflows the window edge (Import button, "Apply to
account", "Local skin library" path cut off; no horizontal scroll). Fix: use the
existing responsive helpers (crate::ui::{is_narrow, responsive_two_columns} or a
breakpoint) so the skins page becomes single-column below a width threshold and
wraps/reflows cleanly. Verify at 900×600, 1180×760, 1400×900.

## Bug #5 — "Sign in with Microsoft" button missing when unconfigured

When ROSTY_MS_CLIENT_ID is unset, accounts.rs omits the "Sign in with Microsoft"
button and shows the Azure/MCE instructions directly. Requirement: the button
must ALWAYS be present (discreet). When unconfigured, clicking it shows the
configuration/MCE instructions (or an error banner) instead of silently
swallowing the action. Keep the instructions visible (as a callout) while the
button remains clickable.

## Acceptance

- cargo build -p app + cargo test -p app green.
- Skins page reflows at 900×600 without horizontal clipping.
- "Sign in with Microsoft" button always visible; clicking unconfigured shows the
  MCE instructions.

## Report
Report changed files, approach, test result, commit SHA.
Commit: git add -A && git commit -m "fix(app): skins page responsive reflow + always-visible sign-in button"
