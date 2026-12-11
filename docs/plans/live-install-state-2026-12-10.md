# Base-clean operation status (2026-12-10)

The manager-owned environments were snapshotted, then reconciled against the
live game roots before any file was moved. All three Steam roots are now clean.

## Environments

| Game | Steam app / build | Profile | Environment recipe | Verify |
|---|---|---|---|---|
| GTA IV | 12210 / 14009960 | `stress-fixture` | `sha256:06b9e60f3b59b9b0b6d93f119771767c501a2ac08c72c0bd2313922f50679dc8` | clean |
| GTA SA | 12120 / 459558 | `save-july-2026` | `sha256:4c0d0c035f2b296b71cab23657c9a5c8abfda13d4d50fc4e20e5a937b8643267` | clean |
| Saints Row 2 | 9480 / 1076239 | `stress-fixture` | `sha256:e7d36d7ee06424a71d204206c8283c7e39ed38abfac69885961c2970213a5d3d` | clean |

All three declare write isolation and use copied/cloned base files, not
hardlinks, so Steam writes to the base roots cannot reach the environments.

## Live-to-environment reconciliation

A full recursive hash comparison found files the profile overlay had replaced
with library defaults. Those live versions were copied back into the
environments and the environment manifests were updated in place:

- GTA IV: 50 files (handling/vehicle tables, IDE files, effect data, texture).
- GTA SA: 73 non-log files (the ignored `100_storyline_improvement` tree,
  `modloader.ini`, and `MixSets.ini` with the owner's tuned value).
- Saints Row 2: `juiced.ini` with the owner's tuned values.

Logs and crash dumps are now treated as volatile by environment verification;
a normal game session no longer makes a verified environment fail.

The live San Andreas base contained a partial deployment compared with the
`save-july-2026` profile. The environment is the full profile deployment and
therefore contains those additional profile mods; every file present in the
live base is included.

## GTA IV — cleaned

Moved to `GTAIV\.sa-mod-manager\base-backups\2026-12-10\gta-iv\`:

- `plugins\`
- `update\ConsoleVisuals\`, `update\GTAIV.EFLC.FusionFix\`,
  `update\Various Fixes\`
- `d3d9.dll`, `d3d9.cfg`, `dinput8.dll`, `vulkan.dll`, `commandline.txt`
- parent folder `commandline.txt`

The first Steam integrity check found no changes. A second pass moved the 50
mod-replaced loose files (the comparison set above) to
`base-backups\2026-12-10\steam-verify-undo\` and Steam restored all 50 from the
depot. The game root now has no mod directories or proxy DLLs; `doctor` reports
only the expected "FusionFix/ASI loader not installed" warnings for a clean
base.

## GTA San Andreas — cleaned, 1.0 assets preserved

Moved to `base-backups\2026-12-10\gta-sa\`:

- `modloader\`, `CLEO\`
- `CLEO.asi`, `CrashInfo.SA.asi`, `CrashInfo.ini`, `CrashList.txt`,
  `_noDEP.asi`, `bass.dll`, `cleo.log`, `spreadfix.asi`, `modloader.asi`
- `gta_sa.exe`, `gta-sa.exe`, `vorbisFile.dll`, `vorbisHooked.dll`

Steam restored 17 files. Four of them were the downgraded 1.0 executable and
model archives; those were moved to `steam-verify-undo\` and the 1.0 copies were
restored from the backup/environment. Thirteen more Steam-restored files
(`anim.img`, audio streams, `TrakLkup.dat`, `main.scm`, `script.img`) were
returned to their pre-cleanup 1.0 versions from the environment; the Steam
versions stay in `steam-verify-undo\`.

`baseline diff` reports 231 tracked files, 231 unchanged, 0 changed, 0 missing,
and `doctor` identifies the executable as 1.0 US. The remaining runtime
warnings are expected because ModLoader/CLEO now live only in the environment;
the profile is in `environment` mode.

## Saints Row 2 — cleaned

The game exited, the live root was re-compared to the environment (only
`debug.txt` and `sr2_pc_d3d9.log` had changed; logs are now volatile), and the
environment still verified clean.

Moved to `base-backups\2026-12-10\saints-row-2\`:

- `Mods\`, `Juiced\`, `patches\`
- `DFEngine.dll`, `DFEngine.pdb`, `JuicedSteamXDel.bat`, `SDL3.dll`,
  `discord_game_sdk.dll`, `gamecontrollerdb.txt`, `gotr.txt`, `juiced.ini`,
  `license-exception.txt`, `license.txt`, `loose.txt`,
  `third_party_notices.txt`, `debug.txt`, `sr2_pc_d3d9.log`
- `d3d9.dll`, `dxgi.dll`, `SR2_pc.exe`, `SR2_pc.exe.bak`,
  `sr2_pc_unpatched.exe`

Steam integrity for app 9480 restored five files: `SR2_pc.exe`,
`DFEngine.dll`, `patch.vpp_pc`, `preload.tbl`, and `preload_anim.tbl`. The Steam
root now has the vanilla executable, renderer DLL, and archives; the Juiced
runtime, patched executable, and mod archives live only in the environment.
`LAUnaware-sr2_pc.exe` and the Visual C++ runtime folders remain as shipped.

## Exact file records

Each backup directory contains `quarantine-manifest.json` and `MANIFEST.txt`
with size, mtime, and SHA-256 for every moved file:

- GTA IV: 30 files, 2,693,001,647 bytes.
- GTA SA: 195 files, 44,176,090 bytes.
- Saints Row 2: 338 files, 144,135,594 bytes.

Rollback is a move from `base-backups\2026-12-10\<game>\<relative path>` back to
the same relative path under the game root. `steam-verify-undo\` holds the
Steam-restored copies that were replaced by the 1.0 assets, so both sides of
every restore are retained.
