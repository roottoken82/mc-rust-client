# Brief: Cross-platform bootstrap build scripts (feat/build-scripts)

You are in worktree branch `feat/build-scripts`. `git pull --ff-only origin main` first.

## Goal

Create two fully working, idempotent build scripts at the REPO ROOT:
`compile.sh` (Linux) and `compile.ps1` (Windows). They must bootstrap a fresh
machine (no Rust, no Cargo, possibly no JDK) and produce a complete release
build of Rosty Client into `dist/`.

## Project facts (verified)

- Rust workspace at `launcher/` (edition 2024, no pinned toolchain file → use
  stable). Binary name: `rosty` (from `launcher/crates/app/Cargo.toml`).
- Java mods at `minecraft-mod/`, Gradle wrapper `gradlew` + `gradlew.bat`
  present, JDK 21 required (toolchain in `minecraft-mod/build.gradle`). Build
  targets: `:fabric:build :forge:build :neoforge:build`.
- Linux native build deps (for eframe): libxkbcommon-dev libwayland-dev
  libx11-dev libxrandr-dev libxi-dev libxcursor-dev libgl1-mesa-dev
  libasound2-dev (Debian/Ubuntu names; map to dnf/pacman equivalents).
- `rosty-theme-pack/` does NOT exist — there are no external theme assets to
  copy; do not reference it as a copy source. (Mention "no external assets"
  in output only if relevant.)
- No secrets in the repo. Do not add any.

## Common behavior (both scripts)

1. Print a header, then check OS + CPU architecture; refuse unsupported
   OS/arch with a clear message and exit code 2.
2. Detect an existing working rustup/cargo. If `cargo --version` works and
   builds, REUSE it — never reinstall.
3. If Rust/cargo is missing, install via the OFFICIAL rustup script
   (https://sh.rustup.rs / https://win.rustup.rs) into the user's default
   `~/.cargo` (Linux: no root/sudo needed) and update PATH for the current
   process so the build works WITHOUT a terminal restart. Verify the downloaded
   installer comes from the official host; do not pin a checksum you cannot
   verify — instead use HTTPS + a size/non-empty sanity check and state that.
4. Build order: (a) Rust launcher `cargo build --release` in `launcher/`,
   (b) Java mods via the Gradle wrapper (check for JDK 21 first; if missing,
   print the install hint and exit 3 without silently skipping).
5. Collect artifacts into `dist/` (create if missing): the launcher binary
   (`rosty.exe` / `rosty`) + the built mod jars from
   `minecraft-mod/{fabric,forge,neoforge}/build/libs/*.jar`. Use
   platform-specific subfolder naming under `dist/` if helpful, but keep the
   launcher at a predictable path.
6. Print the ABSOLUTE path to the finished launcher binary at the end.
7. Exit codes: 0 success, 1 build/test failure, 2 unsupported env/missing
   required tool with no auto-fix, 3 missing optional prereq (JDK, linker,
   native libs) with instructions, 4 network failure.
8. Idempotent: a second run must not reinstall Rust or re-download toolchains;
   `cargo build`/`gradlew` are naturally incremental.

## Options

- Default: release build (no tests).
- `--debug` / `-Debug`: `cargo build` (no `--release`) + gradle debug jars.
- `--test` / `-Test`: run `cargo test --workspace` (and Java `:common:test`)
  BEFORE the build; fail with exit 1 on any test failure.
- `--help` / `-Help`: usage text, exit 0.
- Linux: standard CLI flags (`./compile.sh --debug --test`, `--help`).
- Windows: PowerShell parameters (`.\compile.ps1 -Debug -Test`,
  `-Help`), named params, PowerShell 5.1-compatible syntax (no `??`, no
  `&&`, no `2>&1` in PS5.1-incompatible positions).

## Windows specifics (compile.ps1)

- Support PowerShell 5.1 AND 7 (avoid 7-only syntax).
- Detect MSVC: check for `cl.exe` (VS Build Tools) and the Windows SDK
  (`Windows Kits`). If present, build MSVC by default. If absent, fall back to
  the GNU toolchain via `rustup target add x86_64-pc-windows-gnu` (auto).
  If neither a working linker nor GNU is available, print a clear explanation
  (VS Build Tools download URL, the required "Desktop development with C++"
  workload) and exit 2.
- Do NOT require admin when all prerequisites are present. Only mention admin
  when auto-installing prereqs is needed.
- Handle paths with spaces and Unicode (quote everything).

## Linux specifics (compile.sh)

- `#!/usr/bin/env bash`, `set -euo pipefail`, and make it executable
  (`chmod +x compile.sh`).
- Detect distro (Debian/Ubuntu, Fedora, Arch) and the matching package manager
  (apt/dnf/pacman). Check gcc/clang, linker (`ld`), pkg-config, and the native
  libs listed above. If missing, PRINT the exact command and ASK for consent
  before running anything with sudo. Never sudo automatically.
- Install Rust as the user (no root) via rustup.

## Acceptance

- `bash -n compile.sh` passes; `pwsh`/manual review of the ps1 syntax (no
  `pwsh` on this box — state that honestly).
- `./compile.sh --help` and the ps1 `-Help` parse and print usage (can verify
  bash side; ps1 statically).
- Report: what each script does (one line per section), option handling,
  exit-code mapping, what you verified vs could not (no Windows host here),
  commit SHA.
- Do NOT modify CI workflows or README (integration owner handles those).

Commit: `git add -A && git commit -m "build: compile.sh + compile.ps1 bootstrap build scripts (Rust + Java mods -> dist/)"`.
