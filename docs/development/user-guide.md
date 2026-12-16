# Vesper — user guide

## First launch

1. Start `vesper` (or `vesper.exe`). The launcher opens in portable mode by
   default; switch to a standard data directory under Settings if you prefer.
2. Open **Accounts** and click **Sign in with Microsoft**. A device code is
   shown; visit the URL, enter the code, and approve. Vesper checks that the
   account owns Minecraft.
3. Open **Profiles** → **New profile**: pick a name, Minecraft version, loader
   (Vanilla / Forge / NeoForge / Fabric / Quilt), memory and Java options.

## Playing

On the **Home** page select the profile and press **Play**. The launcher
resolves the Java runtime, downloads the version's libraries and assets (with
progress in **Downloads**), writes the settings sync file, and starts the game.

- Vanilla profiles start the plain game (no in-game features).
- Loader profiles install the Vesper mod automatically; the mod adds the
  in-game mod menu, HUD and keybindings.

## In-game

- **Right Shift** opens the mod menu (search, categories, enable/disable).
- **O** opens the HUD editor (drag, scale, colors, background, presets).
- Keybindings are configurable in the mod menu; conflicts are highlighted.
- Everything (hotkeys, HUD, features, graphics, theme) auto-saves and syncs
  with the launcher — even if you close the launcher while playing.

## Mods & modpacks

- **Mods**: search Modrinth, install into the active profile.
- **Modpacks**: import a `.mrpack` (path to the archive), review detected
  conflicts, install, then launch the modpack profile.

## Profiles

Each profile is isolated (own game directory, mods, worlds, settings).
Create, edit, duplicate, import/export, and delete (locked profiles must be
unlocked first). Switching versions carries over compatible keybindings and
HUD layout via the sync file.

## Notes

- Tokens are stored encrypted in the data directory (machine key, or an
  optional passphrase for portable mode).
- The launcher downloads Minecraft files only from Mojang endpoints at runtime
  and never redistributes them.
