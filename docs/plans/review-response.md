# Response to the December 7 review — current evidence

This page summarises what the repository now does against the review’s
section 10 priorities and section 11 assessment. It is a status map, not a new
claim of completion: every row links to code, commands or tests in the
repository.

## Section 10 priorities

| Priority | Item | Evidence |
|---|---|---|
| P0 | Save-session locking, process ownership, recovery | `workspace/transaction.rs` (process-aware locks, overlap checks), `workspace/save_session.rs` (game pid, durable states, idempotent capture, recovery matrix) |
| P0 | Stop calling hardlink environments write-isolated | Environment builds default to clone/copy with no hardlinks (`workspace/cow.rs`); `--hardlink` is explicit; docs/UI/gate report the real isolation state |
| P0 | Bind update plans to immutable artifacts | `update_apply.rs` plans carry URL/name/SHA-256/size and apply uses the plan, never a later cache |
| P0 | Journal update batches before mutation | Durable batch outline written before work; per-item writes; resumable `rollback-running` |
| P1 | Shared recoverable transaction state machine | `transaction::Journal`, process-aware lock primitives, typed save-session/batch/bootstrap states, interruption matrices (save sessions, update batches, native rollback, environment build) |
| P1 | Environment integrity and unexpected files | Verify checks base/overlay hashes, inventories unexpected files, `--hash-links`, recipe digest, `verify --recipe` |
| P1 | Online/offline isolation policy | Gate applies to native/environment/VFS launches; unverified offline games refuse; online-with-mods requires acknowledgement |
| P1 | Refresh real-game coverage | `docs/plans/coverage.md` 2026-12-08 read-only sweep across SA profiles and every installed game; doctor/gate have no false positives from the new checks |
| P2 | Consolidate content storage, history, provenance | `ContentStore` backs save sets, deployment backups and version snapshots; `report provenance`; version-history reconciliation |
| P2 | Extract infrastructure toward XVPE | `crates/xvpe-content-identity`, `xvpe-file-system`, `xvpe-record-log`, `xvpe-subprocess-execution`; architecture guard test; JSON embedding API; library target |
| P3 | Runtime bridge and experiment contracts | Capture-provider registry (save-file/runtime/emulator/input-lab/xvpe), import/bind/restore refusals, linked external artifacts, portable experiment records with machine-independent digest, `experiment verify/compare` |

## Section 11 assessment, with evidence and caveats

- **Package interpretation A / installation A− / updates A− / diagnostics A−** —
  unchanged strengths; diagnostics now also cover environment state, damaged
  version history, missing save objects/linked artifacts and the completion
  gate in the UI.
- **Save-management architecture A−** — revisions carry semantic GTA SA
  metadata, per-session progress and game exit codes; diffs show file and
  semantic progress; machine-state revisions are import-only and cannot be
  bound/restored as save files.
- **Multi-game support B+** — a conformance test asserts every adapter answers
  placement, save-location, snapshot/scan, bootstrap, runtime-log and variant
  strategies; live coverage includes all six adapters. Depth still varies by
  game (RPF/VPP editing stays manual by design).
- **Transaction safety B−** — interruption tests now cover every durable
  save-session state, native journal prefixes (including copy-before-line),
  update apply/rollback, version pruning and environment builds; remaining
  native journal format is append-only by design, not a missing recovery path.
- **Environment isolation B−** — isolation is now the default (clone/copy, no
  hardlinks), with disk-space preflight and failure cleanup. USVFS existing-file
  write isolation remains a provider limitation.
- **Reproducibility B** — environment recipe, game-version binding and
  verification, profile-bundle source identities, experiment records with
  identity-only digests, verify/compare, linked-artifact rehashing.
- **Internal architecture C+** — library + thin binary, four extracted crates,
  enforced layer boundaries, zero-warning clippy workspace.
- **XVPE extraction readiness B−** — the four named primitives are real crates
  with their own tests and no application dependency; the JSON API provides a
  narrow embedding boundary.
- **Actual gameplay validation — still incomplete, owner-gated.** The manager
  now records checkable evidence (exit code, save diff, semantic money/mission
  progress) but representative plays must be run by the owner.

## Remaining work requiring owner or external input

- Representative gameplay sessions and live housekeeping findings.
- Input Lab / XVPE-native runtime / engine-modernization integrations need the
  owning projects’ formats or APIs (the manager now has link/import contracts).
- Storefront browsing beyond update sources; semantic **write** editors
  (checksum recalculation and save mutation) are deliberately out of scope.
- USVFS licensing review and existing-file write isolation.
- Nomos, KWB, human-first AI assistance and Study Lab are consumer
  integrations; the JSON API and experiment/provenance records are the current
  interface.

## Verification commands

```powershell
cargo test --workspace --all-targets
cargo clippy --workspace --all-targets -- -D clippy::correctness -A clippy::style -A clippy::complexity
sa-mod-manager report gate <profile>
sa-mod-manager report provenance
sa-mod-manager experiment [profile] --json
sa-mod-manager experiment verify <record>
sa-mod-manager environment verify <profile> --recipe <sha256>
sa-mod-manager saves inspect <GTASAsfN.b>
```
