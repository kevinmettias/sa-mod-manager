# Canonical XVPE integration

This page records the contract-by-contract comparison behind the current
project-local primitives. The adopted target boundary is broader: XVPE owns all
generic infrastructure and the product host; this repository retains only
game/developer/publisher adapters. The gated plan is
`docs/plans/xvpe-migration-plan.md`. Licensing is deferred for the private phase
and is not a gate. Until Gate 0 closes, the local crates remain and no XVPE
dependency edge is added. This comparison predates that plan. Where they
disagree, the plan wins.

## Local versus canonical

| Concern | Manager crate (project-local) | Canonical XVPE | Semantic difference |
|---|---|---|---|
| Content identity | `sa-mod-manager-content-identity`: file/bytes SHA-256 and a sorted tree digest | `crates/foundations/contracts/xvpe-content-identity`: tagged, named-field derivations shared with KWB and Nomos | The manager's strings are not interchangeable with a canonical `Derivation` identity. Adopting it would change every stored package/save identity and needs a migration, not a rename. |
| File system | `sa-mod-manager-file-system`: concrete atomic write/copy helpers | `crates/mechanisms/storage/xvpe-file-system`: a trait plus system/memory backends | The manager's helpers are an implementation of one backend's job, not the contract. The canonical backend already covers temporary-then-rename, synchronization, failed-rename cleanup and transient Windows sharing. |
| Record log | `sa-mod-manager-record-log`: whole-record JSON journal with atomic replace | `crates/mechanisms/storage/xvpe-record-log`: append-only one-line records over the file-system contract | These are different durability models. The manager's journals deliberately rewrite a whole typed record per transition; canonical record-log appends and reports a torn last line. XVPE gained the whole-record model separately on 2026-12-10 as `xvpe-record-journal`. |
| Subprocess | `Tool` builder in `crates/sa-mod-manager-engine/src/platform/process.rs` (the `sa-mod-manager-subprocess-execution` crate was dissolved 2026-12-10) | `crates/mechanisms/xvpe-subprocess-execution`: invocation strategy contract and backends | The manager builder is a concrete launcher, not the strategy contract. Canonical sessions stream lines; `Tool` streams raw 7-Zip bytes and launches without a console window (MM-D11 in the XVPE program README). |

The local crate names were changed from `xvpe-*` to `sa-mod-manager-*` because
maintaining a different meaning under a canonical name is worse than keeping a
separate name visible.

## What the manager can contribute

Not every contribution is code; the manager's requirements are evidence about a
consumer that canonical XVPE does not yet have.

1. **Windows replacement behavior.** The manager independently arrived at the
   same failure mode canonical `xvpe-file-system-backend-system` documents
   (transient `ACCESS_DENIED`/`SHARING_VIOLATION` when a scanner or game holds a
   config). Its retry-and-clean-staging behavior is a second implementation and
   a regression test for that backend's contract.
2. **Third-party state container validation.** PCSX2 `.p2s` is a ZIP with the
   `PCSX2 Savestate Version.id` entry. This is an importer-level format adapter,
   not an emulation core; it could live as an XVPE importer or a manager-side
   adapter without changing `xvpe-emulation-contract`.
3. **Save/asset transformation contracts.** GTA SA save framing and VER2 IMG
   rebuild/extract/replace/remove/verify are domain transformations with
   lossless round-trip, derived-only output and independent verification. They
   could become reference implementations for a future domain importer/editor
   split.
4. **Operation lifecycle evidence.** The proposal/authorization/execution/
   verification record follows KWB's preview-bound-to-exact-snapshot pattern and
   could inform the future storefront's typed operations.

## Migration path (superseded)

*Superseded on 2026-12-08 by the repository split in
`docs/plans/xvpe-migration-plan.md`. The manager no longer adopts contracts
piecemeal behind its own adapter traits. Kept as the earlier reasoning.*

The manager should adopt canonical contracts when it can depend on them without
pulling an application shell or a workspace-only path dependency:

1. Introduce a narrow adapter trait in the manager for file access and journal
   append, keeping current behavior as the initial implementation.
2. Add an optional feature that binds the canonical contract/backend once XVPE
   exposes a stable, consumable dependency (published crate or a git dependency
   that does not require the whole workspace).
3. Migrate call sites behind the adapter; keep stored identities stable until a
   deliberate, tested identity migration.
4. Remove the project-local implementation only after the adapter proves
   behaviorally equivalent on the manager's crash and concurrency suites.

Until then, the project-local crates are explicitly transitional, not claimed as
XVPE integration.

## Known blockers

- Canonical contracts are `no_std`/foundation crates and the implementations are
  workspace-only (`publish = false`); a path dependency would bind the manager to
  a local XVPE checkout.
- The canonical content identity is a different derivation, so adopting it is a
  data migration across package, save-set and experiment identities.
- Canonical record-log is append-only while the manager's journals are
  whole-record state; replacing one with the other changes the recovery model and
  needs an interruption suite.
