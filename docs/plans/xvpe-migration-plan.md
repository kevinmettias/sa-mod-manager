# XVPE migration implementation plan

Status: approved, private phase; parallel bootstrap started 2026-12-10; design
pass 2026-12-10 (this revision); Gate 0 still open.

Status update 2026-12-18: the MM-D18 package shape is in place ahead of Phase 4.
The package contract now covers 20 capability files (game metadata, discovery,
placement, components, variants, deployment, conflicts, load-order, saves,
bootstrap, launch, diagnostics, compatibility, hazards, readme, adopt,
save-layout, progress, world-map and codecs). The six game packages load only
shared engine/developer/runtime packages with version-ranged dependencies
(`rockstar-update-overlay`, `rockstar-launcher`, `rockstar-profile-saves`,
`patch-payloads`, `openiv-payloads`, `rage-asset-families`, `volition-vpp`,
`volition-loose-placement`, `sr3-save-names`), and dependency packages
contribute additive capability data through `PackageSet::resolved`. A fictional
seventh-game package is accepted end-to-end by the compiled binary without host
changes (`docs/plans/architecture-review-2026-12-18.md`). External executable
codec modules run in the host's WebAssembly sandbox; the physical repository
split remains open.

Where the authority lies:

- This file is the authority for phases, gates and order.
- The XVPE program README is the authority for the contract, the host, how the
  host loads adapters, and the package layer: design decisions MM-D1 to MM-D11,
  MM-D14 to MM-D17, MM-D19 to MM-D22 and MM-D23 to MM-D26, and corrections C1
  to C4. It is `f:/repos/xvpe/docs/plans/programs/mod-manager-adapter/README.md`.
- MM-D12, MM-D13 and MM-D18 are this file's.
- Steps M5 to M24 (save layouts, raw view, completion, world maps) are
  specified in full in `docs/plans/save-progress-map.md`; the Saints Row 2
  facts are in `docs/formats/saints-row-2-save.md` and
  `docs/formats/saints-row-2-packfiles.md`.
- The decision record is `docs/plans/xvpe-migration.md`; the module
  classification is `docs/plans/xvpe-boundary-inventory.md`; the progress
  record is `docs/plans/xvpe-parallel-bootstrap.md`.

**Roles.** A design pass decides meaning and audits. An implementation pass
builds exactly the steps written here and in the XVPE program README §8, and
decides nothing they leave open. A question a step does not answer stops the
step and is reported. Work that is not a written step is not started.

## Owner intent this plan serves

These come from the owner's own conversation turns (times UTC). The XVPE program
README §1 records them with their quotes.

- The manager should be usable for real play soon. Other games wait until the
  GTA and Saints Row phases finish (2026-12-02). This is MM-D12 below.
- Its long-term role is a general package manager on XVPE that supports games,
  including non-XVPE games, through adapters (2026-07-30 to 2026-10-29). See
  MM-D10.
- Logic is placed at its layer: one mod, game, engine or developer; game mods in
  general; packages in general. Nothing is hard-coded for one mod (2026-12-02).
  See MM-D6 and MM-D7.
- Readme and document reading is shared in XVPE (2026-12-04). See MM-D8.
- "The package manager will be free" (2026-07-31). Licensing stays deferred;
  this statement is an input to that decision.
- Game and engine logic stays out of XVPE, because it "can expand unboundedly".
  Ideally each game gets its own repository, with shared repositories for what a
  developer's games or one engine share. XVPE holds what the platform uses and
  infrastructure the adapter repositories share (2026-12-12). See MM-D14 in the
  XVPE program README, and MM-D18 below.
- Adapters are plugins: "we dont want to have to update each adapter every time
  the mod manager updates unless its a major api change, and even then we
  should allow for backwards compatibility" (2026-12-12). See MM-D19 and MM-D20
  in the XVPE program README.
- Efficient, but not at the cost of what matters more in a mod manager, because
  it "isnt hard runtime hot path". It is also the "jump of point for a more
  general package and asset management system for xvpe", so it follows all of
  XVPE's requirements, design philosophy and compositional flexibility
  (2026-12-12). See MM-D21 and MM-D22 in the XVPE program README.

## Target boundary

- **XVPE:** all generic infrastructure and the product host: contracts,
  mechanisms, backends, the transaction/journal engine, content identity and
  store, package/archive composition, the profile/environment engine,
  update/storefront providers, typed operations, experiment/research contracts,
  the runtime bridge, the semantic-transformation framework, deployment engines,
  document reading, importers of other tools' state, CLI/UI/orchestration, and
  the adapter package schema the host loads (MM-D19).
- **This repository:** game, engine, developer and publisher adapters only,
  until they split into one repository per game and shared developer and engine
  repositories (MM-D14, MM-D18):
  - GTA SA/IV/V and Saints Row adapters, plus engine or developer crates where
    two games share logic;
  - save locations/formats, install/placement/load-order data, version
    detection, ModLoader/CLEO/bootstrap specifics;
  - ecosystem manifest readers and compatibility catalogs;
  - the readme phrasing, folder vocabulary and construction layers of its
    games, engines, developers and mods (MM-D16, MM-D17);
  - game fixtures.
- Adapters are versioned packages the XVPE host loads, not crates it links
  (MM-D19): data first, with code later only as a sandboxed module. Each package
  declares the contract version it was written for, and the host keeps loading
  older ones (MM-D20). An adapter needs only the published package schema and
  the host's checker, never XVPE source. XVPE's main workspace never names this
  repository, and the host never lives in an adapter.

## MM-D12. A usable product at every step

The owner wants this used for real play soon (2026-12-02), so no phase may leave
the owner without a working manager.

- This repository's binary keeps shipping until the composed XVPE product passes
  the host+adapter end-to-end suite for every supported game: read-only real
  installs, profile/state round-trip, and launch with the online guard. Until
  then its behaviour for GTA SA/IV/V and Saints Row does not change.
- That switch is Phase 3's exit gate, not its start.
- Every per-surface flag defaults to the existing path until that surface's
  parity gate passes.

## MM-D18. Package boundaries now are repository boundaries later

The owner's target (2026-12-12; MM-D14) is one repository per game, with shared
repositories for a developer or an engine. This repository holds every adapter
until Phase 6, so the adapter packages (MM-D19) that M3 and M4 create are shaped
as those repositories now:

- one package per game, and one per shared engine or developer, each in its own
  directory;
- a game package depends only on its engine and developer packages, by version
  range, never on another game's package;
- a shared package never depends on a game package;
- each package carries its own fixtures and golden identities (M0's values,
  divided by adapter).

A dependency guard in this repository's CI refuses a dependency that breaks
these rules. Phase 6 then moves package directories and changes nothing in them.

## Gate 0 - access, adapter contract

Since 2026-12-12, Gate 0 governs only this repository's own binary while it
links XVPE crates during Phases 1 and 2. Adapter packages need no XVPE edge
(MM-D19).

- Licensing/attribution deferred for the private phase; resolve before any
  public release.
- Private cross-repository access and CI authentication (`XVPE_DEPLOY_KEY`)
  configured before committing a dependency edge.
- Contract v0.1 (XVPE program README §4, correction C1) landed. Its commit, not
  the v0 commit `cdee2b3a8cc3016308ac772bdf413cadd417f79e`, is the pin, because
  MM-D2, MM-D3 and MM-D5 change the v0 shape.
- Whole-repository git dependency pinned to one full 40-hex SHA on `origin/dev`;
  no path edges; one quarantine crate names XVPE; never a dirty checkout.
- Gate: stable `cargo check --locked --features xvpe-canonical`; graph contains
  no XVPE application-shell/UI crate; branch-PR auth works.

## Manager-side steps

- **M0 - golden identity fixtures. Ready now; needs no XVPE edge.** MM-D4 and
  XVPE's content-identity adoption both need the values this repository has
  already written, frozen before anything moves.
  - *Territory:* `tests/fixtures/identity/legacy-identities.json` (new); the
    existing `#[cfg(test)] mod tests` blocks of `src/game.rs` and
    `src/workspace/cow.rs`; `crates/sa-mod-manager-content-identity/tests/golden.rs`
    (new). `install_id` and `current_game_version` are private, so their tests
    must live in their own modules.
  - *Required:*
    - The JSON file holds fixed inputs and the values current code produces for
      them, written once as literals:
      - the install id for every adapter (reached through
        `discover_install_at` over a fixture tree);
      - the environment version key (`current_game_version`), with every
        optional part present and absent;
      - `sha256_file`, `sha256_bytes` and `tree_digest`.
    - Tests named `golden_identity_*` compare the code's output with the file.
      There is at least one per value kind, so a filter cannot match zero tests.
    - The file is the fixture the XVPE host's legacy-identity check reads later
      (MM-D4).
  - *Forbidden:* editing anything outside a `#[cfg(test)]` block or the new
    files; computing an expected value at test time.
  - *Predicate:* `cargo test --lib golden_identity_` (it must report a nonzero
    count); `cargo test -p sa-mod-manager-content-identity --test golden`.
- **M1 - golden format fixtures** for atomic-write outcomes and the
  whole-record journal's bytes, which the XVPE side must reproduce (the
  bootstrap record's item 2).
- **M2 - quarantine crate and dual-run harness** behind `xvpe-canonical`.
  Waits on Gate 0.
- **M3 - the GTA SA adapter package** (data, MM-D19), with golden fixtures for
  install layouts, variants, save roots and launch decisions, and passing the
  host's `adapter check` at the contract version it declares. Waits on the
  package schema (the XVPE program's S5), not on Gate 0.
- **M4 - engine and developer packages** (for example RAGE for GTA IV and V),
  created when a second adapter would otherwise duplicate data (MM-D7). With M3
  they follow MM-D18, and M4 adds its dependency guard.
- **M5 to M24 - save layouts, raw view, completion and world maps**
  (MM-D23 to MM-D26). They need no XVPE edge and do not wait on S5:
  they write `packages/<game>/` in the MM-D18 shape with a `contract =
  "1.0-draft"` envelope that S5 and S6 later replace, and keep the generic
  engines in `src/capabilities/` for Phase 2 to move. Full territory,
  requirements, prohibitions and predicates are in
  `docs/plans/save-progress-map.md`:
  - M5 package loading and the boundary guard;
  - M6 the save-layout interpreter and checksum family;
  - M7 GTA SA's save layout as data, at parity with the Rust reader;
  - M8 Saints Row 2's save layout, view and safe edits;
  - M9 the raw view;
  - M10 the progress engine and GTA SA's checklist;
  - M11 the world map and save sync;
  - M12 Saints Row 2's codecs, checklist and map;
  - M13 GTA IV and GTA V save research (documents only);
  - M14 to M18, from the 2026-12-15 audit (M5 to M13 committed, green on
    synthetic data, failing on the owner's real data): Saints Row 2's codecs
    on the real formats, GTA SA's layout at parity on real saves, saves routing
    by format, shipping and finding the packages, and end-to-end acceptance on
    the owner's data. They come before any new game or feature, and a step is
    done only when its real-data check passes;
  - M19 to M24, from the 2026-12-16 review (M14, M15 and M17 verified; M16
    and M18 open; GTA IV, GTA V and Saints Row 3 packages landed without a
    step): one default save and live sync, the app's Saves panel for every
    package game, an IGN-style Map view with calibration, Saints Row 2's
    progress state and GTA SA's true 100% (both mapped with the owner in
    game), and GTA IV and GTA V maps (research first).

  Launch and deployment reach the packages through M3 and M4; the owner
  confirmed on 2026-12-14 that everything game-specific, launch and deployment
  included, belongs in the adapter packages.

## Phase 1 - shared primitives and transaction substrate

Scope:

- **file system:** canonical `SystemFileSystem` behind
  `write_text_atomic`/`write_bytes_atomic`/`copy_file_atomic`; preserve manager
  retry envelope and copy permissions; recognize `.xvpe-replace-*.tmp` debris.
  XVPE side done 2026-12-10: extended-length paths, the 50 × 10 ms retry
  envelope, and canonical `Copy_File` with atomic publish and permission carry.
- **record journal:** reimplement whole-record `Journal` over canonical file
  system; do not replace state journals with append-only records. Use canonical
  `FileRecordLog` only for append-only JSONL provenance. XVPE side landed
  2026-12-10 as `crates/mechanisms/storage/xvpe-record-journal`; this
  repository keeps calling its local crate until the dependency edge exists.
- **content identity:** canonical derivation; retain raw SHA-256 where it is an
  external byte identity (provider hashes, per-file manifests, content-store
  names, path fingerprints, cache keys). Waits on M0.
- **transaction:** `src/workspace/transaction.rs` (515 lines, no game
  references, measured 2026-12-10) moves to XVPE.
- **Not Phase 1:** `save_session.rs` (2,850 lines) carries GTA and Saints Row
  save semantics. It moves after contract family G3.
- **Subprocess:** `Tool` (`src/platform/process.rs`) stays until XVPE has the
  byte-stream process session (MM-D11). Buffered text-output sites may use
  canonical `ProcessLauncherStrategy` earlier.

Tests: unit, contract conformance, crash/interruption, golden legacy formats,
dual-run against old implementation.

Gate, per primitive:

- `xvpe-canonical` selects the canonical-backed path; the default stays local.
- The default flips when:
  - this repository's suites pass under both settings;
  - the M0/M1 golden fixtures are byte-identical;
  - the interruption suite passes on the canonical path.
- After the flip, the local implementation stays selectable until Phase 5
  removes it.

## Phase 2 - generic domains

**Entry rule (MM-D6).** A domain moves only after:

- the contract family it calls has landed (XVPE program README §6);
- its suites exist on both sides;
- its other entry conditions below are met.

Each domain lands behind a generic XVPE contract with a manager adapter seam
until callers move. No persisted-format change until Phase 4.

Since MM-D22 (2026-12-12) these domains become XVPE's general package and asset
layer, not mod-manager code, and they name no game. The XVPE program's S6 holds
the first of them:

- item 1 builds on XVPE's content identity and content store;
- item 2's install-plan composition becomes the resolver and the install
  transaction;
- item 8's deployment engines become the deployment surface.

Each meets MM-D21's floor: no slower than this repository at the same
operations on the pilot install.

1. **Content store, provenance and `save_sets`.** No family needed (no game
   calls).
2. **Package/archive interpretation and install-plan composition.**
   - Needs G1 and G2, the reader contract for ecosystem formats (MM-D7), the
     document-reading engine (MM-D8), and the byte-stream process session
     (MM-D11).
   - XVPE started this domain ahead of those conditions; the program README's
     C4 freezes it until they are met.
3. **Profile and environment composition/reproducibility.** Needs G4 (version
   detection; the version key is part of the persisted environment recipe).
4. **Update/storefront providers and the typed operation lifecycle,** plus the
   importers of other tools' state (MM-D9).
5. **Experiments/research records.**
6. **Runtime bridge, cooperative host, `emulator.rs` and the online policy.**
   Needs G5.
7. **Semantic-transformation framework** (game-data transformation; the XVPE
   program's §11 asks for a name that cannot be read as its semantic platform).
8. **Deployment engines.** Needs G2.
9. **Readme interpretation (MM-D16).** Replaced, not moved: `has_requirement`,
   `planning/readme_prose`, the `ReadmeAction` mapping and
   `compat_from_readme_text` give way to XVPE's reader of package documents.
   `compat_from_readme_text` answers only for GTA SA today, so its
   compatibility reading is not patched game by game in the meantime. It needs:
   - the semantic platform's installation reader (its SP18c);
   - an RTF backend in XVPE;
   - G2's reading data in vocabulary and construction-layer form (MM-D17);
   - the mod-readme golden set (the semantic platform's SP30).
   
   The heuristic stays the default until the reader matches or beats it on
   that set, scored against `.wrap` install roots (MM-D12).

The split modules follow their family:

- the doctor, completion-gate and preflight frameworks need G5;
- the `compat.rs` split needs G6;
- `save_session` needs G3.

## Phase 3 - XVPE product host and shell

- The host library and binary are `crates/apps/xvpe-mod-manager`, which owns
  CLI, UI and orchestration (corrections C2 and C3).
- The host loads installed adapter packages (MM-D19). There is no composition
  root: it was withdrawn 2026-12-12 (the XVPE program's S3).
- **Exit gate (MM-D12):** the composed product passes the host+adapter
  end-to-end suite for every supported game. Before this repository stops
  shipping a binary, its last shipping commit is tagged `manager-last-binary`;
  that build is the downgrade target (MM-D13).

## Phase 4 - adapter conversion and one-time identity migration

Convert game modules into adapter packages (MM-D19), moving their
tests/fixtures. Then run the one-time identity migration:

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
- Gate: golden legacy values (M0) unchanged before migration; zero unexplained
  drift; backup, restore and downgrade proven; host+adapter E2E passes.

**MM-D13. What downgrade means.** Downgrade is restoring the verified
pre-migration backup and running the `manager-last-binary` build against it. The
old binary is not promised to read migrated state. A test performs exactly that
sequence on a migrated fixture state.

## Phase 5 - final split

Entry:

- every family G1 to G6 has landed;
- the byte-stream process session (MM-D11) exists and every `Tool` call site
  uses it, so `Tool` is deleted rather than kept.

Then remove generic code from this repository; keep adapter packages and
fixtures. Update Cargo/CI/architecture guards, release packaging and docs. Prove
default and all-feature tests, clippy, release `--locked` build, host+adapter
E2E and downgrade (MM-D13).

## Phase 6 - one repository per game

Entry:

- Phase 5 is done;
- the owner has created the target repositories (MM-D14);
- MM-D18's dependency guard has held since M3.

Then, for each game and each shared engine or developer, its package directory,
fixtures and golden identities move to their repository. Packages name each
other by version range, so nothing in them changes. What this repository holds
afterwards, one game or nothing, is the owner's choice.

## Test strategy

- **XVPE:** unit, contract conformance, crash/interruption, property tests;
  backend-neutral suites modeled on KWB `backend_conformance.rs` and XVPE
  `torn_writes.rs`/launcher double contract.
- **This repository:** per-game golden fixtures for save locations, versions,
  placement, archives, semantic editors and compatibility rules; every adapter
  package passes the host's `adapter check` at the contract version it declares
  (MM-D19); no generic workflows.
- **Backward compatibility (MM-D20):** XVPE's suite loads one synthetic package
  per published contract version and runs the conformance kit through each, so
  a host change that breaks an older adapter fails in XVPE, not in an adapter
  repository.
- **Readme parity:** the mod-readme golden set (the semantic platform's SP30),
  kept outside both repositories, is scored by the heuristic and by XVPE's
  reader, against `.wrap` install roots (Phase 2, item 9).
- **Repository boundaries:** MM-D18's dependency guard runs in CI from M3 on.
- **Performance floor (MM-D21):** before S6, this repository's times on the
  pilot install are measured for a scan with no change, installing one mod,
  deploying a profile and verifying an install. XVPE's host is held to them, and
  each generic mechanism carries benchmarks under XVPE's benchmarking standard.
- **Identity migration:** legacy golden records (M0), dry-run/apply/idempotence,
  interruption at every record, backup/rollback, downgrade (MM-D13),
  provider-hash preservation.
- **Host E2E:** fake adapter, every real adapter, read-only real-install runs
  with before/after path/size/mtime snapshots proving no writes.
- **Cross-repo CI:**
  - XVPE's main workspace builds with no private credential, and
    `cargo deny check sources` refuses any git source;
  - this repository's binary builds against its pinned XVPE SHA while it links
    XVPE crates (Phases 1 and 2); its adapter packages need no XVPE source;
  - guards reject path edges, mixed SHAs and XVPE names outside the quarantine
    crate.

## Rollback

- Per-surface feature flags keep old code selectable until the host/adapters
  stabilize, and the default stays on the old path until that surface's parity
  gate passes (MM-D12).
- Code moves are commits in the canonical repositories, so revert is normal.
- Whole-record state journals remain unchanged in Phases 1-3.
- Identity migration has a verified backup, a tested restore and a defined
  downgrade (MM-D13); no on-disk schema changes before Phase 4.

## Current blockers

1. Private cross-repository access and CI `XVPE_DEPLOY_KEY` not configured.
2. Contract v0.1 (correction C1) has not landed, and Gate 0's pin waits for it.
3. The host corrections C2 and C3 and the importer freeze C4 are pending.
4. Canonical subprocess lacks the byte-stream session and the no-window option
   (MM-D11). This blocks Phase 2.2.
5. Resolved 2026-12-10: canonical record-log is append-only, so the XVPE side
   gained a separate whole-record mechanism,
   `crates/mechanisms/storage/xvpe-record-journal`. State journals must not be
   converted to append-only records.
6. The now-unreferenced `crates/sa-mod-manager-subprocess-execution` directory
   still needs owner-approved deletion.
7. Contract families G1 to G6 are not designed. Each blocks the domains that call
   it.
8. Visibility, measured 2026-12-12 with `gh repo view`: this repository is
   public and XVPE is private, though this plan names a private phase. A public
   repository that depends on private XVPE does not build for anyone else. The
   owner chooses: make this repository (and each per-game repository) private,
   or publish XVPE first. This blocks Gate 0's dependency edge. Narrowed
   2026-12-12 by MM-D19: adapter packages need only the published schema and
   checker, so the choice remains for this repository's binary during Phases 1
   and 2, and for where the schema and checker are published.

## Record

- 2026-12-10: `Tool` moved to `src/platform/process.rs`; its workspace
  member/dependency removed; call sites and behavior unchanged. Earlier
  revisions called this "Phase 2a"; it is Phase 1 subprocess work.
- 2026-12-10, design pass:
  - measured the cross-repository Cargo behaviour (MM-D1);
  - audited the XVPE commits `09de20075..7bbd63569` (corrections C1 to C4);
  - checked this plan against the owner's conversation turns (the owner-intent
    section, MM-D7 to MM-D10, MM-D12).
- 2026-12-12, at the owner's request (alignment with XVPE's design and its
  semantic platform):
  - the owner's repository rule: one repository per game, with shared
    repositories for a developer or an engine (MM-D14, MM-D18, Phase 6);
  - typed adapter and variant ids, folded into C1 before C1 is built (MM-D15);
  - readme interpretation is replaced by XVPE's reader, not moved (MM-D16,
    Phase 2 item 9);
  - adapters supply reading data as vocabularies and construction layers
    (MM-D17);
  - the visibility blocker (item 8).
- 2026-12-12, the owner's plugin request (MM-D19, MM-D20):
  - adapters are versioned packages the host loads, data first;
  - M3 and M4 make packages, not crates, and no longer wait on Gate 0;
  - the composition root is withdrawn, and Phase 3 loads packages;
  - Phase 6 moves package directories;
  - the test strategy gains the backward-compatibility suite.
- 2026-12-12, the owner's performance and generality direction (MM-D21, MM-D22):
  - efficient by construction and held to measured budgets, never at the cost
    of correctness, diagnostics or compatibility;
  - the generic domains become XVPE's general package and asset layer, built on
    its existing package, identity, storage and archive crates;
  - Phase 2 names what moves into S6, and the test strategy gains the
    performance floor;
  - the authority line no longer names the withdrawn composition root.
- 2026-12-14, the owner's save, completion and map requests (MM-D23 to MM-D26):
  - save viewers and editors, a raw byte view, a true-100% checklist and
    IGN-style world maps synced from saves, for GTA SA, Saints Row 2, GTA IV
    and GTA V;
  - all of it modular: games added without a host update and the reverse,
    launch and deployment included;
  - steps M5 to M13, specified in `docs/plans/save-progress-map.md`; the Saints
    Row 2 save format, checksum and completion figure measured and recorded in
    `docs/formats/saints-row-2-save.md`.
