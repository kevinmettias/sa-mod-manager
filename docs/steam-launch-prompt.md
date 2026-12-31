# Steam launch prompt

The manager can wrap the Steam launch of every supported game it discovers. The
game still launches from the Steam library, but a small shim asks first:

1. **Play with <active profile>** — runs `launch-active`, which dispatches to the
   active profile's deployment mode:
   - environment: managed isolated environment launch;
   - native: `prepare-run --launch` with the journaled rollback;
   - VFS: the configured VFS provider.
2. **Play with the map beside the game** — the same, and opens the manager's
   window on the map. The window stays open while you play.
3. **Play with the map on your phone** — the same, and starts only
   `sa-mod-manager phone --game <folder>` in a console window of its own, outside
   Steam's process count. Nothing of the manager's window is on the desktop; the
   console shows the address and QR code of the phone page and closes when the
   launcher ends.
4. **Open the mod manager** — opens `sa-mod-manager ui` at that game root. Play in
   that window starts the game, and the window stays open beside it.
5. **Play without mods** — starts Steam's exact original command for the game.
6. **Play without mods, with the map** — the same, and opens the manager's window
   on the map beside it. It works without an active profile and is meant for GTA V
   and other games played as installed.
7. **Play without mods, map on your phone** — the same, and starts only the phone
   map in a console window, with nothing else of the manager on the desktop.

The same choices are available to the shim's `--choice` option: `no-mods`,
`no-mods-with-map`, `no-mods-with-phone`, `manager`, `last-profile`,
`last-profile-with-map` and `last-profile-with-phone` (with `last`, `vanilla` and
`last-with-*` as shorter spellings).

Enter plays the active profile, the arrow keys lead to the other choices, and Esc
closes the prompt without launching. Below the picture stands the profile, with how
many of its mods are on and when the game was played last. A click on it lists the
other profiles; the one that is picked becomes the active one when the game is
played with it, and not before.

The picture and the name of the game are the ones that Steam's library shows. They are
read from Steam's folder on this PC each time (`--game <folder>` says which game it
is) and are not copied. A game without them is shown with its name.

The shim is a separate `sa-mod-manager-shim.exe` with a Windows GUI subsystem, so
no console flashes. The prompt and any error report are drawn by the manager
itself (`sa-mod-manager launch-dialog choose|error`) in the manager window's
light or dark palette, centered and kept above Steam and the game. When the
manager cannot show them (missing executable, no GPU device), the shim falls
back to its built-in Windows dialog and message box. Steam's Stop button ends
the shim, and the game ends with it: a game started with no mods runs in a
kill-on-close Job Object, and a managed launch watches the shim (the shim passes
its process id in `SA_MOD_MANAGER_STOP_WITH_PID`) and ends the game itself once
the shim has gone. The manager is left out of the job so that it outlives the
shim and takes the run back out of the game folder.

## The window beside the game

Steam takes every program that the prompt starts for the game, and everything
those start. A manager window that stayed open would leave the game "running" in
Steam after it has closed. So the prompt has Windows start the window as a child
of the desktop, outside of what Steam follows, and gives it its own process id
(`ui --steam-prompt --opened-by <pid>`, with `--map` for the map).

Play in that window makes the chosen profile active and signals the prompt, which
waits for either Play or the window to close. The prompt then starts the game as
"Play" does, so Steam's session and its Stop button belong to the game alone.
While the game runs, the window says so, does not offer Play again, and its map
and checklist follow each save. After the game the prompt has ended; Play in a
window that is still open asks Steam to start the game, and the prompt appears
again. Another game that is chosen in that window starts from the window itself.

When the window cannot be started outside of Steam, it opens as a child of the
prompt, and closes for Play as it did before.

The window opened on the map (`--map`) stays above the game when it is made the
small window (`Ctrl+B`). A game that runs fullscreen exclusive covers it; let the
game run in a window or borderless fullscreen, or put the small window on a second
screen. The phone choices need no window at all: they only run the headless phone
map, which follows saves and, for GTA San Andreas and Saints Row 2, the player's
live position. GTA V has no live position (its anti-cheat program is left alone),
so its map and phone show where the last save was and the progress of that save.

## Errors and logs

A failed launch opens the manager's error window: the full message in a box
whose text can be selected and copied (mouse or Ctrl+C), **Copy all** (the
title, message, game, time and log folder as one block), **Open log folder**
and **Close**.

Every failure is also written down, whichever game folder it was for:

| File | What it holds |
|---|---|
| `%APPDATA%\sa-mod-manager\logs\errors.log` | Every manager command that failed (with its command line, passwords hidden), every panic, and every save session recovered automatically. |
| `%APPDATA%\sa-mod-manager\logs\shim.log` | Each Steam launch: the choice made, the processes started, their exit codes and the full text of any error shown. |
| `<game>\.sa-mod-manager\logs\sa-mod-manager.log` | The per-game diagnostic log. |
| `<game>\.sa-mod-manager\logs\crashes\crash-<time>-<program>-<pid>.txt` | The report of a game that crashed during a launch from Steam (or the window's Play): the exception, the module and offset it happened at and the memory it touched, read from the dump Windows wrote (from Windows' Application log when there is none); how long the game ran; who had the screen while it ran (each time the game lost or took back the foreground, or was minimized or restored, and which program took it); and the last 200 lines of each log the game's package names that the run wrote. The error the launch shows ends with its first line and the report's path. The newest twenty are kept. `crash-report` writes one for a crash after the fact. |
| `%LOCALAPPDATA%\sa-mod-manager\crash-dumps\<program>.<pid>.dmp` | The memory dump of a crashed game. Windows writes a small one into `%LOCALAPPDATA%\CrashDumps`, which every program shares and which keeps ten, so other programs' crashes push a game's out; the report moves the game's dump here. After `crash-dumps enable` (one administrator prompt) Windows writes the game's whole memory straight here, keeping three: what is needed to read the game's state at the crash, a cutscene's or a script's. `crash-dumps disable` undoes it. |
| `<game>\.sa-mod-manager\logs\hang-<program>-<pid>-<time>.dmp` | A memory dump of a game that stopped responding: a launch from Steam checks the game's windows every 5 seconds, as Task Manager does for "Not Responding", and dumps a game that has not answered for 10 seconds, once per game process; one still frozen at 60 seconds is ended, so a game frozen in fullscreen gives the screen back (Task Manager and every other window stay behind it), and the launch cleans up keeping the last save. The newest three dumps are kept. A frozen game otherwise leaves no record. |

Each file rolls over to `<name>.1` past its size limit. `SA_MOD_MANAGER_LOG_DIR`
moves the shared folder; the test harness points it at a fixture so test runs
never write into these files.

## After the game closes

A managed launch ends its save session once the game has closed. A launcher
such as `PlayGTAIV.exe` hands the game to another process and exits, and Steam
restarts a game started outside it, so a program that exits soon after starting
is given up to 45 seconds for the game it handed off to. A program that plays
the game itself (`SR2_pc.exe`, `gta_sa.exe`, the Saints Row: The Third
programs) only hands off when Steam restarts it, within seconds, so after 15
seconds of play it is the session and the run ends as soon as it closes. GTA IV
and GTA V programs keep the 90-second window: the Rockstar launcher signs in
before the game appears. While a Rockstar Games Launcher started by the launch
is still open (signing in, updating, or waiting on a dialog such as a
cloud-save conflict), the wait goes on for up to 15 minutes, so the session is
not ended and the saves put back under the launcher. One left open in the tray
by an earlier game does not hold the launch. A game process seen only briefly
(the launcher starting the game, which restarts itself) is part of the
hand-off, not the play session, so it does not end the wait either. The wait
is logged in the game's own log.

If the launch is stopped while it is still ending the session (Steam's Stop,
the prompt killed), the next managed launch recovers that session
automatically before it starts: see
[Save sets and managed save sessions](save-sets.md).

If the manager itself is ended before it cleans up (it is killed, or the
machine goes down), the run stays in the game folder. The next launch, a
native or VFS launch from Steam, the command line or the manager window, or
the no-mods choice, rolls it back before the game starts, newest run first;
it refuses while the game is running from the folder.

Steam counts the minutes the prompt or the manager's window is open as play,
because it started them for the game. When a start ends without a managed
launch (only the window, no mods, or a closed prompt), the prompt runs
`steam history` for the game and does not wait for it: the manager then notes
what ran, from Steam's own log of processes and from `shim.log`, and leaves
the time without a game out of the days and the times at the game.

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

The **Games** page has the same: it says for how many of your games from Steam the
choice is on, and **Turn on for all Steam games** and **Turn off** change it. A game that
has launch options of your own is passed over there and named, while the command stops at
it unless it is told to `--replace` them.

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
  previous native run is still applied, the prompt says so, and the no-mods
  choice runs `recover` to take it out first; if that fails (the game is
  running, a rollback fails) it reports why and starts nothing.
- The no-mods choice backs the saves up first, as a launch with mods does, unless nothing was
  saved since the last backup. The game starts without one too; `shim.log` then says why.
- This does not modify game executables, DLLs, or base files. Steam
  verification and game updates cannot remove the hook.
