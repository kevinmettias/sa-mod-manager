# XVPE boundary inventory

This is the Phase 0 module inventory for the repo split: XVPE owns generic
infrastructure and the product host; this repository retains only game,
developer and publisher logic. It is a classification, not a committed file
move. The full implementation plan is in `docs/plans/xvpe-migration-plan.md`;
licensing is deferred for the private phase, while cross-repository access and
the adapter contract are the current Gate 0 decisions.

## This repository keeps

| Area | Why it stays |
|---|---|
| `src/game.rs`, `src/game_parts/`, game adapter strategy modules | Executable names, variants, install detection, game-version detection |
| `src/workspace/game_parts/` | Per-adapter launch/save/placement strategies |
| `src/workspace/save_inspect.rs` | GTA SA save layout, checksum, semantic fields |
| `src/workspace/asset_inspect.rs` | GTA SA VER2 IMG layout and transformations |
| `src/workspace/bootstrap*.rs` game data | ModLoader/CLEO/runtime-layer file conventions |
| `src/workspace/cleo_deps_parts/`, `special_k.rs` | CLEO and SA ecosystem diagnostics |
| `src/workspace/modloader_priority.rs`, `modloader*` | ModLoader ecosystem conventions |
| `src/workspace/game_compat.rs`, `src/workspace/compatibility*` | Per-game compatibility and catalogs |
| `src/planning` game rules | Placement, load order and conflict semantics per adapter |
| Game-specific fixtures/tests | Saves, IMG/RPF/VPP, profiles, bootstrap, versions |
| Game-specific UI content/actions | Only the content rendered through the host's adapter surface |

## Moves to XVPE (generic mechanisms/contracts)

| Area | Target |
|---|---|
| `crates/sa-mod-manager-{content-identity,file-system,record-log,subprocess-execution}` | Existing XVPE contracts/backends |
| `src/reporting/atomic.rs`, `files.rs`, JSON/text helpers | XVPE file-system/content mechanisms |
| `src/workspace/transaction.rs`, `save_session` state machine | XVPE transaction/journal/locking mechanism |
| `src/workspace/content_identity.rs`, `content_store.rs`, `provenance.rs` | XVPE identity/content-store mechanisms (raw SHA retained where external) |
| `src/workspace/save_sets.rs` | XVPE generic save-history/content-store domain, with game metadata via adapter |
| `src/workspace/experiment.rs` | XVPE research contracts (environment/experiment/execution/evidence) |
| `src/workspace/operation.rs` | XVPE typed-operation lifecycle |
| `src/workspace/runtime_bridge.rs` | XVPE cooperative runtime-bridge mechanism; game save roots stay adapter-side |
| `src/workspace/storefront.rs`, `update_*`, `dependencies.rs` | XVPE provider/storefront contracts; game domains/metadata adapter-side |
| `src/workspace/cow.rs`, `vfs_*`, deployment engines | XVPE deployment mechanisms; game placement rules adapter-side |
| `src/workspace/preflight.rs`, `completion_gate.rs`, `doctor.rs` frameworks | XVPE generic gates/diagnostics; game checks adapter-side |
| `src/workspace/trash.rs`, `gc.rs`, retention | XVPE generic state retention |
| `src/workspace/profiles_parts/`, profile bundle/patch machinery | XVPE profile/config mechanism; game config targets adapter-side |
| `src/model/{profile,package,install,rules}` generic types | XVPE contracts; game-specific target kinds remain adapter |
| `src/parsing/{archive*,package*,config,version,text_encoding}` generic parsing | XVPE package/format mechanisms; game formats adapter |

## Moves to the XVPE product host

| Area | Target |
|---|---|
| `src/main.rs`, `src/lib.rs` composition, `src/cli_parts/`, `src/ui/` shell | XVPE mod-manager host (CLI/UI/orchestration) |
| `src/settings_parts/` generic settings UI/CLI | Host, unless a setting names a game |
| Generic support-bundle/reporting/status presentation | Host |
| Adapter registry/composition | Host consumes adapter crates via a contract |

## Split modules requiring deliberate design

These are not safe to classify file-by-file:

- `compat.rs` — generic conflict/engine plus GTA-specific rule data.
- `bootstrap.rs` / `bootstrap_install.rs` — reversible install mechanism
  (generic) plus game-specific file catalog.
- `doctor.rs` / `completion_gate.rs` — generic report/finding framework plus
  game-specific checks and requirements.
- `game_launch.rs` — process launch mechanism (generic) plus game executable
  paths/variants.
- `steam.rs` — Steam/Workshop platform mechanics (generic provider) plus game
  app-id/domain mapping (adapter).
- `save_sets.rs`/`experiment.rs` — generic history/evidence contracts plus
  GTA save semantic extraction.
- `analysis`/`build` planning — generic package composition plus game install
  roots, load-order and placement rules.

Each split needs an adapter seam and tests before code moves.

## Target repositories

- **XVPE:** mechanisms/contracts/backends, generic domains, product host
  (`crates/apps/xvpe-mod-manager` proposed), adapter contract.
- **This repository:** adapter crates for GTA SA, GTA IV/EFLC, GTA V, Saints
  Row 2/3/Remastered, shared adapter fixtures and game-format editors.

## First implementation steps after Gate 0

1. Approve the adapter contract and host location in XVPE.
2. Extract the shared primitives and transaction mechanism.
3. Extract one generic domain end-to-end with tests (recommended: content
   store/provenance) to prove the seam before moving the rest.
4. Build the host with a fake adapter, then with GTA SA.
5. Convert the remaining adapters and migrate identities once.
