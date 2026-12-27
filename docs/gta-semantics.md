# GTA semantics

## San Andreas

- **Mod Loader** — runtime ASI (`modloader.asi`) plus a `modloader/` folder.
  Folders are applied in `modloader.ini` priority order; lower numbers load
  first, so later copies win. The manager writes a managed profile
  (`SAMM_<profile>`) and selects it with `-modprof` or
  `[Folder.Config] Profile`.
- **CLEO** — `CLEO.asi` and `CLEO/`; scripts are `.cs`/`.cs4`/`.cleo`. Text,
  plugins, modules and saves have their own subfolders. Script renames are the
  safe toggle; `cleo_saves` is user data.
- **ASI** — root-level `.asi` files loaded by Silent ASI (`vorbisFile.dll`).
  Root DLL replacements are bootstrap actions, never automatic installs.
- **IMG** — `models/gta3.img` etc. Prefer Mod Loader mirror subfolders
  (`modloader/<mod>/gta3.img`) over editing the archive.
- **Bootstrap** — `gta_sa.exe`, ASI loader, Mod Loader, CLEO, Essentials, OLA,
  CrashInfo. Verified and reported; never executed or replaced by a plan.
- **Saves** — `GTA San Andreas User Files` with `GTASAsf*.b`; snapshots are
  explicit, never auto-restored.

Compatibility rules live in `crates/sa-mod-manager-engine/src/workspace/compat.rs`: Proper Fixes above RoSA,
Immersive Weapons vs RoSA `weapon.dat`, Storyline vs Proper Fixes, First Person
and HD CJ notes. Unknown rules stay warnings, not silent actions.

## GTA IV / EFLC / Complete Edition

- **Layout** — GTA IV CE nests the real game under `Grand Theft Auto IV\GTAIV`;
  `GTAIV.exe`, `PlayGTAIV.exe`, `update/`, `common/`, `pc/`, `TLAD/`, `TBoGT/`.
  CE is identified by `update/update.txt` containing "Complete Edition".
- **Loose placement** — ASI/plugins go in `plugins/` (FusionFix et al.),
  ScriptHookDotNet `*.net.dll` scripts and anything else under `scripts/` go to
  `scripts/` as one root, proxy DLLs (`dinput8.dll`, `d3d9.dll`/DXVK) at the
  root, overlay data under `update/`.
- **Overlay-first** — a package that already carries `update/`, `common/`,
  `pc/`, `platform/`, `TLAD/`, `TBoGT/`, `EFLC/`, `plugins/` or `scripts/` keeps
  that tree; contents are copied into the matching folder. The whole
  overlay-relative prefix is preserved (`update/common/data/...` stays under
  `update/common`), never flattened into `update/`. Because CE loads `update/`
  over the base tree, preflight warns when the same path exists in both places
  (the `update/` copy wins at runtime).
- **RPF archives** — `.rpf`/`.img` packages are `img-pack` and require review.
  The manager does not edit RPF archives. Use OpenIV (or a mod's own `.oiv`)
  manually, then import loose results. A package carrying an RPF is never copied
  wholesale without approval; a package with an OpenIV `assembly.xml` is refused
  outright at import with a pointer to OpenIV.
- **Variants** — `iv-ce`, `iv-legacy`, `eflc`; EFLC.exe is a separate launcher
  when present. Profiles may pin a variant; `--variant` overrides for one run.
- **Saves** — `Documents\Rockstar Games\GTA IV\Profiles\<id>\SGTA4xx` (and
  `Rockstar Games\EFLC\Profiles` for standalone EFLC); an `eflc`-bound profile
  prefers the EFLC folder when both exist, discovery warns when several folders
  contain saves, and snapshots preserve the `Profiles/<id>` subtree.
- **Bootstrap** — FusionFix, combined ASI loader, `common`/`pc`/`update` data
  and DXVK are reported by `bootstrap verify`; they are not installed
  automatically. FusionFix is required only for Complete Edition (a legacy
  install without it is a warning, not an error).

## GTA V (Legacy and Enhanced)

- **Layout** — `GTA5.exe` (Legacy) and/or `GTA5_Enhanced.exe` (Enhanced),
  `PlayGTAV.exe` launcher, `update/`, `x64/`, root `*.rpf` archives
  (`common.rpf`, ...), `mods/` (OpenIV), `lml/` (Lenny's Mod Loader), and
  `BattlEye/` when anti-cheat is enabled. Both executables may coexist; each
  becomes a variant (`gtav-legacy`, `gtav-enhanced`).
- **Loose placement** — ASI plugins and ScriptHookV loaders (`ScriptHookV.dll`,
  `dinput8.dll` or `version.dll`) stay at the game root; ScriptHookVDotNet
  `*.net.dll` scripts go to `scripts/`; packages carrying `update/`, `x64/`,
  `mods/`, `lml/`, `scripts/`, `plugins/` keep the whole overlay-relative
  prefix.
- **RPF/DLC edits** — `update.rpf` and `dlcpacks` content is review-gated and
  never edited by the manager; use OpenIV (or an `.oiv`) manually. Build the
  package with `oiv export` or the Game tab’s OIV builder, apply it in OpenIV,
  and import loose results if the manager should track them. A package with an
  OpenIV `assembly.xml` is refused at import.
- **commandline.txt** — GTA V reads it at launch; a mod-provided copy overrides
  the profile’s launch flags, so preflight warns (and names the providers).
- **Saves** — `Documents\Rockstar Games\GTA V\Profiles\<id>\SGTA5xxxx`;
  discovery, snapshots and restore preserve the `Profiles/<id>` subtree.
- **Bootstrap** — `bootstrap verify` reports the executable, `dinput8.dll`
  (or `version.dll` proxy), `ScriptHookV.dll`, `update/` and `x64/` (required),
  plus optional `scripts/` and `mods/`; nothing is installed automatically.
  `doctor` reads `ScriptHookV.log`/`ScriptHookVDotNet.log`, warns about missing
  loaders (`ScriptHookVDotNet.asi` when `.net.dll` scripts exist), reports
  whether `mods/update/update.rpf` is active, and notes BattlEye’s presence
  (script/ASI mods are single-player only — using them online risks a ban).
- **Adoption** — installed `mods/`, `scripts/`, `lml/` and `plugins/` folders
  can be adopted as identity roots (referenced in place, nothing copied), with a
  `mixed` shape. The vanilla `update/` tree (RPFs/DLC packs) is not adopted;
  archive edits stay an OpenIV/manual step.
- **Not yet** — Smoke-testing a full GTA V deployment against a real install,
  and mod-id-keyed compatibility rules; both need evidence from that install.

## Saints Row

Detection is implemented (`SR2_pc.exe`, `SaintsRowTheThird.exe`, `SRTTR.exe`), along
with instances, profiles, saves and launch selection. Placement is loose: files are
copied to the game root through the normal journal/backup path, and a `Mods/`,
`packfiles/` (legacy SR3) or `cache/` (Remastered archives) tree already in a
package keeps its relative layout — an SR2 package
carrying `Mods/<mod>/…` materializes exactly there, which is what Juiced loads.
VPP/xdelta/Juiced archive editing is
not implemented — packages containing `.vpp_pc` are classified `img-pack` and require
review, and `doctor` reports packed archives as manual work. Once a `.vpp_pc`
package is approved, the archive file itself is replaced wholesale as a managed
copy (journaled, backed up, restorable) — the manager still does not edit inside
the archive. Use the game's own mod loader or the packer's tool for inner edits,
then import the loose result.

Saints Row specifics:

- **Mods folder** — SR mods are folders under the game-root `Mods/` directory
  (Juiced loads them on SR2; SR3/Remastered use the same folder name where mods
  are loose). `adopt` lists each `Mods/<folder>` as an identity root (referenced
  in place, nothing copied); a folder whose name matches an already-imported
  mod id reuses that mod's config instead of creating a duplicate local package.
  Juiced’s own `JUICED - …` core folders are listed
  as bootstrap/patch content rather than adoptable mods. `doctor` reports the
  Mods inventory (file/folder counts and how many are Juiced core) and, on SR2,
  detects Juiced, the unpatched executable backup (`SR2_pc.exe.bak` /
  `sr2_pc_unpatched.exe`), the `patches/` xdelta assets, the executable’s
  large-address-aware (4GB) flag and any missing-Juiced condition. Packages
  containing `.vcdiff`/`.xdelta` are flagged as manual patcher work; the manager
  never edits the executable or applies patches.
- **Saves** — SR2: `%LOCALAPPDATA%\THQ\Saints Row 2` (`*.bbsave`,
  `profile.dat`, `settings.dat`). SR3/Remastered: Steam cloud
  `<Steam>\userdata\<uid>\<appid>\remote` (`sr3save_XX.sr3s_pc`), with a
  `Documents\My Games` fallback. Both are scanned and snapshotted by the
  adapter.
- **Launch** — SR3 exposes `SaintsRowTheThird.exe` plus `SaintsRowTheThird_DX11.exe`
  and `game_launcher.exe` when present, so a profile can pin the DX11 build or
  the launcher; Remastered uses `SRTTR.exe`.
- **Preflight** — on SR2, warns when the profile has `Mods/` content
  (copied or adopted) but the Juiced patch is missing (it would never load);
  across all Saints Row games it
  warns when vanilla `.vpp_pc` archives are replaced wholesale (each is backed up
  first; changes are all-or-nothing) and when a mod provides `display.ini`
  (overwriting the game’s video settings).
- **Build marker** — legacy SR3 ships `changelist.txt`; `doctor` reports the
  Steam changelist so a modded build can be compared with a known-good one.
- **Crash dumps and logs** — Remastered writes `dumps/SRTTR_*` and Juiced writes
  `Juiced/CrashDumps/sr2_pc.exe.*` and `Juiced/logs/`; `doctor` reports the
  counts, the newest dump with its parsed timestamp (and Remastered's game build
  id, read even when the file is UTF-16), the newest Juiced log name, and any
  error/failure lines in Juiced logs so a crashing or failing mod is easier to
  correlate.
- **Bootstrap** — per game: SR2 reports the executable, Juiced patch, `Mods/`,
  the `d3d9.dll` proxy, the unpatched-backup / xdelta assets and the executable’s
  large-address-aware (4GB) flag; legacy SR3 requires `packfiles/pc` and reports
  the 4GB/LAA flag for both launch executables; Remastered
  requires `cache/` (its `.vpp_pc` archives) and reports `videos/` and
  `steam_api64.dll`. Nothing is installed automatically.
