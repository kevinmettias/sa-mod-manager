# Architecture review response — 2026-12-18

Source: a read-only architecture review of `dev` at `1073a8d`. Its central
finding: the manager has an adapter abstraction, but game identity is still a
closed enum that determines behavior, and the strategy selection it reports is
mostly descriptive. This page records what changed against the review's
priority list and what remains.

## Status summary — 2026-12-20

- **Compiled fallbacks:** package data now drives discovery, placement, saves,
  bootstrap, diagnostics, launch, hazards, readme vocabulary and component
  rules; package-less behavior reports missing capability. Additional compiled
  fallbacks are now package-declared: `compiled_save_codec` (GTA SA save),
  `compiled_img_archive` (GTA SA IMG), `compiled_save_recency` (GTA IV save
  ordering) and `compiled_special_k` (Special K status/logs and local wrapper). Removing
  `gta-sa` while other packages remain loaded is smoke-tested to remove save and
  IMG support.
- **`GameAdapterId`:** removed entirely; open game ids and package metadata are
  the only game identity. Strategy ids are open package data and the extracted
  strategy crate is optional in the core build.
- **Built-in codecs:** implementations live in independent codec/builtin crates,
  run through the same JSON plugin contract with host validation, and external
  modules override compiled ids. Package `codecs.toml` declarations are the
  source of active built-ins; the core test helper no longer hardcodes them.
- **`TargetKind` / `Component`:** open keyed types with associated built-in
  constants and package/custom ids and destinations.
- **General plugin contract:** codec operations plus host-validated
  `validate_proposal`, `validate_deployment_plan`, `validate_launch`,
  `validate_save_restore`, `classify_entry`, `analyze_conflict`,
  `transform_archive_entry`, `validate_mod_removal`, `validate_rollback`,
  `validate_bootstrap_install`, `validate_bootstrap_uninstall`,
  `validate_adopt`, `validate_update_apply`, `validate_update_rollback`,
  `validate_import`, `validate_environment_delete`, `validate_trash_restore`,
  `validate_trash_delete` and `validate_state_restore`; validation covers
  managed and VFS launches, save-set materialization, explicit rollbacks and
  destructive state/trash operations. The same contract now has extension
  operations beyond verdicts: `propose_operations` (host-validated install
  operations appended to plans before digesting), `discover_install`,
  `resolve_placement`, `resolve_saves`, `resolve_bootstrap`,
  `resolve_deployment`, `resolve_load_order`, `resolve_conflicts`,
  `resolve_launch` and `semantic_merge` (host-validated merged-content
  proposals in conflict diff reports). Placement, saves and bootstrap
  strategies join deployment/launch/conflicts/load-order as extensible
  strategy concerns with `Custom` package-contributed ids in `strategies.toml`,
  and each package plugin can implement the corresponding sandboxed operation.
- **Extraction:** game/tool-specific crates are optional dependencies bound to
  default Cargo features, and the core builds with `--no-default-features`;
  adapter package data directories are self-contained but still live in this
  repository rather than separate repositories.
- **Boundary enforcement:** compile-time feature boundaries plus architecture
  tests enforce optional `dep:` bindings and forbid non-generic unconditional
  workspace dependencies; CI checks `cargo check --locked --no-default-features
  --all-targets` so the generic core and feature-gated tests cannot regress.
- **Contract/rejection coverage:** combined third-party plugin smoke fixture
  covers incompatible contract at load, invalid proposal/plan verdicts,
  unauthorized file access, runtime contract-export incompatibility and launch
  validation through the binary.

## Landed

| Priority | Item | State | Evidence |
|---|---|---|---|
| P0 | Consolidate save classification and protection | Done | `SaveSpec::matches_file_name` / `slot_for_file_name` is the single package-driven predicate, executed through the resolved `SaveStrategy`; `GameContext::is_save_file_name` prefers the loaded package's `saves.toml` spec so external games use the same classification. Scanning, snapshots, package classification, copy protection, conflict protection, manual payloads and session capture ask it. Saints Row 3 `.sr3s` is recognized everywhere. |
| P0 | Make strategy selection authoritative | Done | Each capability policy file (`placement.toml`, `deployment.toml`, `load-order.toml`, `conflicts.toml`, `launch.toml`, `saves.toml`, `bootstrap.toml`) declares the strategy it executes. The loader resolves each id to a typed strategy enum (`PlacementStrategy`, `DeploymentStrategy`, `LoadOrderStrategy`, `ConflictStrategy`, `LaunchStrategy`, `SaveStrategy`, `BootstrapStrategy`) and rejects an id the host does not implement; execution dispatches on that enum (placement map resolution, save rule scan, bootstrap verification rules, and the existing strategy dispatch) and `StrategySelection::for_package` reports the same enum's `id()`. There is no separate `game.toml [strategies]` table (the loader rejects it). The nomos `strategy-selection-is-typed` rule guards `// strategy-selection:` fields against regressing to free-form text. |
| P1 | Open game and capability identifiers | Done | `GameId`, `PackageId`, `VariantId`, `CapabilityId` and `CodecId` in `crates/sa-mod-manager-engine/src/model/identifiers.rs`; `LoadedPackage` carries the open `game` and a package-declared `compiled_adapter` flag (`GameId::known_adapter` and the `ALL_ADAPTERS` constant are removed); `GameAdapterId` has been removed entirely (tests use open game-id fixture constants); no source or test references remain, and a regression test keeps game-id string comparisons and compiled-adapter bridging out of production. Capability kinds are extensible: an undeclared-to-host capability id is accepted when the package supplies `<id>.toml` or `<id>.json`, validated and exposed through `LoadedPackage.extension_capabilities`. |
| P1 | Package-driven discovery and variants | Done for external packages | `discovery.toml` (executables, nested roots, loaders) and `variants.toml`; `GameResolution { Resolved(GameId), Ambiguous, MissingAdapter, Unknown }` resolves both compiled and external package games to open game ids, with `MissingAdapter` for a known game whose package/adapter is absent; `games` lists external installs with their `game.toml` display names; external executables resolve and actually launch through `prepare-run --launch` (smoke-tested with a real executable), `game version` reports the external package's game id, variant and display name, and manual-payload analysis classifies a shipped external-package executable from the resolved package's discovery/variants, and the desktop UI's game descriptor, left game-setup summary, install registration and header variant selector recognize external-package installs with their variants. |
| P1 | Replace implicit SA defaults | Done at the review's six sites | Compatibility catalog, manual payloads, readme installer rules, save-root discovery, unplanned-payload checks and launch executable resolution no longer assume SA for an unresolved root; planning resolves `PlanPlacement` once (compiled adapter, package map, historical fallback); a root matching more than one game is refused by CLI commands, workspace state setup, UI state loading/actions, instance resolution and `GameContext` itself (`ensure_unambiguous_root`); `GameContext` carries the ambiguity state and never returns the first matching package, while `games` still lists it. |
| P2 | Externalize executable, folder and classification data | Done | Bundled and external packages declare discovery executables/loaders, placement destinations and readme vocabulary, component rules, compatibility/content rules, hazards, saves, launch, bootstrap, diagnostics, adoption and runtime infrastructure. Loaded package data is the only source for those engines; compiled fallbacks were removed or explicitly package-gated (`compiled_save_codec`, `compiled_img_archive`, `compiled_save_recency`, `compiled_special_k`, `compiled_readme_heuristic`, `compiled_version_detector`). |
| P2 | Generalize components and destinations | Done | `TargetKind` carries only the engine-wide `BOOTSTRAP` and `DIRECT_MANAGED` states; every content destination is an open package id. `TargetStrategy` is an open typed strategy whose content routes come from package `components.toml` rules (`strategy`, `label`, `role`, `note`, `source_root`, `route`, `root_only`), dispatched by the generic routed-component detector. `Component` is an open keyed type with no production built-in ids; detectors, planning, content categories, adoption and preflight query package-declared roles (`loader`, `loader-content`, `plugin`, `script*`, `hook-script`, `archive-replacement`, `script-data`) instead of naming game families. Placement data declares `loader_destination`, `apply_order`, `runtime_providers` and `[runtime_requirements]`; `honest_target_kind` is removed and runtime-gated destinations fall back generically. |
| P2 | Remove human-readable strings from execution | Done | Typed `TargetStrategy` on `InstallCandidate`; planning groups and orders candidates by `CandidateRootKey` (source root, typed `TargetStrategy`, package component) and overlay ordering compares typed targets/components. `target_strategy` is written only for reports and read only by the report renderer; `TargetStrategy::from_label` was removed. Regression tests prove labels cannot change candidate merging or overlay ordering. |
| P2 | Resolve strategies once per operation | Done for planning and analysis | `PlanPlacement` resolves placement once per build; `GameContext` resolves the install and external packages once per operation for analysis, bootstrap, doctor, inspection, launch, adoption and save policy. |
| P3 | Externalize save, bootstrap and diagnostic policies | Done | `saves.toml`, `bootstrap.toml`, `diagnostics.toml`, `adopt.toml` and `load-order.toml` drive bundled and external packages; package-less probes and selective package-removal smoke tests show missing-capability or neutral behavior instead of compiled game policy. |
| P3 | Package dependency resolution | Done | `depends` supports id and `id <op> version`; missing/mismatched/cyclic dependencies reject the package; `PackageSet::dependency_order`; dependency packages contribute additive `hazards` rules, `launch` programs/launchers and `compatibility` manual-payload/tool-step rules through `PackageSet::resolved` (game rules win on id collisions; launcher entries and tool-step extensions are unioned), exercised by shared `rockstar-update-overlay` and `rockstar-launcher` (GTA IV/V), `volition-vpp` (Saints Row 2/3/Remastered), and `patch-payloads`/`openiv-payloads` rules shared across the affected games, plus `volition-loose-placement` supplying shared destinations and overlay folders to the Saints Row packages, `rage-asset-families` supplying shared compatibility asset families, and `saves` lists/inclusions composed from dependencies (`rockstar-profile-saves`, `sr3-save-names`); the same resolution merges `game` metadata, `readme` vocabulary, `discovery` executables/loaders/directories, `bootstrap`/`diagnostics` checks and logs, `adopt` folders/items, `components`, `variants`, `codecs` and fallback scalar policies, and every package-data consumer (game context, external install discovery, destination maps, codec declarations, save-layout routing) reads resolved packages. Bundled dependencies carry explicit version ranges and a guard test enforces that packages depend only on shared (non-game) packages, matching the MM-D18 repository-boundary rule. |
| P4 | Codec registry keyed by CodecId | Done (host-side) | `CodecId` and typed `CodecRegistry`/`CodecRoute` replace ad-hoc string dispatch in `CodecSet`. |
| P4 | Sandboxed executable extensions | Done | `codecs.toml` declares external codec modules with id, module file and contract version (`1.0`); all official codecs now ship as checked-in sandboxed WebAssembly modules from `sa-mod-manager-wasm-codec-guest` (positions, radar, GTA V save and Saints Row CTS/CDS/PEG/VBM), and imported modules execute in a fuel-limited, memory-limited `wasmi` sandbox through the JSON `alloc`/`run` contract with read-only contained `read_file`, `file_size`, `read_file_range`, `list_directory`, `sha256_file` and bounded `find_sha256_window` imports; resolution, progress, save-layout and world-map paths invoke codecs, external declarations override built-ins with the same id/family, and tests cover decryption, structured protocol responses, response-length validation, overrides, contained reads/path denial, invalid modules and the Wasm ABI; package plugins additionally run host-validated `validate_proposal`, `validate_deployment_plan`, `validate_launch`, `validate_save_restore`, `validate_mod_removal`, `validate_rollback`, `validate_bootstrap_install`/`uninstall`, `validate_adopt`, `validate_update_apply`, `validate_import`, `validate_environment_delete` and `validate_trash_restore`, plus `classify_entry`, `analyze_conflict` and `transform_archive_entry`; the contract also provides host-validated operation proposals (`propose_operations`), discovery (`discover_install`), plugin-backed placement, save discovery, bootstrap, load-order, deployment, launch and conflict strategies (`resolve_placement`, `resolve_saves`, `resolve_bootstrap`, `resolve_deployment`, `resolve_load_order`, `resolve_conflicts`, `resolve_launch`) and semantic merge proposals (`semantic_merge`); the external-package smoke run proves a module attempting to read outside the install root is refused through the binary. |
| P5 | Separate adapter repositories | Host support done; repository split not started | Packages load from configured/installed/bundled roots with precedence, contract checks, content identity and dependency resolution; adapter package directories remain in this repository pending extraction to independent repositories. |

## Acceptance test

`tests/smoke_cli.rs::an_external_package_game_is_discovered_and_placed_by_its_package`
creates a fictional `the-seventh-game` package declaring game/readme metadata,
discovery, placement, components, variants, bootstrap, saves, diagnostics,
codecs, load-order, adopt, compatibility, hazards, deployment, conflicts and launch
policies, and runs the real binary through discovery, `game` inspection and
version detection, `init`, save discovery/snapshot/restore (package snapshot exclusions omit matching saves), bootstrap verify, doctor diagnostics
and log findings (including active-profile launch-target and save-root checks), completion gate and state/provenance reports naming the external game id, profile bundle export/import round-trip and wrap export recording the game id with refusal when imported into another game, preview, import/classification/placement, variant refusal,
load-order solving (the package policy overrides reversed profile orders),
adopt, `prepare-run`, `rollback`, `cleanup-run`, registration by `games --register`, selection
by display name through `--install`, package removal with profile/save
preservation plus a missing-adapter error for the registered instance, and a
package-declared `save-layout.toml` decoding a save body through its sandboxed
WebAssembly codec module (built from WAT in the test binary). It
also declares a shared dependency package whose compatibility rule makes a
payload a manual step and whose hazard rule surfaces in `preflight` (alongside
a file-conflict warning between two external-package mods claiming one target),
proving dependency capability composition and conflict reporting work for
external packages. The same
payload carries copies of the external executable and declared loader, and
`prepare-run` leaves both originals untouched, proving package discovery feeds
copy protection. `tests/smoke_cli.rs::an_external_package_game_can_be_launched_through_its_package`
inspects the real external-package executable and its package-declared loader
with `engine inspect`, binds the profile to the package variant, then starts
and waits on the variant's executable through its package's discovery and
launch policy. Ambiguous roots are reported by `games`
and refused by commands that address the root, with a smoke test for both.

Remaining for a full acceptance match: moving adapter packages into
independent repositories (P5 — packages already follow MM-D18 boundaries, load
from configured roots, and are self-contained directories ready to move).

## Current state against the later review gaps

1. **Compiled fallback policies:** bundled packages now own discovery, variants,
   strategies, placement, compatibility, saves, bootstrap, diagnostics, adopt,
   launch, hazards (plus semantic compatibility catalog rules for any resolved
   game, not only the legacy SA install path), loader/readme vocabulary, component rules (including CLEO
   script and plugin extensions and ASI-loader/proxy names, ModLoader mergeable
   and override-only data files), path context
   hints, detection-only dependency catalog (filtered by the resolved game's
   package rather than ModLoader-runtime metadata), infrastructure checklist,
   runtime scan folders and runtime-owned infrastructure file names for
   unmanaged-overwrite reports, loader
   markers/search folders, doctor missing-check severities/titles and GTA SA
   CrashInfo log tails in diagnostics,
   runtime library preflight rules (including target
   folder matching from the package runtime entry, package loader markers in the
   missing-loader warning), adoption inventory paths/folders/runtime files/warnings
   and `mods-tree` root folders, package baseline folder/extension rules,
   package bootstrap executable names, ModLoader folder/config/log layout across
   readers, priority writes, doctor/overwrite checks and environment activation,
   CLEO runtime folder/ASI/subfolder layout
   (plugins, modules, text, saves, config file, opcode database and log file), CLEO5
   marker files, bundled-plugin prefix/extension, bundled plugin checklist,
   legacy plugin blacklist, highlighted config-key notes and script-extension
   version labels from infrastructure and placement data; CLEO plugin
   placement and the preflight CLEO4-target warning also read the resolved
   layout paths rather than compiled `CLEO/` literals
   for baseline, doctor version and startup checks, readme runtime-step vocabulary (shared `readme-runtimes` package), package script hooks and
   loader search folders for online-safety checks, readme target words,
   asset-folder names, game-directory names, package-layout insight rules and
   requirement targets, runtime loader names and doctor profiles. Root resolution matches every loaded package,
   compiled or external, through its declared discovery spec; there is no
   compiled executable-marker fallback. Removing a compiled package removes
   its root recognition entirely, and a registered game id without its package
   reports `MissingAdapter` (both smoke-tested through the binary), and a
   package-removal matrix smoke test removes each bundled adapter package in
   turn and verifies discovery loses exactly that game rather than retaining
   compiled detection; another smoke test removes the shared
   `component-recognition` package and verifies package-independent detectors
   no longer classify ASI, CLEO plugin/script or ModLoader tree entries,
   including the unmanaged root-ASI adoption inventory. Removing a shared
   policy package (`runtime-loaders`, `readme-runtimes`) rejects dependent
   adapter packages with the missing dependency named and leaves no compiled
   game discovery behind (smoke-tested through the binary).
   Built-in game-directory detection now reads `game_directories` from the
   loaded package's `placement.toml` (declared for GTA SA, IV and V); without
   a loaded package there is no compiled game-directory vocabulary. ModLoader
   tree and runtime-ASI recognition, build-time ModLoader container collapsing,
   option-payload routing and wrap-manifest folder re-homing derive their
   segment words from the loaded package's ModLoader component rule, and plain
   CLEO script detection derives
   its root-folder words from the CLEO component rule instead of hardcoded
   words. COW base-folder pruning, content-viewer grouping, ASI/CLEO content
   categorization and package-shape top-level/content detection likewise match
   ModLoader/ASI/CLEO component rules from package data (content extensions
   come from component-rule suffixes plus generic media formats), and plugin-config
   sibling/mirror detection derives plugin extensions from ASI/CLEO component
   rules and mirrored game folders from package `readme_asset_folders`;
   duplicate-plugin preflight classifies ASI/CLEO-script targets and ModLoader
   folders from the same package rules, and readme ordering phrases treat
   package-declared loader words as generic continuations. Readme
   target-to-source inference no longer carries compiled target/extension
   tables: packages declare `[[source_hint]]` rules in `readme.toml` (shared
   rules live in the `readme-runtimes` package and merge through dependencies,
   with shared rules used when no game package resolves); source hints may also
   declare target mention phrases (used for `gta3.img` aliases). Readme CLEO and
   ModLoader wording hints derive from the loaded component rules (the
   ModLoader rule declares its spaced and hyphenated readme spellings), and
   scripts/plugins folder-word mentions use the loaded package's declared
   readme target paths, and the ASI readme hint matches package-declared
   component suffixes. The install guard reports missing package recognition
   rather than listing compiled game names. The root crate no
   longer directly depends on the CLEO dependency-parser or CLEO diagnostics
   crates, which are consumed only through `sa-mod-manager-cleo-runtime`.
   Engine inspection's loader-file inventory is likewise built from the
   loaded packages' discovery loaders, infrastructure loader/runtime/script
   hooks and hazard-declared loaders instead of a compiled loader-name list. Content
   analysis risks are package-driven too: executable replacement uses the
   resolved packages' discovery executables and package `compatibility.toml`
   `[[content.risk]]` rules (shared OpenIV assembly/IMG archive and binary
   patch rules, GTA SA mission script rule), while only the generic
   installer/script-extension check remains host-owned and loader/proxy names
   read package discovery data. Detection conventions for plugin config names
   (`plugin_config_names`), main-script replacements
   (`script_replacement_suffixes`), image-replacement folder and suffixes
   (`image_replacement_folder`/`image_replacement_suffixes`) and wholesale
   archive suffixes (`wholesale_archive_suffixes`, merged from dependencies
   such as `volition-vpp`) are package compatibility data; those compiled
   detectors no longer fire when the resolved package does not declare them.
   Compiled CLEO plugin/module/save/text, ASI, script-folder and ModLoader
   detectors match through loaded package component rules, so removing the
   component-recognition package removes those behaviors instead of leaving a
   compiled fallback active; base CLEO script detection still uses the host
   first-folder/extension shape but stays inactive unless the package declares
   the CLEO component. The compiled `neutral_manual_rule` fallback was removed:
   manual-payload tool rules come only from the resolved package (or its
   dependencies), so an unresolved root now reports no compiled OpenIV/xdelta/
   packfile tool rules. OpenIV scaffold labels (`ui.openiv_target` and
   `ui.openiv_game_name`) are package metadata too: GTA IV/V declare them and
   `oiv export` refuses an unresolved root instead of writing a compiled
   `GTAIV` target/README label. The default RPF content extension list is
   package metadata (`ui.openiv_extensions`) as well; export requires it and
   `is_oiv_file_content` no longer carries a compiled extension table. The compiled save strategy kinds and their
   scan/snapshot/location tables are test-only parity data excluded from
   production builds (`game_strategies::saves` is `#[cfg(test)]`), and the
   legacy GTA SA bootstrap executable/essentials collectors are `#[cfg(test)]`
   parity data only. Compiled
   host implementations that consume this data remain for built-in detectors
   and some doctor collectors (GTA IV, GTA V, Saints Row, GTA SA install
   checks, ModLoader ini/log findings and unmanaged ModLoader-folder matching
   now come from the independent `sa-mod-manager-game-doctors` crate); the
   GTA SA readme compatibility statement parser lives in the independent
   `sa-mod-manager-gta-sa-readme` crate and the compatibility hint records the
   resolved game identity as its adapter (no implicit SA adapter literal);
   built-in codec implementations live in their own workspace crates.
2. **`GameAdapterId` in the core:** it has been removed entirely; production
   code and tests use open game ids and fixture constants, installs and
   packages carry the open `GameId`, and whether a package drives a compiled
   host adapter is package-declared (`compiled_adapter = true`) instead of
   matched against a compiled game-id table.
   Compiled placement/overlay/readme-path strategy tables, the per-game
   placement strategy enum and the compiled save-strategy table are likewise
   `#[cfg(test)]` parity data; production placement and saves go through
   package data, and a game
   without a `load-order.toml` gets the neutral no-policy ordering rather than
   the historical compiled San Andreas fallback.
3. **Built-in codecs:** which built-ins are active is package-declared through
   `codecs.toml` (`[[builtin]]`); the core test helper no longer carries a
   compiled declaration list, and the parity test instead checks every bundled
   package declaration against `sa-mod-manager-builtin-codecs::implementations()`
   (and every implementation against the declarations). All built-in codec
   implementations live in workspace
   crates (`sa-mod-manager-gta-v-codec`, `sa-mod-manager-gta-sa-codec`,
   `sa-mod-manager-volition-codecs`) and are exposed by
   `sa-mod-manager-builtin-codecs` as `NativePlugin` implementations of the
   same JSON operation contract (`source_identity`, `map_image`,
   `decrypt_save`, `item_names`, `marker_positions`) the sandboxed external
   codec modules use. The plugin host enforces the same contract version,
   request encoding and response validation for native and sandboxed codecs,
   and core has no direct dependency on the game codec crates or their
   wrapper types. All official codecs (GTA SA positions/radar-tiles, GTA V
   save and Saints Row 2 CTS/CDS/PEG plus Saints Row 3 VBM) now ship as
   sandboxed WebAssembly modules compiled from the
   `sa-mod-manager-wasm-codec-guest` Rust guest crate (checked-in module bytes
   under `sa-mod-manager-builtin-codecs/modules`, run under the same sandbox
   limits and host validation); the guest reads loose `Mods` files, `VPP_PC`
   v4/v6 archives and IMG sectors through the contained filesystem ABI
   (including contained-file `sha256_file` digests and a bounded
   `find_sha256_window` executable scan for GTA V's runtime key), decodes
   PNG/JPEG radar tiles and GEKV v10/v13 DXT1 textures, and decrypts GTA V
   saves through the shared GTA V codec crate. The sandbox filesystem ABI
   exposes contained `file_size`, range reads, JSON directory listings, file
   SHA-256 digests and bounded sliding-window SHA-256 scans alongside
   whole-file `read_file`, all bounded to the install root, and
   executes module calls on
   a bounded sandbox worker stack. The `builtin-codecs` Cargo feature is on by default
   and binds the builtin codec crate; `--no-default-features` builds the core
   library and binary without the official codec crates (external sandboxed
   codecs remain available, while package-declared builtins report unavailable).
4. **`TargetKind` / `Component` enums:** package component rules are matched
   before compiled detection, so a package can claim any path (including ones
   built-in detectors recognise) with an open `ComponentId` and route it
   through `DestinationMap`; executable classifier plugins run even earlier.
   Component recognition rules can carry an open `Component::Custom(ComponentId)`
   family from shared package `components.toml` rules, and planning targets can
   carry an open `TargetKind::Custom(DestinationId)` for package component rules
   and open `.wrap` manifest kinds. Readme copy target words declared in a
   package's `placement.toml` (`[readme_targets]` or `[destinations]`) resolve
   through that package's destination map as custom kinds too (smoke-tested
   through the external-package binary fixture); even canonical readme target
   words become destination kinds only when the loaded package declares that
   destination key. Built-in placement/runtime decisions read
   package data, including `game_directories` for built-in game-tree detection;
   built-in detector/classification logic still produces the built-in
   `Component` and `TargetKind` vocabularies for paths no package rule claims
   (and component recognition itself is package-driven).
5. **General executable plugin contract:** packages can declare executable
   `plugins.toml` modules and named operations beyond codecs; the sandbox
   invokes them with generic JSON requests and every `operation propose-*`
   command runs `validate_proposal` plugins before writing a proposal (with a
   rejecting plugin smoke-tested through the binary). Classification also invokes
   package-declared `classify_entry` plugins before built-in detection, routing
   the returned open `ComponentId` through the package destination map
   (smoke-tested through the binary with a package-declared destination).
   `analyze_conflict` plugins contribute validated warnings to preflight
   (smoke-tested through the binary alongside the rejecting proposal plugin).
   `transform_archive_entry` plugins rewrite extracted archive entries during
   import staging (unit-tested for rewrite and invalid-hex rejection, and
   smoke-tested as a pass-through plugin on the external package), and
   `validate_launch` plugins can accept or reject a launch before the game
   process starts, and `validate_save_restore` plugins can accept or reject a
   snapshot restore before any live save changes (both unit-tested and
   smoke-tested through the binary). Proposed deployment plans are validated
   through the same contract too: `validate_deployment_plan` plugins receive
   the preview plus per-file placements before a `prepare-run` materializes
   or an environment build starts, and must return `{"accepted": bool}` (a
   rejecting and a malformed verdict are unit-tested, and rejection through
   the binary is smoke-tested with a third-party package plugin).
   `propose-*` operations additionally run `validate_proposal` plugins before
   writing a proposal, `remove_mod` runs `validate_mod_removal` plugins before
   touching profiles or folders, explicit `rollback` / `cleanup-run` commands
   run `validate_rollback` plugins before restoring or removing any destination
   file, `bootstrap-install` / `bootstrap-uninstall` run
   `validate_bootstrap_install` / `validate_bootstrap_uninstall` plugins before
   changing game-folder files, `adopt apply` runs `validate_adopt`
   plugins before writing local packages or profiles, update batches run
   `validate_update_apply` plugins before snapshots, batch records or imported
   sources are written, and package imports run `validate_import` plugins
   before staging or writing library/mod records, and `environment delete`
   runs `validate_environment_delete` plugins before moving a deployment to
   trash, `trash restore` runs `validate_trash_restore` plugins before moving
   trashed files back, `trash empty`/`trash delete` run
   `validate_trash_delete` before permanent deletion, update batch rollback
   runs `validate_update_rollback` before restoring versions/profiles, and game
   state restore runs `validate_state_restore` before replacing state files
   (accept, reject and malformed verdicts unit-tested for each). Further
   host-validated operations remain open as new mutation paths are added.
6. **Repository/plugin extraction:** packages are self-contained directories
   loadable from configured roots, all game-owned codec crates
   (`sa-mod-manager-gta-v-codec`, `sa-mod-manager-gta-sa-codec`,
   `sa-mod-manager-volition-codecs`), the builtin plugin binder
   (`sa-mod-manager-builtin-codecs`), the CLEO bytecode dependency analysis
   crate (`sa-mod-manager-cleo-deps`), the CLEO log/config/FXT parsers
   (`sa-mod-manager-cleo-diagnostics`), the CLEO runtime detection, inventory
   and health crate (`sa-mod-manager-cleo-runtime`), the ModLoader ini,
   priority, log, managed-profile/stale-section pruning, folder-ordering and
   sandbox-path config crate
   (`sa-mod-manager-modloader-ini`), the GTA SA executable version detector
   and executable-version-to-variant mapping (`sa-mod-manager-gta-sa-version`),
   the shared safe-name helpers in
   `sa-mod-manager-content-identity`, the executable plugin
   sandbox host (`sa-mod-manager-plugin-host`), the conflict/deployment/launch/load-order
   strategy crate (`sa-mod-manager-game-strategies`), and the game doctor
   findings crate (`sa-mod-manager-game-doctors`, covering GTA IV, GTA V and
   Saints Row findings plus GTA SA baseline/dependency/infrastructure/version/
   CLEO install checks, ModLoader ini/log classification and unmanaged-folder
   matching and part of the CLEO dependency/runtime crates; core supplies
   package-resolved runtime log names, provider hints, adopted runtime-patch
   names, baseline/dependency/infrastructure data, decoded ini/log text,
   imported-mod/override/installed-folder inputs and file-reading/PE helpers
   and maps its plain findings into the report), the GTA SA readme compatibility
   parser (`sa-mod-manager-gta-sa-readme`), and the Special K status/log
   inspection plus local GTA SA wrapper installation, status and marker
   handling (`sa-mod-manager-special-k`, with core implementing a small host
   trait over its environment overlays and profile state) are extracted
   workspace crates, and the architecture test forbids them from depending on
   the app. Core no longer
   depends directly on the game codec crates, the script-logs crate (consumed
   by the game-doctors crate), or contains their wrapper types; the
   `game-doctors` Cargo feature now binds the optional game-doctor crate, so
   `--no-default-features` excludes GTA IV/V/Saints Row/GTA SA doctor
   inspection too. The default `special-k` feature now gates
   `sa-mod-manager-special-k`: a generic core keeps the status type shapes and
   reports the capability unavailable instead of compiling the Special K
   inspection or local-wrapper crate.
   No game is in an independent repository, and the readme-analysis host code,
   built-in detector/classifier logic and package data stay in this crate.
7. **Structural boundary enforcement:** compile-time Cargo feature boundaries
   plus manifest architecture tests enforce optional game/tool crates, and the
   production source scan keeps game-id string matching out of core. The
   architecture test includes the
   new builtin codec crate in the independent-crate guard. The `builtin-codecs`
   Cargo feature makes the official codec crate optional at the manifest level,
   and the default `game-support` feature makes the GTA SA IMG archive
   crate, GTA SA version-detector and readme-parser crates and GTA IV
   save-recency crate optional (a capability-free generic core reports IMG
   archive operations unavailable, falls back to an unreadable version type,
   no readme heuristic, and no GTA IV save-recency tie-break), while the default
   `game-doctors` feature gates the optional game-doctor crate
   (GTA IV/V/Saints Row findings, GTA SA install checks and ModLoader doctor
   findings, plus Steam install-state, Special K injection/local-wrapper and
   game-version compatibility findings) and the package/workspace wiring that
   feeds it; those Steam/Special K, game-version and local-wrapper collectors
   are cfg-gated behind `game-doctors` so the no-default-features core builds;
   core doctor modules no longer mirror the ModLoader log
   classification enums or the Special K test-path shim modules, the default
   `special-k` feature makes the Special K crate optional, and the default
   `cleo-runtime` feature makes the CLEO runtime crate (with its transitive
   CLEO dependency and diagnostics crates) optional — without it the generic
   core has no CLEO layout, reports no CLEO runtime, no CLEO diagnostics and
   refuses the script inventory; the default `modloader-ini` feature makes the
   ModLoader INI parser/renderer crate optional — without it the generic core
   keeps empty parser/stub renderers and no stale-profile pruning; `cargo check
   --no-default-features --all-targets` builds the core library, binary and
   feature-gated tests without the official codec crates,
   script-logs crate, compiled game doctor collectors, Special K crate, CLEO
   runtime crate, ModLoader INI crate or strategy-identifier crate (the
   default `game-strategies` feature makes that crate optional, with core
   keeping the same open strategy ids when it is off), and the default
   `gta-sa-save` feature makes the GTA SA save codec crate optional (without it
   save inspection/editing report the capability unavailable and metadata
   lookup returns none).
   The architecture suite scans every bundled package manifest and asserts
   that compiled fallback flags live only in the package manifests that own
   them (`gta-sa` for save/IMG/Special K local/readme heuristic/version
   detector, `gta-iv` for save recency) and are not silently enabled by any
   other bundled or shared package. The architecture suite
   (`tests/architecture.rs`) now gates the manifest
   boundary itself: every game/tool-specific workspace dependency must be
   optional and bound to a `dep:` feature, and only the generic
   identity/filesystem/record-log/plugin-host crates may remain unconditional.
   Core source retains only thin feature-gated host adapters (doctor report
   wiring, Special K/save facades and package-driven adopt/preflight modules)
   that connect optional crates to core state types; no game implementation is
   compiled into the generic core build.
8. **Minor codec/contract points:** external modules override compiled ids
   and compiled pattern families (unit-tested for both exact ids and family
   matches, and smoke-tested through the binary using a bundled builtin id);
   runtime contract-mismatch, invalid-response and rejected-operation validation
   are covered in unit and smoke tests; plugin declarations reject unsupported
   contracts and plugin execution rejects incompatible contracts before running,
   and malformed plugin verdicts are refused by the launch and restore host
   operations (and smoke-tested through the binary);
   a plugin attempting a read outside the install root is refused by the host
   and smoke-tested through the binary, and the smoke suite rejects a package
   declaring an incompatible plugin contract. A combined third-party plugin
   smoke fixture (`a_third_party_plugin_package_enforces_all_rejection_paths`)
   exercises incompatible contract rejection at package load, invalid proposed
   operations, unauthorized file access through the binary, rejection of a
   proposed deployment plan (with no run journal written), and refusal of a
   launch plugin module that lacks the runtime contract exports in one package
   lifecycle. The managed `prepare-run --launch` path and the VFS provider
   launch path now run the same package-declared `validate_launch` plugin
   validation as the direct/environment launch paths, so third-party launch
   validation cannot be bypassed by choosing a managed run or VFS mounts. The
   Steam shim's unmodded `No mods` launch now invokes the manager's
   `launch-check` command before spawning the game, so it also honors
   package-declared launch plugins. Save-set revision materialization now runs the same package-declared
   `validate_save_restore` plugin validation as snapshot restore before any
   live save file is touched. Direct `install --permanent` now runs the
   package-declared `validate_proposal` plugin validation before applying its
   install plan, closing the bypass around `operation propose-deploy`.
   Further rejection coverage for plugin operations remains open as those
   operations are added.

## Compiled fallback removal milestones

Compiled game policies were removed or made explicit package manifest
opt-ins so the host still runs cleanly when the staged `packages/` directory
is absent. A package-removal smoke gate
(`removing_all_packages_leaves_no_compiled_gta_behavior`) runs the binary
against empty package roots and proves discovery, component/risk analysis,
placement planning and manual-payload classification expose no compiled GTA,
CLEO, ModLoader or OpenIV behavior; a readme line naming the old GTA SA root
phrase stays unresolved instead of gaining a target. The same package-less
fixture also proves
bootstrap verification reports no checks, doctor reports no findings,
preflight reports no blockers, init rejects the folder by naming the missing
game package, ModLoader config operations refuse without a package runtime,
save inspection refuses the compiled GTA SA save codec because
no loaded package declares `compiled_save_codec = true`, and asset inspection
refuses the compiled GTA SA IMG archive codec because no loaded package
declares `compiled_img_archive = true`. Compiled GTA IV save recency parsing
is likewise enabled only by `compiled_save_recency = true` (declared by the
bundled `gta-iv` manifest), so without it save times keep their recorded order
and no GTA IV save headers are decoded. The compiled Special K support and
local wrapper are likewise enabled only by `compiled_special_k = true`
(declared by the bundled `gta-sa` manifest); without it status/logs,
session notes and install/remove/status/launch restore report the missing
package capability or stay neutral. The compiled readme
compatibility parser and game-version detector are enabled only by
`compiled_readme_heuristic = true` and `compiled_version_detector = true`
(declared by the bundled `gta-sa` manifest), so external package games do not
inherit those compiled probes unless they opt in; bootstrap executable
version checks and the game infrastructure checklist likewise skip the
compiled detector without that flag. All these compiled fallbacks are enabled
by package data rather than implicitly, and removing the package leaves only
the missing-capability or neutral behavior. A selective-removal
smoke test keeps the other bundled packages loaded while removing `gta-sa`
and proves save and IMG archive inspection still refuse the compiled codecs,
so another package's presence cannot reactivate fallbacks.

1. **Stage 0 — package availability:** embed or stage the bundled packages for
   every executable/test entry point, then add a strict test asserting a
   compiled adapter whose package is absent resolves as `MissingAdapter`
   instead of using compiled behavior. Cargo test/run staging now resolves the
   repository `packages/` root through `.cargo/config.toml`, the release CI zip
   already stages packages beside the executables, and a unit test proves the
   cargo environment exposes the bundled packages (exposing and fixing the
   GTA SA package overlay-tree parity bug via `overlay.preserve_source_trees`).
   `resolve_game_at` / `resolve_game_id` now report `MissingAdapter` for a
   compiled install whose adapter package is not loaded, `game_root_is_recognized`
   requires the compiled adapter's package (registered-instance and launch
   recognition), and tests assert both missing-package and bundled-package
   states; `GameContext::has_resolved_game` also requires the loaded compiled
   package. The direct compiled discovery helpers were then removed as well.
2. **Stage 1 — data fallbacks (removed):** compiled discovery, launch, runtime
   loader-name, save-rule and component-recognition fallbacks were removed as
   stage 0 passed. Readme loader names/veto/free phrases now come only from the loaded
   package's `readme.toml` (the compiled phrase module is test-only parity
   data), including no implicit ModLoader vocabulary for an unresolved folder. Component recognition rules now come only from loaded packages'
   `components.toml` (`builtin_component_rules` is test-only parity data), and
   runtime loader/proxy and executable names now come only from loaded package
   discovery data (`loader_proxy_file_names` / `game_executable_names` are
   test-only parity oracles). Save-file and user-data classification on a
   resolved context now come only from the loaded package's `saves.toml` and
   `compatibility.toml` content rules, as do manual-payload rules, asset
   families, installer-package extensions and add-on pack listing guidance.
   Launch classification and store-launcher handoff guidance now come only
   from package `launch.toml` (`direct_game_program_names`,
   `platform_launcher_programs` and `platform_launcher_game_programs` are
   test-only parity oracles). Resolved-context readme path vocabulary,
   deployment strategy, conflict strategy and load-order strategy now come
   from loaded package specs, with neutral defaults when no package declares
   them rather than compiled adapter fallbacks. Bootstrap reports come only
   from the loaded package's `bootstrap.toml` (the compiled collector modules,
   GTA SA collector and compiled bootstrap-check tables are test-only parity
   oracles), and `inspect-game` runtime checklists and content-folder counts
   read package bootstrap/adopt data (`workspace/game.rs` and the checklist
   module left the compiled-adapter allowlist). Adoption reports and live-root
   identity selection now come only from package `adopt.toml` for resolved
   games (the unresolved-root ModLoader fallback remains explicit); the
   compiled adoption-strategy table module is test-only parity data, and the
   Saints Row doctor reads runtime-patch names only from package adopt data.
   Cross-game profile bundle/wrap refusal names games from loaded package
   metadata, not compiled adapter keys, and left the allowlist. Edition
   variant-folder tokens used by classification come only from package
   compatibility content rules (`classification.rs` left the allowlist). GTA SA
   executable-version refinement keys off package ModLoader-runtime metadata
   rather than compiled adapter identity (`version_detection.rs` left the allowlist).
   Context display names and game identities come only from package
   metadata/game ids, with no compiled discovery or adapter identity fallback.
   Save-session outside-change detection resolves a recorded session game id to
   loaded package save rules (no compiled adapter bridge; `begin.rs` left the
   allowlist). Runtime log tails/names
   for last-run and doctor checks come only from package `diagnostics.toml`
   (the compiled runtime-log table module is test-only parity data); GTA IV/V
   doctor script-log checks no longer pass compiled adapter identities, and
   those two doctor modules left the compiled-adapter allowlist.
   Profile content hazards come from package `hazards.toml` (GTA IV/V/Saints
   Row compiled hazard collectors are test-only parity oracles); the SA
   compatibility-catalog fallback is gated on package ModLoader-runtime
   metadata until its package declares equivalent hazard rules. Compiled
   add-on-pack guidance tables are test-only parity data. The SA semantic
   compatibility catalog now ships as `packages/gta-sa/compatibility-rules.json`
   (`compatibility-rules` capability; user overrides still merge by id) and rule
   applicability reads package ModLoader-runtime metadata (`catalog_policy.rs`
   left the allowlist); the legacy root `rules/sa-compat.json` file is no longer
   read. Nexus domain
   and Vortex game-bucket mappings come only from package `game.toml`
   integration ids (two more files removed from the compiled-adapter allowlist).
   Online-service policy, verified offline launch arguments, ModLoader runtime
   defaults and display names now come from package metadata (no unresolved-root
   ModLoader fallback remains); the
   compiled online-services/offline-argument table module is test-only parity
   data. README install-root aliases and spelled readme-path placement come
   only from package placement data (the compiled readme-path methods are
   test-only parity oracles; `readme_path.rs` left the allowlist).
   `PlanPlacement` resolves target roots, overlay trees, unknown-folder
   destinations and readme overlay targets only from the loaded package's
   placement/compatibility data, with the game root as the destination when no
   package declares placement (the historical GTA SA fallback is gone;
   `plan_placement.rs` left the allowlist). Compiled conflict, load-order,
   placement, overlay, unknown-folder and merge-semantics methods are test-only
   parity oracles; `conflict.rs` and `load_order.rs` left the allowlist.
   Save policy, save-root discovery, slot scanning and snapshot candidates
   read only the loaded package's `saves.toml` specification: compiled adapter
   save strategies are test-only parity oracles, a missing package yields no
   recognised saves/root rather than the historical San Andreas fallback, and
   environment rebuilds carry only package-declared `game_tree_user_data_folders`
   (SA declares `CLEO/cleo_saves`). Detection and classification read
   compatibility/content rules only from the loaded package (loose overrides,
   tool steps, game directories, scripts/Mods roots, 64-bit builds, add-on
   delivery); the compiled package-content strategy and `game/package_content.rs`
   are test-only parity oracles, and UI runtime checks read package metadata
   (`has_modloader_runtime`). Loader readme phrases come only from package
   `readme.toml` (the compiled phrase table is a test-only parity oracle and
   `loader_readme_phrases.rs` left the allowlist). Install-root readme phrases
   ("gta sa exe", "gta folder", ...) now come only from package
   `placement.toml` `root_phrases` merged into `install_root_aliases`; the
   compiled GTA phrase fallback is gone, copy-confidence wording checks use
   the resolved aliases, and quoted multi-source folder words read package
   component rules and loader names instead of literal CLEO/ModLoader words.
   Main-qualifier subfolder exclusions for CLEO/ModLoader words and
   install-candidate script/Mods-root notes are package-driven and
   game-neutral too. Dead compiled GTA V add-on guidance helpers were removed,
   along with remaining hardcoded game wording in dependency, save-discovery
   and detection notes, the readme archive-target confidence name, the
   install guard symbol name, readme insight wording and content-category
   descriptions, plus game-specific local variable names in detection code.
   Environment refresh and preflight skip warnings derive the ModLoader config
   path from package-declared layout instead of a hardcoded `modloader/modloader.ini`.
   Surface UI wording for file inspection, save lists, ModLoader config actions
   and drop targets is now game/package-neutral instead of naming GTA/ModLoader
   files literally, and the dependency catalog UI shows package-declared or
   user-configured dependencies instead of being gated on a ModLoader game.
   Conflict merge semantics read the sandbox folder from the loaded package's
   `infrastructure.toml` ModLoader runtime entry instead of a compiled
   `"modloader"` path segment. Readme archive-folder targets (the
   `gta3_img`-style locations that route into a mod's loader tree) come from
   package `placement.toml` `readme_archive_targets` instead of a compiled key
   literal.
   Game-panel placement
   guidance and the OpenIV-scaffold flag come from package `game.toml` `[ui]`
   metadata (`placement.rs` left the allowlist). The remaining compiled
   adapter tables (adoption, bootstrap checks, online services, runtime logs,
   saves, package content) live under `#[cfg(test)]` or test-only modules.
   Variant strategy selections now derive from the resolved policy files
   (`StrategySelection::for_package`); the legacy `game.toml [strategies]`
   table is rejected, and a missing package yields empty ids rather than a
   compiled table. External package variants report the same resolved table.
   Install discovery is now package-driven: bundled packages declare their
   `variants.toml` (including markers and optional launchers), and
   `game/discovery.rs` builds installs from loaded package discovery/variant
   data (cached per process while package roots are unchanged). Compiled
   executable markers were then removed entirely: root resolution and
   ambiguity use only loaded package discovery, and `MissingAdapter` comes
   from resolving a known/registered game id. Variant ids accept dotted segments so legacy
   `sa-1.0` survives. `install.rs`, `saves.rs` and `game/discovery.rs` left the
   compiled-adapter allowlist; the launch strategy check reads the loaded
   package. The package loader asks the adapter registry helper
   (`adapter_for_game_id`) instead of dispatching on compiled adapter ids
   itself, so `capabilities/package_store.rs` left the allowlist. The remaining
   allowlist is `game.rs` (the compiled enum/registry). Doctor dispatch and
   Saints Row sub-profile checks read package `game.toml` `[ui] doctor_profile`
   metadata, and doctor no longer runs San Andreas checks for an unknown root
   or a compiled install whose package is absent: those reports now contain
   only adapter-independent manager checks. `GameContext` policy methods
   (online services, offline launch arguments, ModLoader runtime, display name,
   deployment/conflict strategies, manual-payload and readme/save/user-data
   rules, asset families, installer/add-on guidance) no longer accept an
   `Option<GameAdapterId>` parameter; they read the resolved context directly,
   removing compiled adapter arguments from policy call sites. Conflict
   protection/grouping/shadowed-mod helpers likewise resolve save protection
   and asset families from the context without an adapter argument. Host-
   compiled codecs are no longer registered unconditionally: each game package
   declares its active built-ins in `codecs.toml` (`[[builtin]]` exact ids and
   codec-id families), `CodecSet::new` registers only declarations from loaded
   packages, and a parity test keeps the bundled declarations aligned with the
   compiled implementations; removing a package removes its codecs, while
   package-declared external modules still override compiled ids. Priority-rule
   applicability, compatibility-catalog rule matching, asset-family lookup,
   readme line/loader-free/target inference, installer-name checks and
   option-group hints now accept open game identity/context inputs rather than
   compiled adapter arguments, and the stale adapter locals in their callers
   are gone. Readme line-input and manual-payload recovery paths no longer carry
   adapter values; presence checks use the context's boolean
   `has_compiled_adapter` instead of exposing the adapter enum. A smoke test
   registers a compiled-adapter install from a package, removes that package,
   and proves the real binary reports a missing adapter for the registered
   instance instead of falling back to compiled behavior. Detection/classification
   candidate views no longer carry adapter values, and `GameContext` no longer
   exposes an `adapter()` accessor; callers that need the compiled install's
   identity read it from the resolved install only where the save-set label
   still records it. The adapter-taking detection entry points and their
   package-lookup helpers are test-only, leaving production detection on the
   context-driven path. External codec rejection coverage now includes a
   runtime contract-mismatch unit test and a smoke run where a package module
   returns an invalid response through the binary. Discovered `GameInstall`
   records now carry the open `GameId` as their adapter identity, and the
   production resolution path finds packages by that open id rather than a
   compiled adapter enum. Resolved save policies likewise carry the open
   `GameId` (compiled or external package) as their label instead of a compiled
   adapter. `LoadedPackage` stores the open `GameId` and the package-declared
   boolean `compiled_adapter` from `package.toml` (read through
   `is_compiled_adapter()`, with no compiled game-id match). The deleted
   compiled adapter enum has no references left in source or tests: production
   builds have no compiled adapter enum, and tests use open game-id fixture
   constants (`ADAPTER_SA`, `ADAPTER_IV`, …) rather than a closed variant list.
   Missing-package/ambiguity
   detection emits `GameId` marker values. The remaining regression test
   checks that production code never compares game identity strings directly.
   ModLoader loader-distribution detection now reads the
   package-resolved `ModloaderLayout` (`folder`, `asi_names`,
   `infrastructure_files`) rather than compiled ModLoader folder/ASI names;
   without a package-declared ModLoader runtime, entries are not classified as
   a loader-distribution tree. GTA SA `VER2` IMG archive inspection,
   verification and derived transformations moved out of core into the
   independent `sa-mod-manager-gta-sa-img` crate (its own `ImgError` with a
   host conversion onto `AppError`; `crates/sa-mod-manager-engine/src/workspace/asset_inspect.rs` is a thin
   facade). The crate is a workspace member with no dependency on the
   application and is covered by the architecture boundary guard. GTA SA save
   inspection and bounded editing (`read_save`, `dump_save`, field
   enumeration/presets, state copy and in-place/derived `edit_save`) likewise
   moved into the independent `sa-mod-manager-gta-sa-save` crate with its own
   `SaveError` conversion; the core keeps only facade exports and supplies the
   manager's default backup directory to the crate. The save-layout parity
   test stays in core and consumes the crate's public reader and fixture.
   GTA IV save slot-name matching and in-game header recency parsing moved
   into the independent `sa-mod-manager-gta-iv-save` crate (plus its synthetic
   save fixture); core save-timestamp ordering keeps only the generic manifest
   and tie-breaking logic. Adoption no longer has an unresolved-root ModLoader
   fallback: a game folder no loaded package recognizes yields an empty report
   that names the missing package capability instead of scanning `modloader/`
   and root ASIs. The compiled bootstrap strategy tables and collectors are
   retired: bootstrap checks, executable/LAA entries and Saints Row layouts come
   only from loaded packages' `bootstrap.toml`, with tests asserting the bundled
   package data directly instead of comparing it against compiled oracles. The
   compiled adoption-style/bootstrap/runtime-patch table, online-service and
   verified-offline-argument table, and runtime-log-name table are likewise
   retired; tests read the bundled package data directly and the completion-gate
   test helper takes explicit package-derived posture inputs. The compiled
   loader-readme phrase table and compiled readme-path vocabulary on
   `GameAdapterId` are retired too; readme names, veto/free phrases and path
   aliases resolve only from loaded package `readme.toml`/`placement.toml` data.
   Compiled package-content policy tables (manual payloads, tool steps, loose
   folders/extensions, content flags, asset families and GTA V add-on guidance)
   are retired as well. The compiled saves strategy (`SaveLocations`,
   `SaveScanKind`, `SaveSnapshotKind`, `SavesStrategy`) and its save/user-data
   predicates are retired too: save roots, slot scanning, snapshot candidates
   and copy/classification checks read only the loaded package's `saves.toml`
   and `compatibility.toml` specifications, and `SaveRules` carries only a
   package spec. The compiled placement strategy table (`PlacementStrategy`,
   per-adapter target roots/overlay recognition, placement guidance, OpenIV
   scaffold flags and unknown-folder routing) and the compiled merge-semantics
   adapter method are retired too: `DestinationMap` reads package placement
   data directly and tests exercise it against bundled package maps. Compiled
   conflict/deployment/launch/load-order adapter selectors, the SA catalog and
   Saints Row patcher parity methods, and the compiled GTA IV/GTA V/Saints Row
   content-hazard collectors are retired; those hazards run through the
   package-declared `hazards.toml` evaluator in tests as well. Script-loader
   log summaries moved into the independent `sa-mod-manager-script-logs` crate;
   the core keeps a facade and the doctor consumes package-declared log names.
   The remaining compiled parity tables in `constants.rs` (game executable and
   launcher names, loader proxy names, compiled component/context rules and
   CLEO suffix tables) are retired too; production readers already use loaded
   package discovery, component and context data, and tests assert the bundled
   package data directly. The remaining cfg-test adapter bridges in
   production modules are removed as well: detection test helpers accept open
   game ids, `GameId::from_adapter` and compiled-adapter strategy/package
   lookups are gone, and the test-only compiled adapter enum and
   `adapter_for_game_id` were removed as well; adapter fixtures now use open
   `&str` game-id constants from `test_support`, and the last test-source
   references to the old enum were removed from `strategy_boundary_tests.rs`.
   `TargetKind` is no longer a closed enum: it is an open keyed type
   (`Cow<'static, str>`) with built-in keys as associated constants and
   `custom`/manifest keys accepted anywhere a destination is read, formatted or
   ordered. Built-in planning logic compares keys against those constants
   rather than matching exhaustive variants. `Component` likewise became an
   open keyed type: `Component::from_key` canonicalizes built-in spellings and
   keeps any other valid component id from package `components.toml` rules or
   user configuration, including custom labels falling back to the key.
3. **Stage 2 — policy fallbacks (removed):** compiled placement, conflict,
   deployment, load-order, hazard, bootstrap and diagnostic fallbacks were
   removed or made package-declared compiled fallbacks (save/IMG codecs,
   save recency, Special K local wrapper, readme heuristic, version detector).
4. **Stage 3 — compiled adapter and codec cleanup (done for the host):**
   `GameAdapterId` and its compatibility methods and dispatch were deleted;
   official codecs register through the same JSON plugin contract and package
   `codecs.toml` declarations. Adapter packages remain in this repository
   pending independent repositories. All official codecs (GTA SA
   positions/radar, GTA V save and Saints Row 2 CTS/CDS/PEG plus Saints Row 3
   VBM) are now sandboxed Rust WebAssembly modules
   (`sa-mod-manager-wasm-codec-guest`) with checked-in module bytes; no
   official codec remains host-compiled in `sa-mod-manager-builtin-codecs`
   (the GTA V decryption logic is shared from the GTA V codec crate inside the
   Wasm guest and the host provides the bounded key-window scan).

The remaining boundary regression test keeps game-identity string comparisons
and the compiled-adapter bridge out of production code; the manifest
architecture test enforces the compile-time feature boundary.
