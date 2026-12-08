# Response to the December 7 review — current evidence

This page summarises what the repository now does against the review’s
section 10 priorities and section 11 assessment. It is a status map, not a new
claim of completion: every row links to code, commands or tests in the
repository.

## Section 9 objectives — current code evidence

| Objective | Current evidence |
|---|---|
| Multi-game mod manager | Six adapters, per-adapter strategy surface, conformance test, live read-only coverage for every installed game |
| Package composition | Compose plans, presets/mixing, load-order rules and patch layer (`compose`, `mix`, `load-order`, profile patches) |
| General package manager | Content-addressed library, import manifests, package metadata across ecosystems, `.wrap` export/import, foreign-manager adoption |
| Reproducible environments | Isolated builds by default, recipe digest + `environment verify --recipe`, game-version binding, profile-bundle source identities |
| Game state history | Labels/tags/revisions, file + semantic diffs, per-session save/money/mission progress and exit codes |
| Storefront client infrastructure | Nexus/GitHub/page/manual providers with confirmation/evidence, update cache/status/plans, `report provenance` |
| Mod development environment | `dev-link` status/drift, UI link/refresh/unlink, source folders never copied or removed |
| Semantic asset and save editors | Read-only GTA SA save inspector (checksum/name/money/missions) and VER2 IMG directory inspector; writing is out of scope |
| Game Research Harness | `experiment` records, verify/compare, JSON API, support-bundle artifacts |
| Input Lab integration | Provider contract, external artifact linking with hash verification, UI import/link actions |
| Emulator integration | Import-only provider with file/machine-state contract; binding/restore refusals and linked artifacts |
| XVPE-native runtime mods | `xvpe` provider contract and four reusable primitives crates; runtime itself is future work |
| Engine modernization | Future research; no code claim |
| Nomos integration | Library/API boundary and content-identity crate provide reusable seams; no direct integration yet |
| KWB integration | Future integration |
| Human-first AI assistance / Study Lab | Future consumers of the JSON API and experiment/provenance records |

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
| P2 | Extract infrastructure toward XVPE | Project-local `crates/sa-mod-manager-{content-identity,file-system,record-log,subprocess-execution}`; architecture guard test; JSON embedding API; library target. Renamed away from canonical `xvpe-*` names because XVPE's contracts differ; see `docs/architecture.md` XVPE boundary |
| P3 | Runtime bridge and experiment contracts | Capture-provider registry, import/bind/restore refusals, format-validated linked artifacts (canonical InputTrace wire shape; PCSX2 `.p2s` ZIP/version-marker validation), experiment specification vs record vs execution/attempts, `experiment verify/compare`, and a tested `saves runtime status/request/ingest` bridge protocol with PID+creation-time and heartbeat validation, manager-owned staging and tree-hash verification |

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
- **Transaction safety B (up from B−)** — the rollback, ownership, atomic-lock
  and retention gaps named in the review are closed: authenticated plan/artifact
  identity, per-item rollback identity before mutation, PID+creation-time
  ownership on end and recovery, fail-closed unknown ownership, atomic lock
  records and serialized root acquisition. Remaining risk is third-party
  provider write isolation, not manager recovery.
- **Environment isolation B−** — isolation is now the default (clone/copy, no
  hardlinks), with disk-space preflight and failure cleanup. USVFS existing-file
  write isolation remains a provider limitation and a licensing decision.
- **Reproducibility B+ (up from B)** — environment recipe, game-version binding
  and verification, profile-bundle source identities, experiment records with
  identity-only digests, verify/compare, linked-artifact rehashing. Experiment
  specifications (requested inputs) are now separate from the observed record,
  execution sessions and labelled attempts, and linked artifacts are
  format-validated (canonical InputTrace TOML/JSON shape, emulator state
  identity) before they can become evidence.
- **Internal architecture B− (up from C+)** — library + thin binary, four
  project-local crates (`sa-mod-manager-*`, deliberately not named after the
  different canonical XVPE contracts), enforced layer boundaries, and new
  bounded modules for operations, artifact validation, package browsing and the
  runtime bridge; zero-warning clippy workspace. The largest workspace/CLI
  files are still large.
- **XVPE extraction readiness B (up from B−)** — the manager inspected canonical
  XVPE `dev`: same-named crates there are contracts with different APIs, so the
  local primitives were renamed rather than left as incompatible namesakes. The
  JSON API, validated InputTrace adapter and experiment/parameter records are the
  current contribution surface; adopting XVPE contracts needs a backend and a
  foundation dependency, not a rename.
- **Actual gameplay validation — still incomplete, owner-gated.** The manager
  now records checkable evidence (exit code, save diff, semantic money/mission
  progress) but representative plays must be run by the owner.

## Remaining work and why it remains

| Category | Item |
|---|---|
| Genuinely unavailable dependency | A published XVPE contract/backend for InputTrace, replay or emulation that does not pull in an application shell. Canonical `InputTrace` is in an app crate; the manager validates its wire shape instead. KWB and Nomos expose no runtime API to call (KWB's preview pattern informed the operation digest). |
| Owner authorization | Representative gameplay sessions; live housekeeping mutations; USVFS licensing and the resulting write-isolation decision. |
| Unimplemented functionality | Network storefront discovery; extending the typed operation lifecycle from updates to install/rollback/storefront actions; per-game runtime hooks (the manager-side protocol exists and is tested, but no game is instrumented yet); engine-modernization research. |
| Deliberately deferred | RPF/VPP editing (OpenIV/tool territory); a full mission-attempt model (labelled revisions and experiment attempts exist); anti-cheat bypass or network blocking (refused by design). |

Specific open items:

- Storefront browsing across network providers (the local library/update index
  now browses) and broader AI operation coverage. The typed
  inspection/proposal/preview/validation/authorization/execution/verification
  lifecycle now covers update apply, batch rollback and library import
  (`operation propose-update`, `operation propose-rollback`,
  `operation propose-import`, `operation authorize`, `update apply --operation`,
  `update rollback-batch --operation`, `import --operation`); permanent
  deployment and storefront actions remain.
- Input Lab/XVPE-native runtime integration needs those projects to expose a
  stable import surface (the manager now validates the canonical InputTrace wire
  shape); the manager-side game runtime bridge now exists for a hook to use.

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
sa-mod-manager saves edit <GTASAsfN.b> --name "Derived" --money 100 --output <new-file>
sa-mod-manager saves artifact inspect <trace.toml> --provider input-lab
sa-mod-manager asset extract <gta3.img> <entry> --output <file>
sa-mod-manager asset replace <gta3.img> <entry> --payload <file> --output <derived.img>
sa-mod-manager asset remove <gta3.img> <entry> --output <derived.img>
sa-mod-manager asset verify <gta3.img>
sa-mod-manager package browse --query <text>
sa-mod-manager storefront browse <package-directory>
sa-mod-manager storefront install <package-directory> <package-id>
sa-mod-manager experiment spec --json
sa-mod-manager experiment design --file <design.json>
sa-mod-manager experiment bundle --output <directory>
sa-mod-manager experiment results --file <results.json>
sa-mod-manager operation propose-update <plan-id> --json
sa-mod-manager operation list --json
sa-mod-manager operation propose-import <package> --json
sa-mod-manager operation propose-patch <profile> <target> --file <patch.json>
sa-mod-manager operation apply-patch <op-id>
sa-mod-manager import <package> --operation <op-id>
sa-mod-manager operation propose-rollback <batch-id> --json
sa-mod-manager operation authorize <op-id> --digest <digest>
sa-mod-manager update apply <plan-id> --yes --operation <op-id>
sa-mod-manager update rollback-batch <batch-id> --yes --operation <op-id>
sa-mod-manager operation show <op-id>
sa-mod-manager saves runtime status --json
```
