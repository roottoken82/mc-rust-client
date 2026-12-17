# Brief: Code & Clippy cleanup (feat/cleanup)

You are in worktree branch `feat/cleanup` (base = current main). Pull latest
first (`git pull --ff-only origin main`).

## Goal

Production-grade hygiene across the Rust workspace. NO functional changes, NO
data/schema changes. Preserve all behavior.

## Tasks (launcher/)

1. `cargo clippy --workspace --all-targets` — fix every warning (unused imports,
   needless clones, too_many_arguments, large enum variants, etc.). Prefer
   minimal, safe fixes. `cargo clippy --workspace --all-targets` must end with
   ZERO warnings.
2. `cargo build --workspace 2>&1` — fix any `warning: unused ...` compiler
   warnings.
3. Dead code: remove functions/types/fields that are truly unused (verify via
   `cargo check` and `lsp`/`grep` for references across the workspace before
   deleting). Do NOT remove public API used by the app or tests.
4. Duplicated code: dedupe obvious copy-paste (e.g. repeated WCAG color math,
   repeated path-validation helpers) into one shared location.
5. Error handling: keep the established `thiserror` + `Result<T, E = ...>`
   pattern; do not introduce anyhow. Remove any `unwrap()`/`expect()` in
   non-test code that can fail on user input (replace with proper `Result`).
6. Keep all 82+ tests passing; add no new features.

## Acceptance

- `cargo fmt --all -- --check` clean.
- `cargo clippy --workspace --all-targets` ZERO warnings.
- `cargo test --workspace` all green.
- No behavior change.

## Report

Report: warning count before→after, dead code removed (names), files touched,
test result, commit SHA.
Commit: `git add -A && git commit -m "chore: clippy + dead-code cleanup"`.
