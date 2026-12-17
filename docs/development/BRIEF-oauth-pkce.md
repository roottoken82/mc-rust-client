# Brief: OAuth Authorization Code + PKCE and auto-login (feat/oauth-pkce)

You are in worktree branch `feat/oauth-pkce` (base = current main). Pull latest
first.

## Goal

Replace the legacy `login.live.com` flow (public client id `<legacy-public-client-id>`)
with a proper Microsoft **Authorization Code + PKCE** flow using the operator's
OWN Azure AD app registration. Add **auto-login** (session restore + silent
refresh). Do NOT use any foreign/public client id.

## Current state (read first)

- `launcher/crates/auth/src/lib.rs`: has a device-code flow (Azure AD, env
  `ROSTY_MS_CLIENT_ID`), a legacy live.com auth-code flow (public id
  `LIVE_CLIENT_ID = "<legacy-public-client-id>"`), encrypted at-rest token storage
  (`FileTokenStore`, AES-256-GCM), `refresh()` routed by token source, and a
  complete `complete_xbox_chain` (Xbox Live → XSTS → Minecraft login →
  entitlements → profile). Keep the storage + xbox chain + entitlements logic.
- `launcher/crates/app/src/pages/accounts.rs` + `state.rs`: auth UI via
  `AppCommand::BeginAuthCode` / `CompleteAuthCode { url }` and `AuthFlowState`.

## Required changes

### 1. Auth crate — PKCE (authorization code + S256)

- Constants: `AZURE_AUTHORIZE = https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize`,
  `AZURE_TOKEN = https://login.microsoftonline.com/consumers/oauth2/v2.0/token`,
  scope `XboxLive.signin offline_access`.
- Client id: ONLY from `ROSTY_MS_CLIENT_ID` (required). If unset,
  `begin_auth_code` returns a clear error instructing the operator to register
  an app and complete MCE review (see `docs/development/MCE-REVIEW.md`).
- `begin_auth_code()`: generate `code_verifier` (random 64 bytes, base64url),
  `code_challenge = base64url(sha256(verifier))`. Return the authorize URL with
  `client_id, response_type=code, redirect_uri=<loopback>, scope, code_challenge,
  code_challenge_method=S256, response_mode=query`. Redirect URI: a loopback
  `http://localhost:<port>/` (a fixed, well-known port) that the app registers.
  Store the verifier (volatile, in the auth flow state, never persisted).
- Implement a tiny loopback HTTP listener (tokio `TcpListener` on 127.0.0.1:port)
  to capture the `?code=...` after the browser redirect, as the PRIMARY capture
  path; keep the manual "paste the redirect URL" as fallback. Both go through
  the same `complete_auth_code(code, verifier)`.
- `complete_auth_code(code, verifier)`: POST the token endpoint with
  `client_id, code, grant_type=authorization_code, redirect_uri, code_verifier`.
  Parse `access_token` + `refresh_token`, then `complete_xbox_chain`, persist
  the account with `token_source = Azure`.
- Remove the legacy live.com flow (`LIVE_CLIENT_ID`, live_authorize/live_token,
  `TokenSource::Live`) — replace with the single Azure PKCE path. Migrate any
  stored Live-source account by marking it for re-login (do not crash).

### 2. Auth crate — auto-login

- `pub async fn restore_session(&self) -> Result<Option<Account>>`:
  load the store; if a signed-in account exists: if the Minecraft access token
  is still valid (check `mc_expires_at`), return it immediately; else silently
  `refresh()`; on refresh failure return `None` (re-login required). Never
  block startup on network — a best-effort refresh with a short timeout.
- Ensure `refresh()` also refreshes the Minecraft session (it should already);
  keep the account's username + skin cached so the UI can show them offline.
- `logout()`: securely wipe the stored account (already via FileTokenStore) and
  clear in-memory state; verify the store actually removes the file.

### 3. App — UI + auto-login wiring

- On startup, call `restore_session()`; if it returns an account, set it active
  and load the profile/skin WITHOUT showing a login prompt.
- Login UI: show progress states (opening browser / waiting for redirect /
  exchanging code / completing Xbox+MC), a Cancel button, Retry on failure, and
  human-readable errors that map `AuthError` variants to messages. On missing
  client id, show the MCE-review steps inline (from the doc).
- `CompleteAuthCode` now takes `{ code, verifier }` (or the verifier is kept in
  the flow state); adjust the command + flow state accordingly.
- Keep the grey/Steve 3D model as the logged-out home display (already present).

### 4. Tests

- Unit test PKCE: verifier charset/length, `code_challenge` = base64url(sha256)
  (use a known vector), authorize URL contains the right params.
- Unit test `restore_session` with a store containing a valid vs expired token
  (mock via a fake TokenStore or injected clock).
- Existing tests must pass; keep `cargo test -p auth -p app` green.

## Acceptance

- `cargo build -p app` + `cargo test -p auth -p app` green; `cargo clippy` no new
  warnings. No public/foreign client id remains (grep for `<legacy-public-client-id>`
  must be gone). No tokens in logs.

## Report

Report: PKCE + loopback implementation, auto-login behavior, error mapping,
test results, commit SHA. Be explicit that a real end-to-end login still needs
the operator's client id + MCE approval.
Commit: `git add -A && git commit -m "feat(auth): OAuth authorization-code + PKCE and auto-login"`.
