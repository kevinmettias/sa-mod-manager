# Steam launch prompt

The manager can wrap the Steam launch of every supported game it discovers. The
game still launches from the Steam library, but a small shim asks first:

1. **No mods** — starts Steam's exact original command for the game.
2. **Open manager** — opens `sa-mod-manager ui` at that game root.
3. **Last profile** — runs `launch-active`, which dispatches to the active
   profile's deployment mode:
   - environment: managed isolated environment launch;
   - native: `prepare-run --launch` with the journaled rollback;
   - VFS: the configured VFS provider.

The shim is a separate `sa-mod-manager-shim.exe` with a Windows GUI subsystem and
a native dialog, so no console flashes. It holds a kill-on-close Job Object
around the child, so Steam's Stop button terminates the game as well.

## Install

Close Steam completely. Steam keeps `localconfig.vdf` in memory and rewrites it
on exit; the manager refuses to write while `steam.exe` is running.

```powershell
sa-mod-manager steam intercept status
sa-mod-manager steam intercept install --yes
```

`install` discovers every supported install through Steam's libraries and the
game adapters, so future supported games need no new hard-coded app id. It writes
the `LaunchOptions` value under
`UserLocalConfigStore/Software/Valve/Steam/apps/<app-id>`, backing up
`localconfig.vdf` to `%APPDATA%\sa-mod-manager\steam-backups` and recording the
previous values in `%APPDATA%\sa-mod-manager\steam-launch-options.json`.

The same actions are on the **Game** tab: **Install for all Steam games**,
**Check status**, and **Remove**.

## Remove

Close Steam, then:

```powershell
sa-mod-manager steam intercept remove --yes
```

A key that did not exist before installation is removed rather than left as an
empty string, so the file returns to its original bytes when the manager wrote
it from a clean state.

## Notes

- Launch options are per Steam account and per machine. Run the install for each
  account that should see the prompt.
- If the manager or shim moves, run `steam intercept status`; it reports the
  stored path. Re-run `install --yes --replace` to point at the new location.
- The no-mods choice uses Steam's original command, so it follows whatever Steam
  would have launched (for example `GTAIV/PlayGTAIV.exe` for GTA IV). If a
  previous native run is still journaled, the prompt warns that the game folder
  is not vanilla.
- This does not modify game executables, DLLs, or base files. Steam
  verification and game updates cannot remove the hook.
