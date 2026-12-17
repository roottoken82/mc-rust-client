# Brief: Live.com auth-code flow (no client ID needed)

You are in worktree branch `feat/live-auth`. Base = current main.

## Goal

Microsoft sign-in must work for personal (consumer) accounts WITHOUT the user
providing an Azure AD client ID. Use the legacy `login.live.com` authorization
code flow with the public Minecraft client ID `<legacy-public-client-id>` (the same
client ID MultiMC/Prism Launcher use). This is legitimate (public, non-secret)
and needs no app registration.

## Current state (read these first)

- `launcher/crates/auth/src/lib.rs` — device-code flow only. `AuthManager::new`
  reads `ROSTY_MS_CLIENT_ID` (errors if unset). `begin_device_code` →
  `poll_once` → `complete_xbox_chain`. The Xbox Live user-auth already uses
  `RpsTicket: "d={access_token}"` (the `d=` prefix), which is exactly the token
  format `login.live.com` returns — so `complete_xbox_chain` and
  `refresh` (Xbox chain) need NO change, only the Microsoft token acquisition
  step changes.
- `launcher/crates/app/src/pages/accounts.rs` — device-code UI (shows
  user_code + verification_uri, poll button).
- `launcher/crates/app/src/state.rs` — `AppCommand::BeginDeviceCode` and the
  auth flow state (`AuthFlowState`, `AuthFlowStatus`).

## Required change

### 1. Auth crate — add live.com auth-code flow

- New `Endpoints` fields (or a second endpoint set): authorize, token.
  - authorize: `https://login.live.com/oauth20_authorize.srf`
  - token: `https://login.live.com/oauth20_token.srf`
  - redirect_uri: `https://login.live.com/oauth20_desktop.srf`
  - scope: `XboxLive.signin offline_access`
  - client_id constant: `<legacy-public-client-id>`
- `pub async fn begin_auth_code(&self) -> Result<String>` returns the full
  authorize URL:
  `https://login.live.com/oauth20_authorize.srf?client_id=<legacy-public-client-id>&response_type=code&redirect_uri=https%3A%2F%2Flogin.live.com%2Foauth20_desktop.srf&scope=XboxLive.signin%20offline_access`
- `pub async fn complete_auth_code(&self, code: &str) -> Result<Account>`:
  POST to the token endpoint (form-encoded) with `client_id`, `code`,
  `grant_type=authorization_code`, `redirect_uri`. Parse
  `MicrosoftTokenResponse` (access_token + refresh_token), then call
  `complete_xbox_chain(...)` and persist.
- `refresh` must refresh via the LIVE token endpoint
  (`login.live.com/oauth20_token.srf`, `grant_type=refresh_token`,
  `refresh_token`, `client_id`, `redirect_uri`) when the account was obtained
  via the live flow, and via the existing AzureAD token endpoint when obtained
  via device code. Add a field on `Account` (or a stored flag, e.g.
  `token_source: "live" | "azure")` to route refresh correctly.
- Keep the existing device-code path working when `ROSTY_MS_CLIENT_ID` IS set
  (do not delete it); when it is NOT set, `new()` must no longer error — it
  defaults to the live flow.

### 2. App — Accounts page

- Replace/augment the device-code UI: "Sign in with Microsoft" →
  `begin_auth_code()` → open the URL in the browser (Linux: `xdg-open`;
  Windows: `cmd /C start "" <url>`; via `open` crate or `std::process::Command`
  with platform cfg). Show a text field "Paste the redirected URL here" and a
  "Continue" button. Extract `code` from the pasted URL (look in query `?code=`
  and fragment `#code=`, URL-decode it) → `complete_auth_code(code)`.
- Add `AppCommand::BeginAuthCode` and `AppCommand::CompleteAuthCode { url }`
  (or reuse the existing flow state with a new status variant). Wire the
  success/error banner as the device-code flow already does.
- Keep the device-code UI branch for when ROSTY_MS_CLIENT_ID is set.

### 3. Unit tests

- Test `parse_code_from_url` handles query, fragment, and percent-encoding.
- Test that `new()` without env var does not error (live default).
- Existing tests must still pass (`cargo test -p auth`, `cargo test -p app`).

## Acceptance

- `cargo build -p app` succeeds; `cargo clippy -p app` and `-p auth` no errors.
- `cargo test -p auth` and `cargo test -p app` green (add the new tests).
- No credentials/tokens logged; the pasted URL is not persisted to disk.

## Report

Report: endpoints used, the refresh routing design, test results, commit SHA.
Commit: `git add -A && git commit -m "feat(auth): live.com auth-code flow with public client id (no Azure registration needed)"`.
