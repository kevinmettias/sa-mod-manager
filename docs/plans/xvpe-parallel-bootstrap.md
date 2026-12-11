# XVPE migration - parallel bootstrap (2026-12-10)

The owner approved starting the XVPE split in both repositories at once:

- **XVPE owns the adapter contract** and the product host at
  `crates/apps/xvpe-mod-manager`.
- **This repository keeps only game/developer/publisher adapters** and their
  fixtures.
- The actual dependency edge is still gated: no path edge, no unpushed SHA, and
  no CI edge before `XVPE_DEPLOY_KEY` exists.

The XVPE-side program is
`f:/repos/xvpe/docs/plans/programs/mod-manager-adapter/README.md`; this file is
the manager-side progress record. Since the design pass of 2026-12-10, work
starts only as a written step: C1 to C4 and S3/S4 in the XVPE program README §8,
and M0 to M4 in `docs/plans/xvpe-migration-plan.md`.

## Progress 2026-12-10

XVPE now has these pushed increments:

- `crates/domains/game/xvpe-game-adapter` with `GameAdapter`, `GameDescriptor`,
  `GameVariant`, `DetectedInstall`, `SaveRoot`, `OnlineIntent`, `InstallProbe`
  and `AdapterError`, plus a fake-adapter/fake-file-system conformance suite.
- `crates/apps/xvpe-mod-manager` with the adapter registry, duplicate-id
  refusal, detection fan-out that keeps per-adapter errors beside successes,
  save-root/launch-argument dispatch by adapter id with unknown-adapter and
  adapter-refusal host errors, and an `xvpe-mod-manager` binary answering
  `adapters`, `detect`, `save-roots` and `launch`. Its linked-adapter list is
  empty until an adapter crate is pinned.
- `crates/mechanisms/storage/xvpe-record-journal` with the whole-record journal
  the manager's `Journal` becomes: one typed JSON record, `None` for a journal
  never written, a read bounded at `cap + 1` bytes, atomic replace, and a
  refused write that leaves the previous record intact.
- `crates/importers/xvpe-package-import` reads a package's own manifest into a
  neutral record (name, author, version, description, screenshot, homepage) for
  Fluffy `modinfo.ini`, Fabric `fabric.mod.json` and Forge/NeoForge
  `mods.toml`, refusing a malformed known format and treating an unknown
  format as no answer. `pack.mcmeta` remains.
- `crates/mechanisms/storage/xvpe-archive-path` holds the archive
  extraction-path preflight: traversal and absolute names refused, Windows
  device names/trailing dots/colons refused, and case-colliding entries refused
  before anything is extracted.
- `crates/mechanisms/storage/xvpe-archive` and
  `crates/backends/archive/xvpe-archive-backend-zip` list a zip's entries and
  read one entry under a caller-supplied cap, reporting names unchanged so the
  path preflight sees exactly what the archive holds. `pack.mcmeta` and
  extraction-to-disk remain.

The latest XVPE commit is `7bbd635699aaee014bc4e562ee30fc16787c89b8`. `cargo
test -p xvpe-game-adapter -p xvpe-mod-manager -p xvpe-record-journal
-p xvpe-package-import -p xvpe-archive-path -p xvpe-archive
-p xvpe-archive-backend-zip` (55 tests) and the matching clippy gate pass; the
`xvpe-file-system` family tests and its clippy gate pass as well. No pin or
dependency edge exists in this repository yet.

## Current gate evidence (measured 2026-12-10)

- `cdee2b3a8cc3016308ac772bdf413cadd417f79e` holds the v0 contract. It is
  no longer the pin candidate: the design pass (2026-12-10) changed the contract
  to v0.1 (XVPE program README §4), and Gate 0 pins the commit that lands
  correction C1.
- XVPE now has the first `xvpe-game-adapter` contract crate and its
  conformance suite, alongside the generic `xvpe-file-system`,
  `xvpe-record-log` and `xvpe-content-identity` contracts.
- No `XVPE_DEPLOY_KEY` is visible to this session, so the dependency edge
  remains uncommitted.
- Licensing/attribution remains deferred for the private phase.

## Parallel work split

### XVPE

1. Land the game-adapter contract (`crates/domains/game/xvpe-game-adapter`
   proposed) and its conformance kit. **Done.**
2. Port the manager's file-system implementation behind the canonical
   `xvpe-file-system` backend, preserving the retry envelope and copy
   permissions. **Done** on the XVPE side: extended-length paths, the manager's
   retry envelope (50 attempts, 10 ms apart), and canonical `Copy_File` with
   atomic publish and a best-effort permission carry.
3. Reimplement the whole-record journal over the canonical file-system
   contract; keep canonical append-only `FileRecordLog` for JSONL provenance
   only. **Done** in XVPE (`xvpe-record-journal`); the manager still calls its
   local crate until the dependency edge exists.
4. Adopt canonical content identity where this repository duplicates it; keep
   raw SHA-256 for external byte identities and content-store addresses.
   **Not started.**
5. Build the host with a fake adapter before any real adapter is wired.
   **Started**: registry and detection fan-out; CLI/UI remain.

### This repository

1. Feature-gate a quarantine seam and a dual-run parity harness, without a
   committed XVPE path or git edge.
2. Freeze golden fixtures for the existing atomic-write, record-log and
   content-identity behavior so the XVPE side has an executable contract.
3. Convert the first real adapter (GTA SA) only after the contract is reviewed
   and a clean pushed XVPE SHA exists; keep the old path selectable until the
   host proves parity.

## Pilot order

This is superseded by the phase order and entry rules in
`docs/plans/xvpe-migration-plan.md`. A generic domain moves only after the
contract family it calls lands (MM-D6). This record tracks progress; it does not
authorize work. Kept for history:

1. File-system atomic writes (smallest surface; every other mechanism uses it).
2. Whole-record journal and recovery.
3. Content identity and content store.
4. Package/archive composition.
5. Profile/environment composition.
6. Update/storefront and typed operations.
7. Experiments/research, runtime bridge, semantic-transformation framework,
   deployment engines.
8. Host and shell; then the one-time identity migration.

## Stop conditions

Do not commit a dependency edge until:

- `XVPE_DEPLOY_KEY` (or equivalent) is configured and branch-PR auth works;
- the pinned SHA is a full 40-hex commit on `origin/dev`;
- the adapter contract is reviewed against the existing XVPE host/domain
  surfaces;
- one quarantine crate owns the XVPE name and no path edge exists;
- `cargo check --locked` is stable in both repositories.

Until then, changes stay local, feature-gated or documentation-only.
