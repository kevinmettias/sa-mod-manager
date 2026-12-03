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
| GTA San Andreas | stress-test | 3 | 4 | 1 | 3 | 0 | 65 enabled, 6 awaiting review, 44 manual steps, 6 bootstrap roots, 1 conflict; deploy+restore recorded |
| GTA IV / EFLC | stress-test | 2 | 4 | 1 | 3 | 1 | review-gated img-packs block preflight; runtime layers by hand |
| GTA V | stress-test | 3 | 3 | 1 | 3 | 1 | review-gated packages; OpenIV steps manual |
| Saints Row 2 | stress-test | 5 | 2 | 0 | 3 | 1 | Juiced/runtime checks drive attention; no blockers |
| Saints Row 3 (original) | stress-test | 6 | 1 | 0 | 3 | 1 | small profile; runtime/bootstrap layer is the attention item |

`unknown` is deploy/restore. Deploy history now records a `prepared` event on
every materialization and a `rolled-back` event on every successful rollback
(cleanup or launch rollback), so a paired transaction counts as evidence. SA
was refreshed with a real prepare/cleanup after this landed; the other fixtures
still show `unknown` because their earlier probes predate the history. The
three `manual` items stay manual until the owner validates sessions, fixtures
and the unsupported list — the manager must not fabricate those verdicts.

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
