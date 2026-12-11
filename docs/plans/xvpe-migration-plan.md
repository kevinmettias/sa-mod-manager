# XVPE migration implementation plan

Status: approved, private phase; parallel bootstrap started 2026-12-10, Gate 0
still open. The decision and current gate are in `docs/plans/xvpe-migration.md`;
the module classification is in `docs/plans/xvpe-boundary-inventory.md`; the
manager-side bootstrap split is in `docs/plans/xvpe-parallel-bootstrap.md` and
the XVPE-side program is
`f:/repos/xvpe/docs/plans/programs/mod-manager-adapter/README.md`. This file
records the implementation plan itself so it does not depend on a session plan
file.

## Target boundary

- **XVPE:** all generic infrastructure and the product host — contracts,
  mechanisms, backends, transaction/journal engine, content identity/store,
  package/archive composition, profile/environment engine, update/storefront
  providers, typed operations, experiment/research contracts, runtime bridge,
  semantic-transformation framework, deployment engines, CLI/UI/orchestration.
- **This repository:** only game/developer/publisher adapters — GTA SA/IV/V and
  Saints Row adapters, save locations/formats, install/placement/load-order
  rules, version detection, ModLoader/CLEO/bootstrap specifics, compatibility
  catalogs, game fixtures.
- Adapters depend on XVPE contracts; the XVPE host may consume adapter crates
  by pinned revision. The host never lives in an adapter.

## Gate 0 — access, adapter contract

- Licensing/attribution deferred for the private phase; resolve before any
  public release.
- Private cross-repository access and CI authentication (`XVPE_DEPLOY_KEY`)
  configured before committing a dependency edge.
- XVPE-owned game-adapter contract reviewed against existing XVPE domain,
  importer and host surfaces.
- Whole-repository git dependency pinned to one full 40-hex SHA; no path edges;
  one quarantine crate names XVPE.
- Candidate XVPE pin: `cc06b44e518a4e10985157a4771b9877d2de5e49`
  (`origin/dev` at planning time), never a dirty checkout.
- Gate: stable `cargo check --locked --features xvpe-canonical`; graph contains
  no XVPE application-shell/UI crate; branch-PR auth works.

## Phase 1 — shared primitives and transaction substrate

Move/port the remaining project-local crates plus the now-manager-local `Tool`:

- **file system:** canonical `SystemFileSystem` behind
  `write_text_atomic`/`write_bytes_atomic`/`copy_file_atomic`; preserve manager
  retry envelope and copy permissions; recognize `.xvpe-replace-*.tmp` debris.
  XVPE side done 2026-12-10: extended-length paths, the 50 × 10 ms retry
  envelope, and canonical `Copy_File` with atomic publish and permission carry.
- **subprocess:** `Tool` already lives in `src/platform/process.rs` (Phase 2a
  complete). Add a manager backend implementing canonical
  `ProcessLauncherStrategy` for buffered text-output sites; keep `Tool` for raw
  streaming, listing, early kill, stderr behavior and `CREATE_NO_WINDOW` until
  XVPE exposes equivalent surfaces.
- **record log:** reimplement whole-record `Journal` over canonical file system;
  do not replace state journals with append-only records. Use canonical
  `FileRecordLog` only for append-only JSONL provenance. XVPE side landed
  2026-12-10 as `crates/mechanisms/storage/xvpe-record-journal`; this
  repository keeps calling its local crate until the dependency edge exists.
- **content identity:** canonical derivation; retain raw SHA-256 where it is an
  external byte identity (provider hashes, per-file manifests, content-store
  names, path fingerprints, cache keys).
- Move the generic transaction/locking/journal state machine into XVPE.
- Tests: unit, contract conformance, crash/interruption, golden legacy formats,
  dual-run against old implementation.
- Gate: parity and recovery suites pass; local implementation stays otherwise.

## Phase 2 — generic manager domains

Move capability-by-capability into XVPE with their suites:

1. content store and provenance;
2. package/archive interpretation and install-plan composition;
3. profile and environment composition/reproducibility;
4. update/storefront providers and typed operation lifecycle;
5. experiments/research records;
6. runtime bridge and cooperative host;
7. semantic-transformation framework;
8. deployment engines.

Each gets a generic XVPE contract and a manager adapter seam until callers move.
No persisted-format change until Phase 4.

## Phase 3 — XVPE product host and shell

Create the XVPE mod-manager host (proposed `crates/apps/xvpe-mod-manager`) owning
CLI/UI/orchestration. It composes XVPE mechanisms and optional external adapter
crates pinned by SHA. This repository stops shipping a binary and becomes an
adapter library plus game fixtures.

## Phase 4 — adapter conversion and one-time identity migration

Convert game modules into adapter crates implementing the XVPE contract, moving
their tests/fixtures. Then run the one-time identity migration:

- migrate manager-owned aggregate identities (package source, save
  revision/root, version snapshot, experiment/specification, environment
  recipe) to canonical `Derivation` identities;
- keep raw SHA-256 for external byte identities and content-store object
  addresses;
- backfill `identity.json` sidecars / v2 records; this is a one-time
  conversion, not permanent dual-write;
- `identity migrate --dry-run` by default; `--apply --backup <path>` requires a
  verified full-state backup and refuses active sessions, batches, locks or a
  running game;
- resumable and idempotent; drift or missing sources reported and skipped, never
  guessed;
- v1 authorization records retired for re-proposal, not silently rewritten;
  caches invalidated/rebuilt;
- backup/rollback/downgrade tested before generic code is deleted.
- Gate: golden legacy values unchanged before migration; zero unexplained
  drift; backup, restore and downgrade proven; host+adapter E2E passes.

## Phase 5 — final split

Remove generic code from this repository; keep adapter crates and fixtures.
Update Cargo/CI/architecture guards, release packaging and docs. Prove default
and all-feature tests, clippy, release `--locked` build, host+adapter E2E and
downgrade.

## Test strategy

- **XVPE:** unit, contract conformance, crash/interruption, property tests;
  backend-neutral suites modeled on KWB `backend_conformance.rs` and XVPE
  `torn_writes.rs`/launcher double contract.
- **This repository:** per-game golden fixtures for save locations, versions,
  placement, archives, semantic editors and compatibility rules; adapter
  contract conformance; no generic workflows.
- **Identity migration:** legacy golden records, dry-run/apply/idempotence,
  interruption at every record, backup/rollback, downgrade, provider-hash
  preservation.
- **Host E2E:** fake adapter, every real adapter, read-only real-install runs
  with before/after path/size/mtime snapshots proving no writes.
- **Cross-repo CI:** default XVPE build without private adapters;
  adapter-integrated host build with pinned SHAs; rev-bump job runs both
  repositories' suites; guards reject path edges, mixed SHAs and external-repo
  names outside the quarantine crate.

## Rollback

- Per-surface feature flags keep old code selectable until the host/adapters
  stabilize.
- Code moves are commits in the canonical repositories, so revert is normal.
- Whole-record state journals remain unchanged in Phases 1–3.
- Identity migration has a verified backup, tested restore and downgrade; no
  on-disk schema changes before Phase 4.

## Current blockers

1. Private cross-repository access and CI `XVPE_DEPLOY_KEY` not configured.
2. The v0 adapter contract is landed but still needs review.
3. Resolved 2026-12-10: pin the clean pushed contract commit
   `cdee2b3a8cc3016308ac772bdf413cadd417f79e`; later doc-only commits do not
   change the contract.
4. Canonical subprocess lacks no-window/raw-streaming surfaces.
5. Resolved 2026-12-10: canonical record-log is append-only, so the XVPE side
   gained a separate whole-record mechanism,
   `crates/mechanisms/storage/xvpe-record-journal`; state journals must not be
   converted to append-only records.
6. The now-unreferenced `crates/sa-mod-manager-subprocess-execution` directory
   still needs owner-approved deletion.

## First completed step

Phase 2a: `Tool` moved to `src/platform/process.rs`; its workspace
member/dependency removed; call sites and behavior unchanged.
