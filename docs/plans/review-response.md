# Response to the December 8 review — current evidence

This page summarises what the repository now does against the review’s
priorities and maturity table. It is a status map, not a claim of completion:
every row points at code, commands or tests, and the remaining section labels
what is unimplemented versus owner-dependent.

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
| Semantic asset and save editors | Derived-only GTA SA save editor (strict block framing, bounded name/money, checksum recomputation, independent reopen) and VER2 IMG extract/replace/add/remove/verify; originals are never written |
| Game Research Harness | Environment vs experiment specification, operator design, execution session, results/evidence, content-derived save identity and retained `experiment bundle` manifests |
| Input Lab integration | Canonical InputTrace wire-shape validation (including XVPE’s nanosecond-string `Duration`), linked-artifact hashing and experiment association; `saves replay` turns a validated trace into a deterministic ordered event stream with a stable replay digest and, with `--simulate`, applies every event to a deterministic input-state model (held buttons from press/release phases, latest sticks, triggers, pointer and clicks), reporting unresolved arrivals rather than guessing them; it still does not inject input into a live game |
| Emulator integration | PCSX2 `.p2s` ZIP/version-marker validation, recorded state version, memory-entry inventory and manager-derived layout hash, single-file machine-state import, and core/image/config context sidecar; a registered emulator profile launches a validated state, passing `{state}` when the emulator accepts it, and records an emulator session with the state hash. A test starts a real process (the Windows command interpreter as the fixture emulator) with the expanded state argument and asserts the state path reached it, so the spawn path is exercised rather than only the dry run; no core interpretation or automatic restore |
| XVPE-native runtime mods | Manager-side runtime bridge protocol (PID+creation time, heartbeat, manager-owned staging, response path/hash checks); per-game hooks remain unimplemented |
| Engine modernization | Research scope plus read-only `engine inspect` capability report (bitness/LAA/subsystem/renderer/loader evidence); no renderer replacement claim |
| Nomos integration | Nomos investigated as a Go standards/conformance toolchain, not a runtime API; no fabricated dependency |
| KWB integration | KWB preview-bound-to-snapshot pattern investigated and reflected in operation digests; no runtime dependency yet |
| Human-first AI assistance / Study Lab | Typed inspection/proposal/authorization/execution/verification operations and experiment/evidence artifacts are the consumer surface |

## Section 10 priorities

| Priority | Item | Evidence |
|---|---|---|
| P0 | Save-session locking, process ownership, recovery | `workspace/transaction.rs` (process-aware locks, overlap checks), `workspace/save_session.rs` (game pid, durable states, idempotent capture, recovery matrix) |
| P0 | Stop calling hardlink environments write-isolated | Environment builds default to clone/copy with no hardlinks (`workspace/cow.rs`); `--hardlink` is explicit; docs/UI/gate report the real isolation state |
| P0 | Bind update plans to immutable artifacts | Plans carry URL/name/SHA-256/size; apply uses the plan, rejects local archives that mismatch a planned digest, and skips unverified items |
| P0 | Journal update batches before mutation | Durable batch outline written before work; per-item rollback identity and archive digest persisted before mutation; resumable `rollback-running` |
| P1 | Shared recoverable transaction state machine | `transaction::Journal`, process-aware lock primitives, typed save-session/batch/bootstrap states, interruption matrices (save sessions, update batches, native rollback, environment build) |
| P1 | Environment integrity and unexpected files | Verify checks base/overlay hashes, inventories unexpected files, blocks unsafe executable content, `--hash-links`, recipe digest, `verify --recipe` |
| P1 | Online/offline isolation policy | Gate applies to native/environment/VFS launches; unverified offline games refuse; readiness distinguishes verified-clean, authorized-offline, risk-acknowledged and unknown |
| P1 | Refresh real-game coverage | `docs/plans/coverage.md` 2026-12-08 read-only sweep across SA profiles and every installed game; doctor/gate have no false positives from the new checks |
| P2 | Consolidate content storage, history, provenance | `ContentStore` backs save sets, deployment backups and version snapshots; `report provenance`; version-history reconciliation |
| P2 | Extract infrastructure toward XVPE | Project-local `crates/sa-mod-manager-{content-identity,file-system,record-log,subprocess-execution}`; architecture guard test; JSON embedding API; library target. Renamed away from canonical `xvpe-*` names because XVPE's contracts differ; see `docs/architecture.md` XVPE boundary |
| P3 | Runtime bridge and experiment contracts | Capture-provider registry, import/bind/restore refusals, format-validated linked artifacts (canonical InputTrace wire shape; PCSX2 `.p2s` ZIP/version-marker validation and context sidecar), environment vs experiment specification vs execution/results/evidence, operator design, content-derived save identity, retained bundles, `experiment verify/compare`, and a tested `saves runtime status/request/ingest` bridge protocol |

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
  game. A package strategy can replace entries in IMG, RPF and `.vpp_pc` archives;
  encrypted RPF and compressed or condensed `.vpp_pc` files are refused, and no
  shipped package selects such a strategy yet.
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
| Unimplemented functionality | In-game/machine-state instrumentation beyond the cooperative external `runtime-hook`; engine-modernization implementation (research scope is in `docs/plans/engine-modernization.md`). The storefront covers local browse/install, GitHub/Nexus search, resolve, verified fetch, acquire, and a persisted catalog; permanent deployment and update/rollback/import/patch operations are wrapped. |
| Deliberately deferred | Writing encrypted RPF and compressed or condensed `.vpp_pc` archives (OpenIV/tool territory; plain ones can be edited); a full mission-attempt model (labelled revisions and experiment attempts exist); anti-cheat bypass or network blocking (refused by design). |

Specific open items:

- In-game instrumentation or guest machine-state capture. The manager-side
  bridge and cooperative external `runtime-hook` are implemented and tested;
  injection/content hooks are per-game and require live game validation.
- Actual canonical XVPE dependency adoption: the local primitives are renamed and
  documented in `docs/plans/xvpe-integration.md`, but the canonical contracts are
  workspace-only and changing content-identity semantics is a data migration.
- Input trace replay is a manager-side consumer: `saves replay` orders the
  stream, and `--simulate` applies it to a deterministic input-state model
  (held buttons, axes, pointer, clicks). Injecting that stream into a live game
  or Input Lab host still needs a stable XVPE execution surface. The manager
  does not claim game input injection.
- Engine modernization is research-scoped in `docs/plans/engine-modernization.md`;
  no renderer/engine replacement is claimed.

## Operational storage

Environment rebuilds previously accumulated every previous copy-on-write tree in
trash. `environment_trash_keep` (default 1) now prunes older `cow` batches only
after a rebuild or delete has completed successfully; a failed build leaves the
previous tree restorable. `trash empty --yes` reclaims existing trash. The
measured area costs and the incremental/ReFS/VFS design comparison are in
`docs/environment-storage.md`.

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
sa-mod-manager storefront search <query>
sa-mod-manager storefront search --nexus <game-domain> <query>
sa-mod-manager storefront resolve --github owner/repo
sa-mod-manager storefront fetch --github owner/repo --output <file>
sa-mod-manager storefront acquire --github owner/repo --output <file>
sa-mod-manager storefront catalog --query <text>
sa-mod-manager experiment spec --json
sa-mod-manager experiment design --file <design.json>
sa-mod-manager experiment bundle --output <directory>
sa-mod-manager experiment results --file <results.json>
sa-mod-manager operation propose-update <plan-id> --json
sa-mod-manager operation list --json
sa-mod-manager operation propose-import <package> --json
sa-mod-manager operation propose-deploy <package> --json
sa-mod-manager install <package> --permanent --operation <op-id>
sa-mod-manager operation propose-patch <profile> <target> --file <patch.json>
sa-mod-manager operation apply-patch <op-id>
sa-mod-manager import <package> --operation <op-id>
sa-mod-manager operation propose-rollback <batch-id> --json
sa-mod-manager operation authorize <op-id> --digest <digest>
sa-mod-manager update apply <plan-id> --yes --operation <op-id>
sa-mod-manager update rollback-batch <batch-id> --yes --operation <op-id>
sa-mod-manager operation show <op-id>
sa-mod-manager saves runtime status --json
sa-mod-manager runtime-hook --adapter gta-sa --pid <pid> --save-root <path> --once
sa-mod-manager engine inspect --json
```
