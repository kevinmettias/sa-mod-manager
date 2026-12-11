# XVPE boundary migration decision

Status: **in progress, private phase**. The owner removed licensing metadata
for now because this is not going public; the XVPE licensing/attribution
question is therefore future release work, not a blocker for internal
migration. The dependency edge is still gated on cross-repository access and the
adapter contract. First dependency-free step completed: the subprocess `Tool`
moved into `src/platform/process.rs` and its local workspace member was removed.

## Boundary

- **XVPE owns generic infrastructure and the product host.**
- **This repository retains only game/developer/publisher-specific logic**:
  GTA and Saints Row adapters, save locations, format semantics, install,
  placement and load-order rules, version detection, bootstrap/ModLoader/CLEO
  conventions, compatibility catalogs, and game-specific tests/fixtures.
- CLI, UI, orchestration, package management, transaction engine, content
  identity, experiment/research infrastructure, storefront/provider mechanisms,
  semantic-transformation framework, runtime bridge and deployment engines move
  to XVPE.

This is a repository split, not a four-crate rename. The product host is an
XVPE application; this repository becomes an adapter library consumed by it.
See `docs/plans/xvpe-boundary-inventory.md` for the module classification and
`docs/plans/xvpe-migration-plan.md` for the full phased implementation plan.

## Gates

### Gate 0 — access, adapter contract

- Licensing/attribution is deferred until a public release; no license metadata
  is declared in the private phase.
- Cross-repository access model for the private repositories.
- XVPE-owned game-adapter contract reviewed against existing XVPE domain,
  importer and host surfaces; adapters implement it rather than define a
  competing interface.
- Dependency strategy: whole-repository git dependencies pinned to one full
  40-hex SHA, matching KWB/Nomos; no path edges; one quarantine crate per
  consumer names the external repository.
- Candidate XVPE pin: `cc06b44e518a4e10985157a4771b9877d2de5e49`
  (`origin/dev` at planning time); never a dirty checkout.
- CI has no `XVPE_DEPLOY_KEY` yet; the dependency edge must not be committed
  until the key is configured or CI would fail.

### Phase 1 — shared primitives and transaction substrate

Move the generic file-system, subprocess, record-log and content-identity
mechanisms to canonical XVPE crates/backends, plus the generic transaction,
locking and journal state machine. Preserve:

- raw SHA-256 wherever it is an external byte identity (provider download/
  archive hashes, per-file manifests, content-store addresses, path
  fingerprints, cache keys);
- whole-record state journals; canonical record-log is append-only and is used
  only for JSONL provenance until XVPE owns an equivalent state-journal
  mechanism;
- manager retry/copy-permission behavior through adapters or an upstream
  backend change;
- raw `7z` streaming/no-window behavior; canonical subprocess lacks those
  surfaces and needs an upstream addition or a manager backend implementing the
  canonical traits.

Tests: unit, contract conformance, crash/interruption, golden legacy formats,
and dual-run against the old implementation.

### Phase 2 — generic manager domains

Move capability-by-capability into XVPE with their suites: content store and
provenance; package/archive interpretation and plan composition; profile and
environment composition; update/storefront providers and typed operations;
experiments/research records; runtime bridge; semantic-transformation framework;
deployment engines. Each lands behind a generic XVPE contract with a manager
adapter seam until callers move.

### Phase 3 — XVPE product host and shell

Create the XVPE mod-manager host (proposed `crates/apps/xvpe-mod-manager`) with
CLI/UI/orchestration. It composes XVPE mechanisms and optional external adapter
crates pinned by SHA. This repository stops shipping a binary.

### Phase 4 — adapter conversion and one-time identity migration

Convert game modules to adapter crates implementing the XVPE contract. Then run
the one-time identity migration:

- canonical `Derivation` identities for manager-owned aggregate identities
  (package source, save revision/root, version snapshot, experiment/
  specification, environment recipe);
- raw SHA-256 retained for external byte identities and content-store object
  addresses;
- `identity.json` sidecars / v2 records; dry-run by default; verified full-state
  backup; refuse active sessions, batches, locks or a running game; resumable
  and idempotent; drift skipped, not guessed; v1 authorization records retired
  for re-proposal;
- backup/rollback/downgrade tested before generic code is deleted.

### Phase 5 — final split

Remove generic code from this repository; keep only adapter crates and their
fixtures. Update Cargo/CI/architecture guards, release packaging and docs. Prove
default and all-feature tests, clippy, release `--locked` build, host+adapter
E2E and downgrade.

## Testing obligations

- XVPE: unit, contract conformance, crash/interruption, property tests for
  generic mechanisms; backend-neutral suites adapted from KWB's
  `backend_conformance.rs` and XVPE's `torn_writes.rs`/launcher double contract.
- This repository: per-game golden fixtures for save locations, versions,
  placement, archives, semantic editors and compatibility rules; adapter
  contract conformance; no generic workflows.
- Identity migration: legacy golden records, dry-run/apply/idempotence,
  interruption at every record, backup/rollback, downgrade, provider-hash
  preservation.
- Host E2E: fake adapter, every real adapter, read-only real-install runs with
  before/after path/size/mtime snapshots proving no writes.
- Cross-repo CI: default XVPE build without private adapters; adapter-integrated
  host build with pinned SHAs; rev-bump job runs both repositories' suites;
  guards reject path edges, mixed SHAs and external-repository names outside
  the quarantine crate.

## Current blockers

1. Licensing/attribution is deferred until a public release; it is not a
   private-phase blocker.
2. Private cross-repository access and CI `XVPE_DEPLOY_KEY` are not configured.
3. Resolved 2026-12-10: pin the clean pushed contract commit
   `cdee2b3a8cc3016308ac772bdf413cadd417f79e`; later doc-only commits do not
   change the contract. The v0 `xvpe-game-adapter` contract is landed and still
   needs review.
4. Canonical subprocess lacks no-window and raw-streaming surfaces.
5. Canonical record-log is append-only; state journals must not be converted.
6. The adapter contract and host location need owner approval before code moves.
