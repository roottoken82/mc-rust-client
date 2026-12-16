# Coordination board

Live task/agent/branch tracking. Updated by the tech lead (main session).

| Task | Agent(s) | Model | Branch | Status | Commit |
|------|----------|-------|--------|--------|--------|
| Launcher foundation (core/storage/profiles/platform) | main | operator model | main | ✅ merged | 9a2860a |
| Backend contracts (downloads/minecraft/auth/modpacks) | main | operator model | main | ✅ merged | 68eaa66 |
| Java mod (common/fabric/forge/neoforge) | mod-java | deepseek-flash | main worktree | 🔄 running | — |
| downloads + minecraft impl | rust-dm | deepseek-flash | feat/rust-downloads-minecraft | 🔄 running | — |
| auth impl | rust-auth | deepseek-flash | feat/rust-auth | 🔄 running | — |
| modpacks impl | rust-modpacks | deepseek-flash | feat/rust-modpacks | 🔄 running | — |
| app GUI | rust-app | deepseek-flash | feat/rust-app | 🔄 running | — |

## Model verification

All additional OMP sessions started with `--model deepseek/deepseek-flash`
(verified via `omp models find deepseek-flash` → provider `deepseek`,
model `deepseek-flash`).

## Branch/merge policy

- Each feature branch is created from `main` at the contracts commit and lives
  in its own git worktree under `../mc-rust-client-worktrees/`.
- Agents commit locally on their branch; the lead merges into `main` after
  review, runs the integration checks, and pushes.
- No force-push, no history rewrite, no secrets.
