# Microsoft app registration & MCE review

Rosty Client uses the official Microsoft OAuth **Authorization Code + PKCE**
flow with the operator's own Azure AD application registration. No public or
third-party client id is bundled.

## 1. Register the app (Azure)

1. Go to <https://portal.azure.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade>
   → **New registration**.
2. Name: `Rosty Client`.
3. Supported account types: **Personal Microsoft accounts only** (so
   `login.microsoftonline.com/consumers` is used).
4. Redirect URI: **Web** → `http://localhost:<port>/` (the loopback port the
   launcher listens on; see `auth/src/lib.rs`). You may add several ports.
5. Register, then note the **Application (client) ID** — supply it to the
   launcher via the `ROSTY_MS_CLIENT_ID` environment variable (or the operator
   config). It is a public identifier, not a secret.

## 2. API permissions

Under **API permissions**, add a delegated permission:
- `XboxLive.signin` (Xbox Live service).

`offline_access` is requested in the scope so the launcher can refresh tokens.

## 3. Minecraft API access review (MCE)

Minecraft account/profile/skin endpoints require approval of your app id:

- Submit the application id for review at <https://aka.ms/mce-reviewappid>.
- The review is normally only granted to vetted clients; a personal third-party
  launcher may not be approved. This is a Microsoft/Mojang decision, not a code
  issue. Until approval, the launcher shows an explicit message with these
  steps instead of failing silently.

## 4. Supply the id

```bash
ROSTY_MS_CLIENT_ID="<your-application-client-id>" ./launcher/target/release/rosty
```

The id is a public value (safe to commit as config, but it is kept out of the
repo by convention). Client secrets are never used for a public-client PKCE
flow.
