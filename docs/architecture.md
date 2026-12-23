# Architecture

`sa-mod-manager` is a single Rust binary. It began as a GTA San Andreas manager
and now selects a **game adapter** and a set of **strategies** per discovered
install. This document records the seams so new games can be added without
rewriting the install engine.

## Layers

| Layer | Modules | Responsibility |
|---|---|---|
| CLI | `src/cli.rs`, `src/cli/` | Argument parsing, global flags, dispatch, usage text |
| UI | `src/ui` | `eframe` desktop front end; calls the same domain functions as the CLI |
| Planning | `src/planning` | Package analysis, option families, install plans, journals, rollback, ephemeral runs, content index, compatibility rules, load-order solver, line/key patch engine |
| Parsing | `src/parsing` | Archive backends (native zip, 7-Zip), listings, extraction, config readers, documentation (RTF/HTML) extraction, manual-payload classification, external-tool formats (LOOT) |
| Model | `src/model` | Plain data: package reports/shapes, profiles, install plans, save policy, load-order constraints |
| Workspace | `src/workspace` | Longer-lived behaviour: import, profiles, doctor, bootstrap, saves, adopt, instances, dependencies (catalog and declared), patches (edit/preview/portable), load-order import, state report |
| Game | `src/game.rs`, `src/game_launch.rs` | Install/variant discovery, strategy selection ids, executable resolution |

## Module layout

Every module is a real Rust module whose name says what it holds. A module
that grows past about 500 lines becomes a facade file (`doctor.rs`) that
declares named children in a folder of the same name (`doctor/report.rs`,
`doctor/gta_iv.rs`, `doctor/tests/last_run.rs`) and re-exports what callers
use, so paths outside the module do not change. Tests live apart from
production code, in `<module>/tests.rs` or `<module>/tests/<topic>.rs`.

Source is never spliced together with `include!`, and no file or folder is
named for its position (`part_01.rs`, `impl01_02.rs`, `*_parts/`,
`sections/`): a fragment shares its owner's namespace, so it divides nothing,
and its name tells a reader nothing. `tests/architecture.rs` enforces both.
A file stays over 500 lines only when it is one cohesive unit, such as a
single long function, and then says why in a `file-size: allow:` comment.

## Game adapter seam

`discover_install_at(root)` returns a `GameInstall`:

- `adapter` — `gta-sa`, `gta-iv`, `gta-v`, `saints-row-2`, `saints-row-3`,
  `saints-row-3-remastered`.
- `root` — the real install root (GTA IV CE is detected one level below the
  Steam wrapper).
- `variants` — launchable configurations (`sa-1.0`, `iv-ce`, `iv-legacy`, `eflc`,
  `sr2`, ...), each with executables, episodes and a `StrategySelection`.
- `evidence` — why detection succeeded, shown by `games`.

`StrategySelection` names the strategy for placement, deployment, load order,
conflict handling, launch, saves and bootstrap. Each policy file declares the
strategy it executes — `placement.toml`, `deployment.toml`, `load-order.toml`,
`conflicts.toml`, `launch.toml`, `saves.toml` and `bootstrap.toml` — and the
package loader resolves that id to a typed strategy enum
(`PlacementStrategy`, `DeploymentStrategy`, `LoadOrderStrategy`,
`ConflictStrategy`, `LaunchStrategy`, `SaveStrategy`, `BootstrapStrategy`),
rejecting an id the host does not implement. Execution dispatches on the
resolved enum and `StrategySelection::for_package` reports the same enum's
`id()`, so a reported id cannot drift from execution. There is no separate
`game.toml` `[strategies]` table; the package loader rejects it. Current
strategies:

| Concern | Strategy id | Packages |
|---|---|---|
| placement | `destination-map` | all adapter packages |
| deployment | `copy` (journaled) | all adapter packages |
| load order | `profile` / `alphabetical` / `none` | SA / GTA IV, GTA V / Saints Row |
| conflict | `modloader-virtual` / `path` | SA / GTA IV, GTA V, Saints Row |
| launch | `exe` | all adapter packages |
| saves | `rule-scan` | all adapter packages |
| bootstrap | `verification-rules` | all adapter packages |

Placement, overlay and unknown-folder routing execute the package's
`placement.toml` policy through `PlacementStrategy::DestinationMap`; saves
locations, scanning, snapshots and in-tree user data execute `saves.toml`
through `SaveStrategy::RuleScan`; bootstrap verification executes
`bootstrap.toml` through `BootstrapStrategy::VerificationRules`; conflict
behavior resolves through `ConflictStrategy` (`modloader-virtual` merges shared
game resources, `path` does not); load order resolves through
`LoadOrderStrategy` (`modloader-priority` and `none` use the profile's numeric
load order then id, `asi-alpha` orders by id); launch resolution and deployment
materialization resolve `LaunchStrategy` and `DeploymentStrategy`.

Save classification has one predicate: `SaveSpec::matches_file_name`, which
scans through the resolved `SaveStrategy` and is asked by scanning, snapshots,
package content classification, copy protection and session capture. A second
hand-written list in any of them is a defect.

Adapters also supply data the package layer consults without naming a mod:
declared executables (a bundled game executable becomes an explicit manual
step), external-tool extensions (`.img`/`.rpf` → OpenIV, `.xdelta` → patcher,
`.vpp_pc` → the game's own tools), overlay folder prefixes and root aliases,
variant/episode folder tokens (cumulative, never alternatives), and the known
game-directory vocabulary — which is SA-shaped, so a top-level `data/` does not
count as a game tree for GTA IV/V.

## Instances and variants

`games --register` writes `%APPDATA%\sa-mod-manager\instances.json` (or the
configured config directory); the file is replaced atomically and
`games --forget <id>` drops a stale record. `--install <id|path>` resolves a
registered instance to a game root and wins over every other root source;
`--variant <id>` picks the executable. Profiles may name a `variant`
(`profile-variant`); an explicit `--variant` wins, then the profile, then the
install's first variant. Launch resolution happens before materialization, so an
unknown variant fails without copying anything.

Profiles stay under `<game-root>/.sa-mod-manager/profiles`. The game root is the
natural instance boundary, so one install cannot overwrite another's state.

## State layout

Under `<game-root>/.sa-mod-manager/`:

- `profiles/<name>.json` — mod membership, load order, launch args/env, variant.
- `mods/<id>/mod.json` — install roots, shape, review state, manual payloads,
  package metadata, detected `available_options` with the planner's
  `generated_options` snapshot and `generated_roots` snapshot, notes.
- `library/<id>/source` + `import.json` — extracted package source, hashes.
- `journals/<txid>.journal`, `backups/<txid>/` — run/install transactions.
- `pending-runs/`, `staging/`, `tmp/` — transient run state and deep-inspection scratch.
- `provenance/` — `saves.jsonl`, `runs.jsonl`, `fetch.jsonl`, `restores.jsonl`, `fixes.jsonl`.
- `trash/<batch>/` — restorable pruned state (`manifest.json` per batch).
- `backup-store/` — content-addressed originals backing hardlinked transaction backups.
- `cache/hashes.json` — size+mtime→SHA-256 cache.
- `save-backups/` — snapshots (configurable elsewhere).
- `local-packages/` — adopted in-place manifests (no copies).
- `downloads/` — explicit fetch staging and results.
- `oiv/` — generated OpenIV package scaffolds (never applied automatically).
- `logs/sa-mod-manager.log`.
- `instances.json` (per-user, outside the game root) — registered installs.

## Safety invariants

1. Back up before overwriting; journal and fsync before any destructive write.
2. The first backup of a destination is the original.
3. Rollback preflights every path, then mutates; a changed external file aborts
   before anything is restored.
4. Reverse-order restore/remove; every journaled path stays inside the game root.
5. Load order is ascending `load_order`, then `id`; later copies win.
6. Disabled profile entries and roots are not materialized; bootstrap roots are
   never executed.
7. `cleo_saves` is runtime user data, not a conflict.
8. FNV-64 is change detection; SHA-256 is identity
   (`sa-mod-manager-content-identity`).
9. Permanent installs are serialized by `install.lock`; ephemeral runs have
   pending-run tracking.
10. `[Folder.Config] Profile` is user-owned unless the user activates a managed
    profile for a run.
11. Import refuses before staging: installer-only payloads, OpenIV packages
    (`assembly.xml`), known external containers (`.oiv`/`.rpf`/`.img`/
    `.vpp_pc`, naming the tool), later volumes of a `…partN` split archive,
    documentation-only packages, and standalone tools (a root-level non-game
    executable with no install rule). A bundled game executable is represented
    as an explicit manual step, never copied.

## Package pipeline

`analyze` → `PackageReport`:

- `entries` — normalized paths and sizes.
- `shape` — one of `modloader-archive-root`, `modloader-folder`, `cleo-package`,
  `root-asi`, `direct-game-tree`, `img-pack`, `wrapper-folder`,
  `installer-payload`, `mixed`. `direct-game-tree`, `img-pack` (`.img`/`.rpf`)
  and `installer-payload` require review before a run.
- `readmes`, `readme_documents`, `readme_instructions`, `readme_insights`.
  Documentation is converted to text first (`parsing/documents.rs`: RTF control
  words and HTML tags), so instructions in Word/HTML notes are analysed like
  `.txt`. A readme line naming a payload's file or distinctive folder becomes
  that manual payload's `readme_evidence`.
- `manifest_roots` from `.wrap` manifests.
- `install_candidates`, `option_groups`, `context_hints`, `risks`.
- `manual_payloads` — files the manager must not copy (external tool, saves,
  uncovered payloads), each with tool, reason and optional readme evidence.
- `package_metadata` — dependency/ordering declarations read from the package's
  own manifests (Fabric JSON, Forge/NeoForge TOML, Bethesda plugin headers,
  `pack.mcmeta`).
- `nested` — archives found by `analyze --deep` (depth- and budget-bounded).

Option groups are detected structurally and adapter-neutrally: variant markers
(resolution incl. `hd`/`sd`, version/edition/preset), architecture
(`x64`/`x86`/…), quality tiers, distribution modes (add-on/replace,
FiveM/SP/MP, wrapper/injector), shared-file alternative folders, conditional
sentence folders ("If you also use X add this"), and readme choice tables.
Groups are skipped unless chosen at import; their contents collapse to one
manual step per choice. Docs/example/template folders and filesystem metadata
(`desktop.ini`, `Thumbs.db`) are never payload.

`build_install_plan` turns a report into `InstallOperation`s. Target routing is
adapter-aware: SA uses ModLoader/CLEO bootstrap destinations; GTA IV routes
ASI/plugin content to `plugins/`, script content to `scripts/`, proxy DLLs to
the root, and preserves package trees that start with `update/`, `common`,
`pc`, `platform`, `TLAD`, `TBoGT`, `EFLC`, `GTAIV`, `plugins` or `scripts`;
Saints Row content is loose under the game root. Placement is resolved once per
plan as a `PlanPlacement` (compiled adapter, external package map, or the
historical SA fallback) and passed through the plan build and readme contexts.

External packages extend the same engine without host changes. `package.toml`
declares capabilities whose files are validated on load: `game` (display name, ModLoader-runtime flag,
Nexus/Vortex integration ids and online-service/offline-launch policy), `readme` (loader vocabulary, veto and
loader-free phrases), `save-layout`,
`progress`, `world-map`, plus `discovery` (executables, nested roots, loaders),
`placement` (destination map, overlay folders/aliases, unknown-folder
retention, `loader_destination`, `apply_order`, `runtime_providers` and
`[runtime_requirements]`), `components` (package-defined content rules with
optional `strategy`, `label`, `role`, `note`, `source_root`, `route` and
`root_only` routing fields), `deployment` (materialization strategy), `conflicts` (resource
merge/path conflict strategy), `compatibility` (manual-payload extension rules, installer and tool-step
extensions, loose-override/game-directory content rules, asset families, user-data file patterns and add-on pack layout), `hazards` (profile content-hazard
detectors: replaced files/suffixes, single-provider files, missing/duplicate
loaders, layered overlays and patcher-required folders), `saves` (locations, suffixes, digit prefixes, snapshot extras and exclusions),
`variants` (launchable variants; the shared `component-recognition` package supplies the built-in component recognition rules and `runtime-loaders` supplies shared proxy/loader names), `bootstrap` and `diagnostics` (file/folder
checks and log rules), `load-order`, `codecs` (versioned external module
declarations executed in a WebAssembly sandbox with a JSON `alloc`/`run`
contract, fuel/memory limits and read-only install-root file access), `adopt` (loose folders, bootstrap items and runtime-patch folder prefixes) and `launch`
(direct game programs, store-launcher handoff games and store launcher
programs). Any capability not in the host's built-in list is accepted as a package-defined
extension when the package supplies `<id>.toml` or `<id>.json`; the host
validates the file and exposes it through `extension_capabilities` without
interpreting it. Packages may also declare executable plugins (`plugins.toml`,
JSON `alloc`/`run` contract in the same read-only sandbox) for codec,
classification, validation verdict, operation proposal (`propose_operations`),
installation discovery (`discover_install`), strategy resolution (placement,
deployment, launch, conflicts, load order, saves and bootstrap; a
`strategies.toml` entry names the plugin) and semantic merge
(`semantic_merge`) operations; the host validates every returned path,
package reference, operation target and merged payload before use. `GameResolution` reports `Resolved(GameId)`, `Ambiguous`, `MissingAdapter`
(a known game id with no loaded package or compiled adapter) or `Unknown`;
external package games are listed by `games` (with their `game.toml` display
name); an ambiguous root (more than one loaded package claiming it) carries
ambiguity state in `GameContext` and is refused by CLI, workspace, instance and
UI entry points rather than resolved to the first package, and is accepted by `init`,
resolved for save scanning/snapshots/restore, launch executables, bootstrap
and doctor checks (an external package with no `diagnostics.toml` gets its
own empty check set, never San Andreas doctor checks), version records (`game version`), completion-gate and
state/provenance reports, active-profile doctor launch/save checks, support
bundle environment snapshots, runtime-bridge adapter validation, VFS save
sessions, explicit-root Steam-intercept app discovery (package save
`steam_app_id`), and import standalone-tool detection (its package executables are
known game executables), engine inspection (package-declared loaders are recognized),
experiment records, and profile-bundle/wrap exports record the external game
id and refuse import into another detected game. `depends` entries resolve package ids with optional version
requirements, rejecting missing, mismatched or cyclic dependencies; loaded
dependency packages (which carry capabilities without claiming a discovery
root, such as `rockstar-update-overlay`, `rockstar-launcher`, `volition-vpp`,
`patch-payloads` and `openiv-payloads`) contribute additive capability data
to their dependents: `hazards.toml` rules merge with the dependent package's
own rules winning on id collisions, bundled game packages depend only on
version-ranged shared packages (guarded by a repository-boundary test),
`launch.toml` programs and store launchers
are unioned (own entries first), and `compatibility.toml` manual-payload rules
for unclaimed extensions, tool-step extension lists and asset families are
merged while the dependent package keeps its own content flags and add-on
layout (`rage-asset-families` supplies the shared RAGE asset families); and
`placement.toml` destinations not mapped by the dependent package are filled
from dependencies, with overlay folders and root aliases unioned
(`volition-loose-placement` supplies the loose game-root map shared by the
Saints Row packages); and `saves.toml` suffix/prefix/snapshot lists are
unioned while dependency locations fill only fields the dependent package
leaves empty (`rockstar-profile-saves` and `sr3-save-names`). The same
dependency composition covers `game` metadata, `readme` vocabulary, `discovery`
executables/loaders/directories, `bootstrap`/`diagnostics` checks and logs,
`adopt` folders/items, `components`, `variants`, `codecs`, and fills `deployment`/`conflicts`/
`load-order` policies only when the dependent package declares none. Game
context resolution, external install discovery, destination maps, external
codec declarations and save-layout routing all read these resolved packages.

Archive packaging outside that flow is explicit: `oiv export` writes an OpenIV
package scaffold from a mod's source and never edits the game; dependency
fetching is catalog/URL-explicit and hash-verified.

The UI mirrors the descriptors: the Game tab renders the discovered adapter,
variants, strategy ids, placement rules and dependency status; the ModLoader tab
only appears for GTA SA installs.

## Dependencies, load order, patches

- **Dependency status** has two sources at different layers. The adapter/user
  *catalog* (`deps`, `fetch`) detects runtime files and folders. The
  *package-metadata* model (`deps --declared`, `deps --satisfy`) evaluates each
  enabled mod's declared `requires`/`conflicts` against the imported library
  with the same id/name/root/metadata matcher the solver uses, and enables
  imported providers on request. Preflight blocks a missing mandatory provider
  or declared conflict for every adapter.
- **Load order** is a generic graph over `LoadOrderConstraint {before, after,
  reason, evidence, source}`. Edges come from the SA catalog's
  `priority_above`, a mod config's `priority_above`, package metadata
  (`ordering = BEFORE|AFTER`, Bethesda `MAST`), and imported external lists:
  MO2 `modlist.txt`, Bethesda `plugins.txt`, and the ordering subset of a LOOT
  userlist/masterlist (`load-order --import-list` / `--import-loot`). The
  solver is a stable topological sort; cycles are reported, never silently
  broken, and `--apply` refuses them.
- **Patches** are profile data: ordered line operations (replace/remove/
  insert-after/append) and key operations (`set-key`/`remove-key`, which
  understand `key=value`, `key: value` and token tables with optional
  `[Section]` scope). They run after every copy of a run, preserve encoding,
  journal applied/unmatched/missing edits, and are restored by `cleanup-run`.
  `profile-patches --preview` applies them in memory; export/import move them
  between profiles as portable JSON files.
- `explain --diff` resolves every provider's source and prints the settings
  lines each copy changes; changed lines are paired by record key so an
  override reads as one block with both line numbers.

## Compatibility and integrity

- `packages/gta-sa/compatibility-rules.json` is the bundled rule catalog
  (`conflict`, `warning`, `requires`, `ignore_file`, `priority_above`); a user
  file replaces rules by id.
  A `when`/`unless` token is a case-insensitive substring of a mod id; prefix it
  with `=` to match one exact id (needed when one id contains another, such as
  `proper_fixes` inside `proper_fixes_for_rosa_evolved`).
- `workspace/integrity.rs` verifies library source against `import.json`
  (metadata always, SHA-256 tree with `preflight --verify`) and hashes the enabled
  profile manifest into each run journal.
- `workspace/trash.rs` backs `gc` and `mod remove`; pruned state is moved, not
  deleted, and restored explicitly. `workspace/gc.rs` applies count/size/age caps.

## Crate shape

The package builds a library (`src/lib.rs`, crate `sa_mod_manager`) plus a thin
binary (`src/main.rs`) that calls `sa_mod_manager::run()`. The library holds the
engine, CLI and UI modules; `run` is the application entry point. Integration
tests and future hosts can therefore depend on the package without duplicating
the entry point.

`sa_mod_manager::api` is the narrow embedding boundary, returning JSON text
rather than internal types: the portable experiment record and its
verification, comparison of two saved records, library provenance, a save
set's revision index, a save revision diff, and environment status/verification. Research harnesses, scripts and XVPE-side
consumers can use these without linking the CLI or UI.

## Layer boundaries

`tests/architecture.rs` enforces the boundaries that make extraction possible:
`src/workspace`, `src/planning`, `src/parsing` and `src/model` must not import
the UI (`crate::ui`, eframe, egui) or the CLI, and the extracted `xvpe-*` crates
must not depend on the application crate. A UI/CLI dependency added to the
engine fails the suite.

## XVPE boundary

The install engine and the remaining primitives stay local for now. The three
remaining **project-local** crates are named `sa-mod-manager-*`, not XVPE
contracts: canonical XVPE defines crates with the same concerns under different
APIs, and maintaining incompatible implementations under the same crate names
would make it impossible to tell which contract a consumer meant. The
subprocess builder has moved into `src/platform/process.rs` as the first
dependency-free migration step; see `docs/plans/xvpe-migration.md` for the
gated repo-split plan (XVPE owns generic infrastructure and the host; this
repository retains game adapters).

- `sa-mod-manager-content-identity` — SHA-256 file/tree identity
  (`crates/sa-mod-manager-content-identity`, serde + sha2 only; no manager
  types). The manager keeps its reparse-point check and file selection in
  `src/workspace/content_identity.rs` and delegates hashing and the canonical
  tree digest to the crate.
- `sa-mod-manager-file-system` — containment and atomic copy primitives
  (`crates/sa-mod-manager-file-system`, std only): staged, fsynced, atomic
  replace on Windows (`MoveFileExW` with write-through) and other platforms
  (rename). The manager's `reporting/atomic.rs` wrapper adds AppError context.
- `sa-mod-manager-record-log` — append-only provenance (journals, `*.jsonl`).
  A whole-record typed journal with atomic writes, a caller-supplied size cap
  and explicit IO/serialize/invalid errors. The manager's `transaction::Journal`
  wrapper maps those errors to its own vocabulary.
- `Tool` — bounded tool invocation (7-Zip) now lives in
  `src/platform/process.rs`, not a workspace crate. It pipes stdout/stderr,
  optionally discards stderr, and starts children with `CREATE_NO_WINDOW` on
  Windows. Callers keep their own byte budgets while streaming stdout; all 7-Zip
  call sites use it. Canonical XVPE subprocess adoption keeps this for raw
  streaming/no-window until XVPE exposes equivalent surfaces.

Canonical XVPE counterparts on `F:\repos\xvpe` (`dev`) are contracts rather than
implementations: `crates/foundations/contracts/xvpe-content-identity` (tagged,
field-named derivation), `crates/mechanisms/storage/xvpe-file-system` (trait
plus backends), `crates/mechanisms/storage/xvpe-record-log` (trait plus file
strategy), and `crates/mechanisms/xvpe-subprocess-execution` (trait plus
backends). Adopting them requires a backend and a dependency on XVPE's
foundation crates, so it is a deliberate migration, not a rename: the manager's
current crates are candidates to contribute upstream as backends or strategies
once their behavior has a second consumer.

The remaining extraction candidates stay local until a second game (GTA IV or
Saints Row) has exercised the strategies on a real install. The manager must
not become a second generic package-manager implementation.

## Ecosystem contracts reviewed

The operation lifecycle and artifact adapters were designed after reading the
canonical projects, not from assumed interfaces:

- **XVPE `dev`** — `xvpe-trainer-capture` (in `crates/apps/input-trainer`) owns
  `InputTrace` and its stamped samples, but it is an application crate that
  depends on `xvpe-app-shell`, `xvpe-clock` and `xvpe-input-model` and is not
  published. The manager therefore validates the documented wire shape
  (TOML/JSON `profile`, `arrivals`, optional analog streams) and records a
  summary instead of linking the crate. `xvpe-emulation-contract` declares
  `StateFormatHash` as a *core-declared* layout identifier and a validated load
  boundary; the manager records an emulator state's declared format and content
  identity but does not claim to parse or restore it. PCSX2 is the first
  concrete emulator target: a `.p2s` state is a ZIP container and is validated
  by its `PCSX2 Savestate Version.id` entry rather than by its extension alone.
  `xvpe-replay`'s
  `TickInput` and snapshot types are runtime values, not an import surface.
  These become consumable when XVPE exposes a contract crate/backend that does
  not pull an application shell into the manager.
- **KWB (`F:\repos\kwb`, `dev`)** — its `merge_preview` contract binds a preview
  to the exact snapshot it was made from and compares the proposal identity at
  apply, so a reworded proposal is different rather than silently accepted. The
  manager's typed operation copies that shape: the proposal digest covers every
  decision-bearing plan field, authorization names it, and execution recomputes
  it so an edited plan is refused.
- **Nomos (`code-standards`)** — a Go conformance/standards toolchain, not a
  runtime contract to call. Its rules inform the repository but no Nomos
  package is a substitute for an operation API; the manager's operation JSON is
  its own boundary.
