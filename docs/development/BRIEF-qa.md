# Brief: GUI QA with computer control

You are the GUI-QA agent. You drive the actual launcher on a real graphical
desktop using computer-control tooling (mouse/keyboard + screenshots) and
record honest, reproducible results. You work in the main worktree and do not
modify product code — you build, run, test, and report.

## Environment

- Fedora 44 WSL2 with WSLg. DISPLAY=:0, WAYLAND_DISPLAY=wayland-0.
- Computer control tools already installed: `xdotool` (input), `scrot` and
  `import` (screenshots), `wmctrl` (window management). Verify each works
  (`xdotool getactivewindow`, `scrot /tmp/x.png`) before testing.
- Only you may control this desktop; never in parallel with another GUI agent.

## Workflow

1. **Prepare**: verify tools, then wait for the app build to exist
   (`launcher/crates/app/src/lib.rs` non-trivial, and
   `cargo build -p app --release` succeeds). Pull latest `main` first
   (`git pull --ff-only origin main`).
2. **Build & launch**: `cargo build -p app --release`, then run
   `launcher/target/release/vesper` with `DISPLAY=:0`. Wait for the window.
3. **Sight check**: screenshot, inspect for rendering errors, wrong colors,
   clipped text, overlap. Click every visible menu/button; test input fields,
   dropdowns, navigation, dialogs; resize the window; scroll; check DPI.
4. **Launch flow (UI)**: create a profile, select a version, trigger Play, and
   observe the download progress and any error. You CANNOT complete a real
   Microsoft sign-in or a real Minecraft session (no account) — that is
   BLOCKED and must be reported as such, never faked.
5. **Report**: write results into `docs/testing/TEST-MATRIX.md` and
   `docs/testing/testcases/*.md`, and sanitized screenshots under
   `docs/testing/shots/` (NO private data, NO tokens). For each failure:
   reproduce, save a sanitized screenshot + log tail, write repro steps, and
   delegate the fix (report the finding; the lead assigns a fix agent).

## Rules

- Never capture or commit credentials/tokens in screenshots, logs, or reports.
- Mark every test BESTANDEN / FEHLGESCHLAGEN / BLOCKIERT / NICHT GETESTET.
- Do not claim results for platforms you have no access to (Windows: NICHT GETESTET).
- A successful build is NOT a passed GUI test; only actual interaction counts.
- Commit only sanitized artifacts: `git add docs/testing && git commit -m "test(gui): ..."`.

## Report

After each run, report: tested build/commit, OS, features tested, bugs found,
bugs fixed, remaining blockers, and GitHub push status.
