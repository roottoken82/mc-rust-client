# AGENTS.md — Vesper Client

Rules and responsibilities for every agent/session working in this repository.

## Project

Vesper is a fully independent Minecraft Java Edition client: a Rust launcher plus
Java mods (Forge/NeoForge/Fabric) that integrate an in-game mod menu, HUD, and
persistent keybindings. The game itself remains the original Mojang Minecraft.

## Hard rules

1. Never commit secrets, API keys, tokens, or credentials. Use env vars / OS
   keychain / encrypted storage. Redact sensitive data from logs.
2. No cheats, no bypassing authentication, no circumventing server anti-cheat.
3. No foreign assets, trademarks, or proprietary Mojang/loader redistributions.
   Download Minecraft files only from authorized Mojang endpoints at runtime.
4. Never write a placeholder and call it done. No fake data, no empty buttons,
   no unimplemented core paths, no `todo!()` in shipped code paths.
5. Rust: keep crates modular with clear boundaries (GUI / domain / storage /
   network / minecraft-integration). Every public function gets a unit test
   where behavior is non-trivial.
6. Java: shared logic lives in `minecraft-mod/common`; loaders are thin adapters.
7. Before parallel work, agree on interfaces. The cross-language contract is
   `launcher/crates/core/src/sync.rs` and the mirrored constants in
   `minecraft-mod/common`. Changing the sync schema bumps `SCHEMA_VERSION` in
   both places and adds a migration.

## Layout

```
launcher/crates/{app,core,auth,downloads,minecraft,modpacks,profiles,storage,platform}
minecraft-mod/{common,fabric,forge,neoforge}
docs/{architecture,compatibility,development}
tests/  scripts/  .github/workflows/
```

## Model policy

- Main session: the operator's chosen model.
- All additional OMP sessions: `deepseek/deepseek-flash` (verify with
  `omp models find deepseek-flash`; do not silently switch models).

## Responsibilities (teams)

- **Architecture / tech lead** — owns `docs/architecture`, crate boundaries,
  the sync contract, integration, and final review.
- **Launcher backend** — `core`, `storage`, `profiles`, `minecraft`,
  `downloads`, `modpacks`, `platform`, `auth`.
- **GUI / design system** — `app`, egui, theming, pages.
- **Java mods** — `minecraft-mod/*`.
- **QA** — tests, CI, review of other teams' code.

## Workflow

- One integration owner per file. Open work in a dedicated branch or worktree.
- Run `cargo check --workspace` before marking Rust work done; run the crate's
  tests for behavior changes.
- Report honestly what is tested vs. untested (needs a real account / GPU).
- Keep open tasks and known issues in `docs/development/STATUS.md`.
