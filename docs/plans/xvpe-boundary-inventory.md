# XVPE boundary inventory

This is the Phase 0 module inventory for the repo split: XVPE owns generic
infrastructure and the product host; this repository retains only game, engine,
developer and publisher logic (the owner's layers, MM-D7 in the XVPE program
README). It is a classification, not a committed file move. When a module moves
is decided by the plan's phase and entry rules (`docs/plans/xvpe-migration-plan.md`):
a module that calls the game layer moves only after its contract family (G1 to
G6) lands. Revised 2026-12-10 to classify every module the first revision left
out.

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
| Ecosystem manifest readers in `src/parsing/package_metadata.rs` (Fabric, Forge/NeoForge, Fluffy `modinfo.ini`) and Bethesda plugin headers | A game's or engine's mod-ecosystem format (MM-D7); registered through G1's reader contract. The XVPE copies landed early are frozen (C4) |
| Engine/developer crates (for example RAGE for GTA IV and V) | Logic two games share, written once (MM-D7, step M4) |
| Game-specific fixtures/tests | Saves, IMG/RPF/VPP, profiles, bootstrap, versions, legacy identities (M0) |
| Game-specific UI content/actions | Only the content rendered through the host's adapter surface |

## Moves to XVPE (generic mechanisms/contracts)

| Area | Target |
|---|---|
| `crates/sa-mod-manager-{content-identity,file-system,record-log}` | Existing XVPE contracts/backends; the whole-record journal is `xvpe-record-journal` |
| `src/platform/process.rs` (`Tool`) | XVPE byte-stream process session, once it exists (MM-D11); deleted, never moved into an adapter |
| `src/reporting/atomic.rs`, `files.rs`, JSON/text helpers | XVPE file-system/content mechanisms |
| `src/workspace/transaction.rs` | XVPE transaction/journal/locking mechanism (Phase 1; no game references) |
| `src/parsing/documents.rs`, `readme_markers.rs`, `src/workspace/readme_scan.rs` | XVPE document reading (MM-D8); per-game phrases and paths are G2 data |
| `src/workspace/import.rs`, `foreign.rs`, `external_order.rs`, `vortex.rs`, `src/parsing/loot.rs` | XVPE importers of other tools' state (MM-D9); `vortex.rs`'s game references become G1/G2 data |
| `src/workspace/emulator.rs` | XVPE runtime bridge (Phase 2.6; no game references) |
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
| `src/parsing/{archive*,package*,config,version,text_encoding}` generic parsing | XVPE package/format mechanisms; game formats and ecosystem manifest readers stay adapter-side |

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
  GTA save semantic extraction. Measured 2026-12-10: neither calls the game
  layer directly (0 and 2 references), so `save_sets` moves in Phase 2.1.
- `save_session.rs` — the session state machine plus GTA and Saints Row save
  semantics (2,850 lines); after G3, not in Phase 1.
- `online_policy.rs` — the online guard is a first-class generic policy (owner,
  2026-12-02); the per-game facts are G5 data and `OnlineIntent` in the
  contract.
- `analysis`/`build` planning — generic package composition plus game install
  roots, load-order and placement rules. The owner wants general load-order
  tools, so the load-order and conflict engines are XVPE's and the per-game
  rules are G2 data.

Each split needs its contract family (G1 to G6, XVPE program README §6) and tests
before code moves.

## Target repositories

- **XVPE:**
  - mechanisms/contracts/backends and generic domains;
  - the product host at `crates/apps/xvpe-mod-manager` (owner-approved
    2026-12-10);
  - the adapter package schema and the host's package loading (MM-D19; the
    composition root of MM-D1 was withdrawn 2026-12-12);
  - the adapter contract.
- **This repository:**
  - adapter crates for GTA SA, GTA IV/EFLC, GTA V and Saints Row
    2/3/Remastered; GTA III and Vice City come later, after the GTA and Saints
    Row phases;
  - engine/developer crates and ecosystem manifest readers;
  - shared adapter fixtures and game-format editors.

## Order

The steps (M0 to M4 here; C1 to C4 and S3/S4 in XVPE) and their order are in
`docs/plans/xvpe-migration-plan.md` and the XVPE program README §8. This file
only classifies.
