# Coverage inventory and per-game completion gate

This file is the snapshot the project review asked for: which games have been
inspected, how their completion gate currently stands, and where the package
inventory and fixtures live. The package-level inventory (batches, real
packages, findings F1–F246, fixtures) stays in `stress-test.md`; this page is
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
| GTA San Andreas | stress-test | 50/65 (11 live folders, 4 origins gone) | 4 | 3 | 1 | 3 | 0 | 65 enabled, 11 awaiting review, 48 manual steps, 1 conflict (`gta_sa.exe`, protected: never copied, so the conflict item is ok); 43 runtime files (24 identical, 18 differing, 1 missing `d3d9.dll` from the ethmods preset, bootstrap-listed); 9 retained journals (owner-gated cleanup) |
| GTA IV / EFLC | stress-test | 36/36 | 4 | 4 | 1 | 3 | 0 | 36 enabled, 21 awaiting review, 292 manual steps, 165 conflict targets with line-level review; 6 runtime files present (4 identical, 2 differing) |
| GTA V | stress-test | 33/33 | 3 | 5 | 1 | 3 | 0 | 33 enabled, 9 awaiting review, 184 manual steps, 2 conflicts (1 documentation-only); 120 undecided external-tool targets; 1 runtime file missing (`dinput8.dll` from ScriptHookV, bootstrap-listed) |
| Saints Row 2 | stress-test | 4/4 | 6 | 3 | 0 | 3 | 0 | 4 enabled, 6 manual steps; preflight clean; 3 conflicts (`patch.vpp_pc`, `preload.tbl`, `preload_anim.tbl`); 1 runtime file present |
| Saints Row 3 (original) | stress-test | 2/2 | 7 | 2 | 0 | 3 | 0 | 2 enabled, 3 manual steps; 0 runtime files, 0 conflicts |

Re-measured with `report gate stress-test` after the encoding and data-integrity
cycle (F143–F246). Runtime counts on SA now include the Mod Loader distribution's
global tree, which the manager models as a bootstrap layer (42 present, 18
differing because the installed loader build differs from the archived
distribution; bootstrap-install owns adopting it). The `blocked` entries are
review states only; the manager must not approve packages on the owner's behalf.
GTA V's manual-step count is now 184 (was 187): the readme-triage cycle
re-classified external downloads, archive steps and root phrases, and the
affected live mods (Ford GT, Pagani, V Remastered, Mercedes, Mobile Font,
Enterable Hidden Interiors) were re-imported with reviews and profile
membership preserved.
The new online-policy rung raises every online-capable profile with an undeclared policy to attention; SA stays ok because it has no online services. Declaring a policy is an owner decision (`profile-online`).
The full owner-gated list (review approvals, bootstrap installs, live folders,
missing origins, the real `save-july-2026` profile, run journals and gameplay
validation) is recorded in `stress-test.md` F165.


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
- Findings F143–F246 added CLEO config ownership, live-folder re-import guards
  and in-place previews, encoding repair (mojibake paths, cp1252 readmes,
  UTF-8 7-Zip listings, legacy-encoded presets read and written back in their
  own code page, listed for composition, with writes refused rather than
  lossy when the code page lacks a character), the completed load-order audit (F151–F163),
  case-insensitive preset identity, linear-time preset mixing, CRLF-preserving
  patching, and randomized plus failure-injection tests. The owner-gated list is in `stress-test.md`
  F165.
- Real gameplay sessions remain owner-gated; this page is not evidence of a
  verified working modded environment.
