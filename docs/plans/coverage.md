# Coverage inventory and per-game completion gate

This file is the snapshot the project review asked for: which games have been
inspected, how their completion gate currently stands, and where the package
inventory and fixtures live. The package-level inventory (batches, real
packages, findings F1–F277, fixtures) stays in `stress-test.md`; this page is
the current measured status, not a checklist someone ticked.

Refresh with `report gate <profile>` (text or `--json`) on each install; the
support bundle embeds the same report as `gate.json`. Status meanings: `ok`,
`attention` (manual steps, review, conflicts, runtime layers), `blocked`
(preflight blocks a run), `manual` (owner-only), `unknown` (no evidence yet).
"Plans reproduced" is the dry-run sweep: how many profile entries still match
their stored install roots.

## Snapshot 2026-12-03 (stress fixtures)

| Game | Profile | Plans reproduced | ok | attention | blocked | manual | unknown | Notes |
|---|---|---|---|---|---|---|---|---|
| GTA San Andreas | stress-test | 50/65 (11 live folders, 4 origins gone) | 4 | 4 | 1 | 3 | 0 | 65 enabled, 11 awaiting review, 6 manual steps, 4 conflicting targets (`alsoft.ini`: earShot vs NextGen, NextGen wins; ENB `enblocal.ini`, `enbseries.ini`, `enbseries/enbhelper.dll` lose to the ethmods preset) beside 2 protected targets; 13 preflight blockers, 17 warnings; 44 runtime files (24 identical, 18 differing, 2 missing `d3d9.dll` — ethmods and ENB wrappers, bootstrap-listed); 9 retained journals (owner-gated cleanup) |
| GTA IV / EFLC | stress-test | 36/36 | 4 | 4 | 1 | 3 | 0 | 36 enabled, 21 awaiting review, 178 manual steps, 165 conflict targets with line-level review, 2 fully shadowed packages, 4 copy/step collisions; 21 preflight blockers, 39 warnings; 6 runtime files present (4 identical, 2 differing) |
| GTA V | stress-test | 33/33 | 3 | 5 | 1 | 3 | 0 | 33 enabled, 9 awaiting review, 30 manual steps, 2 conflicts (1 documentation-only), 4 copy/step collisions; 120 undecided external-tool targets; 9 preflight blockers, 24 warnings; 1 runtime file missing (`dinput8.dll` from ScriptHookV, bootstrap-listed) |
| Saints Row 2 | stress-test | 4/4 | 6 | 3 | 0 | 3 | 0 | 4 enabled, 5 manual steps; preflight clean; 3 conflicts (`patch.vpp_pc`, `preload.tbl`, `preload_anim.tbl`); 1 runtime file present |
| Saints Row 3 (original) | stress-test | 2/2 | 6 | 3 | 0 | 3 | 0 | 2 enabled, 3 manual steps; 0 runtime files, 0 conflicts; save root not resolved (set `--save-root`) |

Re-measured with `report gate stress-test` after the encoding and data-integrity
cycle (F143–F276). Runtime counts on SA now include the Mod Loader distribution's
global tree, which the manager models as a bootstrap layer (42 present, 18
differing because the installed loader build differs from the archived
distribution; bootstrap-install owns adopting it). The `blocked` entries are
review states only; the manager must not approve packages on the owner's behalf.
Manual-step totals now follow what the selected options actually require:
SA 6, IV 178, V 30, SR2 5, SR3 3. The option-step filters (F251/F252), the
engine-file routing (F257/F258), artifact filtering (F260/F262) and the
readme remainder rules (F261/F263) removed steps that were never obligations,
and the affected packages were re-imported with reviews and profile membership
preserved. A newly rescued `alsoft.ini` root makes SA's first real functional
conflict visible (`earShot` vs NextGen), and the ENB wrapper selection (F270)
adds its three config conflicts against the ethmods preset; both are the
conflict tooling working as intended rather than a regression.
The new online-policy rung raises every online-capable profile with an undeclared policy to attention; SA stays ok because it has no online services. Declaring a policy is an owner decision (`profile-online`).
The full owner-gated list (review approvals, bootstrap installs, live folders,
missing origins, the real `save-july-2026` profile, run journals and gameplay
validation) is recorded in `stress-test.md` F165.

## Readiness: GTA San Andreas and GTA IV / EFLC

Both profiles reproduce and plan a full run; `prepare-run` stops only on the
following, so these are the remaining steps before real play:

- **SA — 11 review approvals.** `review-queue stress-test` shows each package's
  roots and the approve command; approve with `review <id> approved`.
- **SA — two catalog blockers.** Ignore RoSA's `weapon.dat` with
  `profile-ignore stress-test weapon.dat` (Immersive Weapons must win), and
  disable one of `storyline_improvement-2952-v1-1766614258` /
  `proper_fixes_for_rosa_evolved` (`profile-disable stress-test <id>`).
- **SA — runtime layer.** Two `d3d9.dll` providers are bootstrap-only
  (ethmods preset and ENB wrapper); choose one with
  `bootstrap-install <mod-id>`.
- **SA — ModLoader activation.** `modloader.ini` still activates
  `SAMM_save-july-2026`; `prepare-run --activate` selects the stress profile,
  and `doctor` warns until it does.
- **IV / EFLC — 21 review approvals.** Same flow; the 178 manual steps are
  OpenIV/installer work the gate keeps visible, not run blockers.
- **Both — gameplay validation.** Only the owner can confirm the deployed
  environment launches and plays.

The manager does not approve packages or install bootstraps on the owner's
behalf; those are explicit owner actions.


## Gate contents

- inventory/review, installation requirements (manual steps), runtime roots
- preflight, declared dependencies, file conflicts
- deploy/restore evidence (last run, retained journals), save policy
- three manual items: representative sessions, regression fixtures,
  documented unsupported functionality

## Coverage notes

- GTA/SR archives on the drives are fully imported or deliberately deferred;
  see `stress-test.md` batches and the GTA V car-pool coverage note.
- Runtime layers (ASI loaders, ModLoader, proxy DLLs) are never copied by a
  run; the gate keeps them visible instead of hiding them. The Mod Loader
  distribution itself is a bootstrap layer (`bootstrap-plan` /
  `bootstrap-install`).
- Findings F143–F277 added CLEO config ownership, live-folder re-import guards
  and in-place previews, encoding repair (mojibake paths, cp1252 readmes,
  UTF-8 7-Zip listings, legacy-encoded presets read and written back in their
  own code page, listed for composition, with writes refused rather than
  lossy when the code page lacks a character), the completed load-order audit (F151–F163),
  case-insensitive preset identity, linear-time preset mixing, CRLF-preserving
  patching, and randomized plus failure-injection tests. The owner-gated list is in `stress-test.md`
  F165.
- Real gameplay sessions remain owner-gated; this page is not evidence of a
  verified working modded environment.

## Live GTA SA install — 2026-12-07

Measured read-only with `report gate <profile> --json` and `preflight <profile>
--json` on the live Steam install (no game was launched). The package-level
"plans reproduced" numbers above remain the 2026-12-03 stress-fixture sweep;
these are the current live profiles.

| Profile | ok | attention | blocked | manual | unknown | preflight blockers |
|---|---|---|---|---|---|---|
| default | 10 | 0 | 0 | 3 | 1 | 0 |
| vanilla-fixes | 9 | 1 | 0 | 3 | 1 | 0 |
| vanilla-plus | 9 | 1 | 0 | 3 | 1 | 0 |
| graphics-hd | 9 | 1 | 0 | 3 | 1 | 0 |
| graphics-art | 9 | 1 | 0 | 3 | 1 | 0 |
| save-july-2026 | 8 | 2 | 0 | 3 | 1 | 0 |

The counts now include the gate's `environment` rung (native profiles pass with
“no environment is required”); the attention items are the same bootstrap/manual
items as before, plus the retained-run rung where a profile has no recorded run.

The attention items are the SA Essentials bootstrap roots/manual steps and the
manual VPP/OIV-style steps the gate always names; the unknown item is the
retained-run/deploy rung with no recorded run for these profiles. `doctor`
reported one pending materialized run to clean up, one active managed
ModLoader profile, three unmanaged folders matching imported mods
(`improved_streaming`, `real_skybox`, `sa_urbanize_12-25_final_1`) and one
missing in-place package source. The gate does not approve reviews or take
owner decisions on its behalf.

The same read-only sweep was run against every other discovered install
(`games --roots "F:\SteamLibrary\steamapps\common" --roots "G:\SteamLibrary\steamapps\common"`):

| Game | Live default profile | Preflight blockers / warnings | Doctor findings (warnings) |
|---|---|---|---|
| GTA IV / EFLC (CE) | default | 0 / 0 | 11 (0) |
| GTA V (Legacy) | default | 0 / 0 | 10 (2) |
| Saints Row 2 | default | 0 / 0 | 11 (0) |
| Saints Row: The Third | default | 0 / 0 | 9 (1) |
| Saints Row 3 Remastered | default | 0 / 0 | 5 (0) |

Saints Row: The Third (classic, `G:\SteamLibrary`) was added to the sweep on
2026-12-07: its executables, Steam changelist/build and LAA state are detected,
its 38 `packfiles\pc` archives are reported as archive work, and the only
warning is that no save folder exists yet (the user has not created a save), so
snapshotting is untested there until a save exists. Its `stress-test` profile
preflights with no blockers and one manual-step warning for a save-replacement
mod.

The completion gate was also run read-only on the live default profile of each
install after the `environment` rung was added:

| Game | ok | attention | blocked | manual | unknown | attention reason |
|---|---|---|---|---|---|---|
| GTA IV / EFLC (CE) | 9 | 1 | 0 | 3 | 1 | online policy not declared |
| GTA V (Legacy) | 9 | 1 | 0 | 3 | 1 | online policy not declared |
| Saints Row 2 | 9 | 1 | 0 | 3 | 1 | online policy not declared |
| Saints Row: The Third | 8 | 2 | 0 | 3 | 1 | online policy not declared; no save root yet |
| Saints Row 3 Remastered | 9 | 1 | 0 | 3 | 1 | online policy not declared |

Declaring an online policy is an owner decision: marking a profile
single-player on a game with no verified offline switch makes managed launches
refuse, and marking it online accepts the modded-online risk. The manager
reports the choice rather than assuming it. SA `stress-fixture` is 4 ok / 4
attention / 2 blocked (deliberately blocked test profile).

Each install also carries a deliberately blocked stress fixture (SA 7, IV 21,
V 9 blockers) used for package tests; those are not real play profiles. No game
was launched; gameplay validation remains owner-gated.

## Snapshot 2026-12-08 (evidence and readiness checks)

Read-only checks after the reliability/evidence pass, with no game launched:

| Check | Result |
|---|---|
| `doctor --game <live SA>` | 0 errors, 2 warnings (inactive managed profile, pending run cleanup), 10 infos; the live install and Steam version are detected |
| `report gate vanilla-fixes` | 9 ok, 1 attention (2 manual steps in `sa_essentials_pack`), 0 blocked, 3 manual (sessions/fixtures/unsupported), 1 unknown (no deploy history) |
| Online item evidence | policy `unspecified`, readiness `unknown` on SA (no online services, so the item is still ok) |
| `package browse` | 65 imported packages, profile membership and Nexus/page sources indexed; un-sourced imports are named rather than hidden |
| `asset verify models\gta3.img` | 16,316 entries in 940,064,768 bytes; bounds, names and ranges valid |

The gate's online item now reports `policy` and `readiness` separately, so a
zero-mod profile is not called clean without a vanilla baseline. No profile was
modified and no representative play was run; gameplay and live housekeeping
remain owner-gated.
