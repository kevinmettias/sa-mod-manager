# Architecture

`sa-mod-manager` manages mods for any game a **package** describes. The program
knows what a game is; it does not know which games exist. Everything about one
game (how it is recognised, deployed, started and saved, its file formats, its
checklists and maps) comes from files under a package folder. The packages that
come with the program load through the same code as a package somebody else
wrote, and [the package guide](package-authors.md) covers both.

This document records who owns what.

## Layers

Each layer is a crate, and a crate can only use the ones below it. The compiler
enforces that: a lower layer cannot name a higher one.

| Crate | Folder | What it holds |
|---|---|---|
| `sa-mod-manager` | `src/` | The programs: the command line (`src/cli`), the entry points and the Steam shim |
| `sa-mod-manager-desktop` | `crates/sa-mod-manager-desktop` | The window. It calls the same engine functions as the command line |
| `sa-mod-manager-engine` | `crates/sa-mod-manager-engine` | What the program does to a game folder: importing, profiles, planning, deployment, rollback, saves, starting games |
| `sa-mod-manager-packages` | `crates/sa-mod-manager-packages` | Finding, loading, checking and combining packages, recognising installs, and the readers of what packages declare: save layouts, progress, maps, viewers, codecs |
| `sa-mod-manager-plugin-host` | `crates/sa-mod-manager-plugin-host` | Running a package's WebAssembly module in a sandbox |
| `sa-mod-manager-plugin-contract` | `crates/sa-mod-manager-plugin-contract` | What the program and a module say to each other, and the contract versions. The kit for writing modules uses the same crate |
| `sa-mod-manager-steam` | `crates/sa-mod-manager-steam` | What Steam keeps on this computer about a game, read and never written; the record of how it changed; how to read the answers of Steam's public servers, which the engine asks |
| `sa-mod-manager-foundation` | `crates/sa-mod-manager-foundation` | Errors, contained paths, file names, dates and atomic writes |

Crates for one format or one game (`sa-mod-manager-gta-sa-save`,
`sa-mod-manager-volition-codecs`, ...) are compiled into the modules under
`crates/package-modules`. No layer above depends on them, except in tests.

`sa-mod-manager-map-drawing` holds a map made of coloured triangles and paints any
part of it at any size. The modules, the sandbox, the packages and the window all
speak of the same drawing, so it depends on nothing.

`sa-mod-manager-world-scene` is the same for the world of a game: what stands where, and
the shapes and textures of it, as bytes that a module hands over. `sa-mod-manager-world-view`
paints any part of such a world from above, with the light of the sun, shadows and water.
Only the packages crate uses it, which keeps what is painted. `sa-mod-manager-world-flight`
draws the same world in three dimensions on the graphics card, for a camera that can go
anywhere: it reads the shapes and textures through a trait that the window fills in, those
around the camera first, and keeps nothing on the disk. None of the three knows a game.

Four crates read and change bytes, whatever they belong to, and none of them knows a
game, a package or a window. The engine hands them to the command line and the window
under their own names (`byte_editing`, `byte_templates`, `machine_code`, `live_memory`):

| Crate | What it holds |
|---|---|
| `sa-mod-manager-byte-editing` | A document that is changed and changed back, values, searching, checks, comparison, patch files |
| `sa-mod-manager-byte-templates` | Descriptions of formats in the languages of other byte editors, and the tree of fields they find |
| `sa-mod-manager-machine-code` | x86 and x64 instructions as text, and text as instructions |
| `sa-mod-manager-live-memory` | The memory of a running program: finding values, keeping them, changing them |

Inside the engine:

| Module | What it does |
|---|---|
| `planning` | Analyses a mod package, plans and journals an install, rolls back, prepares a run, solves load order and compatibility |
| `parsing` | Archives (zip, 7-Zip), listings, extraction, config files, readmes, the formats of other tools (LOOT) |
| `model` | Plain data: reports, profiles, install plans, save policy |
| `workspace` | What lasts longer than one command: the library, profiles, doctor, saves, adopting an existing folder, dependencies, patches, reports |
| `game`, `game_launch`, `game_strategies` | The package and variant a folder resolves to, the strategies it selects, and how it is started |

## Module layout

Every module is a real Rust module whose name says what it holds. A module
that grows past about 500 lines becomes a facade file (`doctor.rs`) that
declares named children in a folder of the same name (`doctor/report.rs`,
`doctor/library.rs`, `doctor/tests/last_run.rs`) and re-exports what callers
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
| conflict | `resource-identity` / `path` | SA / GTA IV, GTA V, Saints Row |
| launch | `exe` | all adapter packages |
| saves | `rule-scan` | all adapter packages |
| bootstrap | `verification-rules` | all adapter packages |

Placement, overlay and unknown-folder routing execute the package's
`placement.toml` policy through `PlacementStrategy::DestinationMap`; saves
locations, scanning, snapshots and in-tree user data execute `saves.toml`
through `SaveStrategy::RuleScan`; bootstrap verification executes
`bootstrap.toml` through `BootstrapStrategy::VerificationRules`; conflict
behavior resolves through `ConflictStrategy` (`resource-identity` merges shared
game resources, `path` does not); load order resolves through
`LoadOrderStrategy`; launch resolution and deployment materialization resolve
`LaunchStrategy` and `DeploymentStrategy`.

Every built-in load-order strategy deploys the user's own order: ascending
numeric `load_order`, equal numbers alphabetically by id. That includes
`alphabetical`: it names how the game's loader starts plugins, and
it settles entries the user left on one number, but it never overrides the
numbers. An import puts each new mod last and every reordering command writes
contiguous numbers, so they always carry a choice; sorting by id instead would
change which copy wins in existing GTA IV and GTA V profiles.

### Who deploys what, and in what order

`crates/sa-mod-manager-engine/src/planning/profile_deployment.rs` is the one authority for which enabled
entries a profile deploys, in what order, and which mod wins each shared
target. The journaled run, the run preview and the environment build made from
it, the VFS mount plan, ModLoader's rendered priorities, the order planner, the
conflict report, `explain`, `compose` and the UI's content index all read it.
No other code sorts entries or reads the profile's `winners` map to decide a
deployment.

- **Order.** The user's order, or a package strategy's `resolve_load_order`
  answer, which starts from it and must be an exact permutation of the enabled
  mod ids.
- **Winners.** A `winners` rule stored in the profile comes first, whenever the
  mod it names provides the target. A package conflict strategy
  (`resolve_conflicts`) is asked about every shared target but decides only
  those no rule decides; the report names it in `decided_by`. A target it leaves
  out goes to the last provider in order.
- **Refusal.** A strategy plugin that is missing, fails, or answers with an
  unknown target, a mod that does not provide the target, the same target twice
  or a wrong type refuses the run, the mount plan, the environment build and the
  report, before anything is written. A package conflict strategy also refuses a
  profile whose files cannot be listed without extracting an archive, because it
  could not see every shared target.
- **Staleness.** A profile's inputs revision (`workspace/inputs_revision.rs`)
  holds both strategy ids and, for a package strategy, its plugin's id, contract
  and module hash, so changing any of them marks a built environment stale. A
  revision recorded before strategies were part of it still counts while both
  strategies are built in.
- **One package set.** The packages are reloaded when their files change, so a
  running manager sees an edited package. An operation that changes files (a
  run, an install, a rollback, an environment build) or plans a launch starts
  with `planning::hold_packages()`: every lookup it makes, on its copy workers
  too, then answers from the packages it began with.
- **Where each file goes.** `DeploymentExecution::resolve_action`
  (`crates/sa-mod-manager-engine/src/planning/copy_journal/deployment.rs`) is the one place that asks the
  package's deployment strategy: copy, link, skip, or replace an entry of an
  archive. The run, a permanent install, the environment build and the VFS mount
  plan follow the same answer, and a strategy that fails refuses all of them.
  Archives are filled last, each written once with everything that goes into it
  (`OwedArchiveEdits`): a merged file goes where the copy it was made from goes,
  and a mod that brings the whole archive replaces what earlier mods put into it.
- **A VFS launch writes nothing to the game folder.** A copied or linked file is
  mounted from the library, and a skipped one is not mounted and named in the
  plan's notes. An archive that takes mod files is listed in the plan's
  `archives`. `vfs plan` only names it. A launch makes an edited copy of the
  game's archive, or of the one a mod brings, in the state folder
  (`tmp/vfs-archives/<profile>/`) and mounts that over the archive. The copy is
  used again while the archive, the mod files, their entries and the package's
  plugins hash the same and nothing has written into it; one the profile no
  longer uses is removed by its next launch. An archive that neither the game nor
  a mod has refuses the launch. The package's `validate_deployment_plan` is asked
  before a VFS launch as it is before a run.
- **Runtime installs are not mod deployments.** `bootstrap-install` puts a loader
  (ASI loader, ModLoader, CLEO) into the game folder with a manifest of its own.
  It asks the package's plugins to approve the files and always copies them: the
  deployment strategy decides about mod files, and a loader that was linked or
  put into an archive would not be loaded.

Save classification has one predicate: `SaveMatcher::recognise`
(`crates/sa-mod-manager-packages/src/save_matching.rs`), asked by scanning, snapshots, the
stored-revision lookup, package content classification, copy protection and
session capture. A `SaveSpec` is data and cannot be asked about a file name:
`SaveMatcher::resolve` first finds what its `SaveStrategy` names, the declared
rules or the plugin of the package it was resolved for, which the `SaveSpec`
carries. A second hand-written list in any of these callers is a defect.

### Which package's plugin answers

Packages for several games are loaded side by side, so
`PluginOperation::owner()` says for every operation whether one game owns it.
`crates/sa-mod-manager-packages/src/package_store/plugin_scope.rs` resolves them:

- **A game's operation** is resolved for a scope. `GameRoot` takes the plugin of
  the game installed there (its package and that package's dependencies), then
  one from a package that belongs to no game, and never another game's.
  `SaveFile` and `ArchiveFile` have no game folder; the owner is found from the
  install or save folder around the file, then the save rules, save layouts and
  archive extensions the packages declare, then the plugins' own reading of the
  bytes. Several owners are an error that names them; `--game <folder>` chooses.
- **A tool's operation** (Special K, `modloader.ini`, the CLEO inventory, OpenIV's `.oiv`) may
  come from any loaded package. When several ship it, the game it is asked about
  answers with its own.

### What one game's package says holds for that game

A package that describes a game (it names an executable, `game.toml` data or an
install discovery plugin) speaks for that game only. A package that belongs to
no game adds to every game.

- **Content categories and viewers.** A file is tried against the categories of
  its game's own package, then against the shared ones. A game may therefore
  claim a pattern or a category id a shared package has too: it overrides it for
  that game, and neither package is refused. Another game never sees it. Two
  shared packages that claim the same category id, pattern, capability or the
  fallback cannot both load.
- **Package shapes** (`PackageSet::shape_rules`) follow the same order: the ones
  of the mod's game, then the shared ones, a package before those it depends on,
  and the fallback last.
- **Whose claim stands.** `package_store/claims.rs` settles what two loaded
  packages both claim: a game id, a plugin, a shared component, shape or
  category, a dependency or a compatibility rule. The better-known source keeps
  it, bundled before installed before configured, so an added package never
  takes a bundled one away; the other is refused with what its author can do.
  Two packages of one source are both refused, each with a message that names
  the other. A package replaces another one by having its id, and extends one by
  depending on it: it then speaks for the folder of that game.
- **The loader's folder.** Load order, priorities, conflicts between mod folders,
  environments and the Content tab take the priority loader's folder and config
  from the runtime with `folder-priorities` (`planning::LoaderFolders`),
  whatever they are called. A shared category with a runtime's capability goes
  by that runtime's name. The folder words of the component rules only recognise
  unpacked archives, and stand in for a folder no package claims.
- **Strategies.** A strategy id is looked up in the package that selects it and
  in the packages that one depends on, for saves as for every other concern
  (`package_store/strategy_owners.rs`), so two games may use one id with
  different plugins. A package that takes one id from two dependencies with
  different plugins is refused until it declares the strategy itself.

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
  `tmp/vfs-merged/` and `tmp/vfs-archives/` hold the merged files and edited
  archives a VFS launch mounts; they are made again when missing.
- `provenance/` — `saves.jsonl`, `runs.jsonl`, `fetch.jsonl`, `restores.jsonl`, `fixes.jsonl`.
- `trash/<batch>/` — restorable pruned state (`manifest.json` per batch).
- `backup-store/` — content-addressed originals backing hardlinked transaction backups.
- `cache/hashes.json` — size+mtime→SHA-256 cache.
- `save-backups/` — snapshots (configurable elsewhere).
- `local-packages/` — adopted in-place manifests (no copies).
- `downloads/` — explicit fetch staging and results.
- `oiv/` — packages made for OpenIV, never applied automatically. The folder is named after the
  extension of the tool's packages, which its `tool-package.toml` says.
- `logs/sa-mod-manager.log`.
- `instances.json` (per-user, outside the game root) — registered installs.

## Safety invariants

1. Back up before overwriting; journal and fsync before any destructive write.
2. The first backup of a destination is the original.
3. Rollback preflights every path, then mutates; a changed external file aborts
   before anything is restored.
4. Reverse-order restore/remove; every journaled path stays inside the game root.
5. Load order is ascending `load_order`, then `id`, unless the game's package
   selects its own load-order strategy; later copies win unless a `winners` rule
   or the package's conflict strategy names another provider.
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

`build_install_plan` turns a report into `InstallOperation`s. Three things are
kept apart:

1. **What the content is.** A component rule names a kind: `plugin`, `script`,
   `mod-content`. The shared package `component-recognition` holds the rules
   that every game shares, and names no game's folder.
2. **Where it goes.** `[routes]` in the `placement.toml` of the game gives each
   kind one of that game's own `[destinations]`: a `plugin` goes to `asi` in all
   three GTA games, which is the game folder in San Andreas and `plugins/` in
   GTA IV. Only San Andreas has the destinations `modloader` and `cleo`.
   `[overlay]` keeps package trees of the game (`update/`, `common`, `TLAD`).
3. **How it gets there.** The deployment strategy copies, links or overlays, and
   knows neither of the two.

An id that a game had before stays in its `[aliases]`, so a mod imported under it
still finds its destination. Placement is resolved once per
plan as a `PlanPlacement` (the destination map of the game's package) and
passed through the plan build and readme contexts.

### What a game package is

The engine knows what a game is and never which games exist. Everything about
one game is in its package: a folder with `package.toml` and one file for each
capability it names. The packages in `packages/` have no other rights than one
somebody else writes: the same loader reads them, the same checks refuse them,
and their modules run in the same sandbox. [package-authors.md](package-authors.md)
is the reference for every file, field and operation.

A package can say things at three levels:

1. **Data**: programs, folders, placement, checks, save layouts, checklists, maps.
2. **A strategy the host has**, chosen by id: how files are deployed, ordered,
   launched and saved.
3. **A module**: WebAssembly that answers named operations. A *codec* reads or
   writes a file format of the game (`codecs.toml`); a *plugin* answers a
   question of the host (`plugins.toml`) or implements a strategy of its own
   (`strategies.toml`).

A module gets a request and gives an answer. It reads files below the game
folder through host calls and has no others: no writing, no network, no
processes. The host checks each answer before it uses it. An operation a plugin
proposes names files of the mod and a destination the package declared, never a
path; a deployment strategy that puts a file into an archive plans the new
archive, and the host writes it, has it verified and compares every other entry
before it replaces anything.

**Versions.** `sa-mod-manager-plugin-contract` holds both contracts: what a
package's files are written against and what a module is written against. It
names every operation, host call, request field and limit once; the host, the
sandbox and the module SDK read them there. The host accepts its own major
version and nothing newer than itself. A newer minor version only adds.

**Codecs have one owner.** A package uses its own codecs and those of the
packages it depends on. Two of them for one id are refused when the packages are
loaded. What an unrelated package declares makes no difference, so two authors
may choose the same id.

**When something is missing, the host says which.** `GameResolution` is
`Resolved`, `Ambiguous` (several packages claim the folder; commands refuse it
instead of taking the first), `MissingAdapter` (the game is known, its package is
not loaded) or `Unknown`. A package that does not load is reported with the
reason by `games`, `doctor` and `preflight`. A codec or plugin that is not there
is named together with the operation. There is no built-in game to fall back to:
without any package the manager starts and answers about profiles, order and
snapshots.

**Dependencies** (`depends`, with an optional version) add to a package. Lists
are joined with the package's own entries first; a single value is taken from a
dependency only where the package has none. Shared packages such as
`runtime-loaders`, `patch-payloads` or `volition-vpp` claim no game folder. A
missing, mismatched or circular dependency refuses the package.

The program spells no loader, script library or archive tool either: what they are
called and what their files look like is package data, and what their formats mean
is in a module. `tests/architecture.rs` checks every line of the program for this.
One file is excused, `published_names.rs`: it gives packages, settings, scripts and
module requests from before the names of today. Steam, Nexus, Vortex and Special K
are named, because they serve any game and are integrations of the program itself.

A capability the host does not know is accepted as an extension when the
package has `<id>.toml` or `<id>.json`. The host checks that the file can be
read and passes it to the package's plugins.

Archive packaging outside that flow is explicit: `tool-package export` writes a
package for the game's modding tool from a mod's source and never edits the game;
the format belongs to the package with that tool's `tool-package.toml`. Dependency
fetching is catalog/URL-explicit and hash-verified.

The window finds the installed games by itself, in the Steam libraries and beside the
open and the registered ones, and registers none; only a game outside of them has to be
registered to be found again.

The UI mirrors the descriptors: the Games page renders the discovered adapter,
variants, strategy ids, placement rules and dependency status; the tab of the folder loader
appears for a game whose package has a runtime with the capability
`folder-priorities`.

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
  `replace-bytes` edits a file that is no text, by the bytes that stand there.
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

The root package builds a library (`src/lib.rs`, crate `sa_mod_manager`) and thin
binaries that call it. `sa_mod_manager::run()` is the application entry point.
Tests and other hosts can depend on the engine or the package crate alone.

`sa_mod_manager_engine::api`, which the root crate offers as
`sa_mod_manager::api`, is the narrow embedding boundary, returning JSON text
rather than internal types: the portable experiment record and its
verification, comparison of two saved records, library provenance, a save
set's revision index, a save revision diff, and environment status/verification. Research harnesses, scripts and XVPE-side
consumers can use these from the engine crate, without the command line or the window.

## Layer boundaries

The compiler enforces the order of the layers. `tests/architecture.rs` enforces
what the compiler cannot see: which crate may appear in which manifest, that the
package layer names no game, that a codec is reached only through the package
that declares it, and that the window's libraries stay out of the engine.

What the design promises, and the test that shows it:

| Promise | Test |
|---|---|
| The program works without any package | `a_host_without_packages_still_answers_about_profiles_order_and_backups` |
| A new game needs no change to the program | `a_new_games_package_is_checked_installed_and_used_without_a_configured_folder` |
| A profile of a game nobody knows is kept | `a_profile_outlives_the_package_of_its_game` |
| A game from an outside package can be started | `an_external_package_game_can_be_launched_through_its_package` |
| A codec from an outside package runs in the sandbox | `a_codec_a_package_declares_runs_in_the_sandbox` |
| Removing a package leaves its profiles, and the program says what is missing | `a_profile_outlives_the_package_of_its_game`, `a_registered_game_without_its_package_names_what_is_missing` |
| Two codecs with one id are refused | `two_codecs_of_a_package_for_the_same_id_are_refused`, `a_package_and_what_it_depends_on_share_one_owner_per_id` |
| A module reads nothing outside what it was given | `an_executable_plugin_cannot_read_outside_the_install_through_the_binary`, `a_codec_reads_only_contained_install_files` |
| A module cannot have a file placed where its package does not allow it | `a_proposal_outside_the_package_or_the_declared_destinations_is_refused` |
| A package for a later minor contract works without what that contract added; another major one is refused | `what_a_later_manager_added_is_left_out_of_a_package_made_for_it`, `package_store_refuses_another_major_contract_as_skew_naming_both_versions` |
| A module for a newer contract is refused | `a_host_accepts_what_was_written_for_it_or_for_an_older_minor_version` |
| The program's own packages use the public contract | `bundled_package_plugins_use_checked_in_wasm_modules`, `tests/shipped_modules.rs` |

## XVPE boundary

The install engine and the remaining primitives stay local for now. The three
remaining **project-local** crates are named `sa-mod-manager-*`, not XVPE
contracts: canonical XVPE defines crates with the same concerns under different
APIs, and maintaining incompatible implementations under the same crate names
would make it impossible to tell which contract a consumer meant. The
subprocess builder has moved into `crates/sa-mod-manager-engine/src/platform/process.rs` as the first
dependency-free migration step; see `docs/plans/xvpe-migration.md` for the
gated repo-split plan (XVPE owns generic infrastructure and the host; this
repository retains game adapters).

- `sa-mod-manager-content-identity` — SHA-256 file/tree identity
  (`crates/sa-mod-manager-content-identity`, serde + sha2 only; no manager
  types). The manager keeps its reparse-point check and file selection in
  `crates/sa-mod-manager-engine/src/workspace/content_identity.rs` and delegates hashing and the canonical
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
  `crates/sa-mod-manager-engine/src/platform/process.rs`, not a workspace crate. It pipes stdout/stderr,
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
