# Coverage inventory and per-game completion gate

This file is the snapshot the project review asked for: which games have been
inspected, how their completion gate currently stands, and where the package
inventory and fixtures live. The package-level inventory (batches, real
packages, findings F1–F92, fixtures) stays in `stress-test.md`; this page is the
current measured status, not a checklist someone ticked.

Refresh with `report gate <profile>` (text or `--json`) on each install; the
support bundle embeds the same report as `gate.json`. Status meanings: `ok`,
`attention` (manual steps, review, conflicts, runtime layers), `blocked`
(preflight blocks a run), `manual` (owner-only), `unknown` (no evidence yet).

## Snapshot 2026-12-02 (stress fixtures)

| Game | Profile | ok | attention | blocked | manual | unknown | Notes |
|---|---|---|---|---|---|---|---|
| GTA San Andreas | stress-test | 3 | 4 | 1 | 3 | 0 | 65 enabled, 9 awaiting review, 49 manual steps, 2 conflicts; 9 runtime files, 1 missing (`d3d9.dll`, doctor warns); deploy+restore recorded |
| GTA IV / EFLC | stress-test | 4 | 3 | 1 | 3 | 0 | 36 enabled, 21 awaiting review, 292 manual steps, 165 conflict targets; 6 runtime files present (4 identical, 2 differing); deploy+restore recorded |
| GTA V | stress-test | 3 | 4 | 1 | 3 | 0 | 33 enabled, 9 awaiting review, 187 manual steps, 2 conflicts; 1 runtime file missing (`dinput8.dll` from ScriptHookV, bootstrap-listed); deploy+restore recorded |
| Saints Row 2 | stress-test | 6 | 2 | 0 | 3 | 0 | 4 enabled, 6 manual steps; preflight clean; 3 conflicts (`patch.vpp_pc`, `preload.tbl`, `preload_anim.tbl`); 1 runtime file present; deploy+restore recorded |
| Saints Row 3 (original) | stress-test | 7 | 1 | 0 | 3 | 0 | 2 enabled, 3 manual steps; 0 runtime files, 0 conflicts; deploy+restore recorded |

Re-measured with `report gate stress-test` after the F125–F131 refresh cycle.
Deploy/restore is evidenced for all five installs: each was prepared and
cleaned up live after the history landed, recording a paired
`prepared`/`rolled-back` transaction, so the deploy item reads `ok` everywhere
and `unknown` is zero. The probes restored the trees (GTA V root back to 51
files, all executables present), and their journals and backup sets were
removed. The three `manual` items stay manual until the owner validates
sessions, fixtures and the unsupported list — the manager must not fabricate
those verdicts.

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
  run; the gate keeps them visible instead of hiding them.
- Real gameplay sessions remain owner-gated; this page is not evidence of a
  verified working modded environment.
