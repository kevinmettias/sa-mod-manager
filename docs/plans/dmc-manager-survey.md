# Fluffy Manager 5000 survey (DMC5 and other Capcom games)

Read-only survey of the manager the owner already uses at
`F:\SteamLibrary\steamapps\common\Devil May Cry 5\Mod Manager`
(`Modmanager.exe`, Fluffy Manager 5000). Purpose: find integration points and
generic features worth adopting, per E6.

## What it is

A multi-game Capcom mod manager, trainer and jukebox (readme: "designed to be
used for various Capcom games"; DMC5 is configured as `modman_default_game:
dmc5`). No CLI; GUI only. State and configuration:

| Path | Contents |
|---|---|
| `Data/config.cfg` | key: value settings (window, trainer, mod-list options, `modman_default_game`, per-game install dirs, code-address toggles) |
| `Data/GameInfo.bin` | custom-game definitions (up to 10), mod directory, executable, Steam ID/directory |
| `Games/<GAME>/Mods/` | mod packages as **archives** (`*.rar`, `*.zip`) — 23 in DMC5 here, including RE Framework and a trainer |
| `Games/<GAME>/installed.ini` | install state (see below) |
| `Games/<GAME>/Backup/` | original files replaced by installs, plus a game-exe cache |
| `Games/<GAME>/{ModInfo,ModPackages,Exe}Cache.bin` | caches |
| `change-log.txt`, `readme.txt` | docs (readme documents the mod author contract) |

## Mod author contract

- Package layout `[nameofmod]\[modfiles]`; the manager extracts into the game
  root, relative paths preserved (`natives\x64\...` for DMC5).
- Optional `modinfo.ini` beside the files:
  `name`, `description`, `author`, `version`, `screenshot` (or a
  `screenshot.png|jpg` filename convention).
- Readme documents `key: value`, but real packages use **`key=value`** — the
  shipped sample mod (`Style Switch Text Short/modinfo.ini`) is
  `name=…`/`screenshot=…`/`author=…`. Our parser now accepts either separator
  (first `:` or `=`), and reads a real DMC5 package's metadata as
  `fluffy-modinfo`.

## Install state (`installed.ini`)

Per installed mod: a `[Section]` with `ModID_v1`/`ShortModID_v1` (64-bit
numeric ids), `ModName`, `installtype` (`invalidate` seen; likely also
`replace`), then one `file=<game-relative path>` line per installed file.
Some names end in a numeric suffix (`….efx.1769672`, `….uvs.7`); checked
against the game install and the source archives: the suffix is **part of the
mod's file name** (RE Engine mod files are named that way and Fluffy copies
them verbatim), not manager-added metadata. `foreign state <installed.ini>`
now lists the mods, install types and file counts read-only.
Backups keep the original file so uninstall restores it; the readme explains
that a game patch while mods are installed breaks this model (delete
`installed.ini` and verify game files).

## Features and how they map to our manager

| Fluffy feature | Our equivalent | Gap / candidate |
|---|---|---|
| Archive install from `Games/<GAME>/Mods` | import + library + plan | We extract into a managed library; an importer that scans `Games/*/Mods` and imports them as a batch would make Fluffy libraries first-class (E6 candidate) |
| Per-mod metadata (`modinfo.ini`) | `package_metadata` (fabric/forge/bethesda/mcmeta) | **Done**: `fluffy-modinfo` format reads name/version from `key=value` or `key: value` |
| Backup on install; restore on uninstall | journals + backup store + cleanup-run | Equivalent and stronger (atomic journals, hashes); no action |
| Screenshot preview in the list | mod details window | **Done**: `modinfo.ini` `screenshot` is recorded in package metadata and the Roots tab offers "Open screenshot" (system viewer) |
| Category mod list view | mod categories | Equivalent |
| Custom games (game info slots) | adapters + instance registry + `games --register` | Our registration requires an adapter; not every Capcom game would work without one (E7 territory) |
| Trainer/jukebox | not in scope for a package manager | None |

## Integration decisions

- We cannot drive the GUI; the honest integration points are (a) reading its
  packages and metadata, and (b) reading its `installed.ini` as a foreign
  install state. Both are implemented read-only: `modinfo.ini` metadata,
  `foreign scan` over `Games/<GAME>/Mods`, `foreign state` for installed mods,
  and `foreign diff` against one of our profiles' plan targets.
- Anything we build from this belongs in generic layers: package metadata
  parsers (done), a foreign-manager archive scan (library import, not a game
  adapter), and UI screenshot preview (any game).

## Open questions

1. ~~`installed.ini`'s per-file numeric suffix~~ **Answered**: it is part of
   the mod file's name; `installed.ini` lists verbatim game-relative paths, so
   a foreign install state can be compared with our plan once an adapter for
   the game exists.
2. `installtype` values beyond `invalidate`.
3. Whether other Fluffy games (RE, DMC4) share the same `modinfo.ini` shape —
   sample more packages before broadening the parser.
