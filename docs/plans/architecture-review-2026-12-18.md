# Architecture review response — 2026-12-18

Source: a read-only architecture review of `dev` at `1073a8d`. Its central
finding: the manager has an adapter abstraction, but game identity is still a
closed enum that determines behavior, and the strategy selection it reports is
mostly descriptive. This page records what changed against the review's
priority list and what remains.

## Landed

| Priority | Item | State | Evidence |
|---|---|---|---|
| P0 | Consolidate save classification and protection | Done | `SaveScanKind::matches_file_name` / `slot_for` is the single compiled predicate; `GameContext::is_save_file_name` prefers the loaded package's `saves.toml` spec so external games use the same classification. Scanning, snapshots, package classification, copy protection, conflict protection, manual payloads and session capture ask it. Saints Row 3 `.sr3s` is recognized everywhere. |
| P0 | Make strategy selection authoritative | Done | `StrategySelection::for_adapter` is the single reported table; placement, saves, bootstrap, conflict, launch, deployment and load order resolve typed strategies and execute them. Every bundled package additionally declares its load-order policy in `load-order.toml`, deployment policy in `deployment.toml` and conflict policy in `conflicts.toml`, which map onto the same typed strategies and drive execution (materialization validation, conflict merge semantics) when loaded. |
| P1 | Open game and capability identifiers | Done | `GameId`, `PackageId`, `VariantId`, `CapabilityId` and `CodecId` in `src/model/identifiers.rs`; `LoadedPackage` carries `game` and optional compiled `adapter`. |
| P1 | Package-driven discovery and variants | Done for external packages | `discovery.toml` (executables, nested roots, loaders) and `variants.toml`; `GameResolution { Resolved(GameId), Ambiguous, MissingAdapter, Unknown }` resolves both compiled and external package games to open game ids, with `MissingAdapter` for a known game whose package/adapter is absent; `games` lists external installs with their `game.toml` display names; external executables resolve for launch. |
| P1 | Replace implicit SA defaults | Done at the review's six sites | Compatibility catalog, manual payloads, readme installer rules, save-root discovery, unplanned-payload checks and launch executable resolution no longer assume SA for an unresolved root; planning resolves `PlanPlacement` once (compiled adapter, package map, historical fallback). |
| P2 | Externalize executable, folder and classification data | External packages done; built-ins partly | Package `discovery` contributes executables/loaders to copy protection, process detection and classification, and all six bundled packages declare their detection executables and nested roots (parity-tested against the compiled executable table, with compiled discovery as fallback); `placement` supplies destination maps, overlay folders/aliases, unknown-folder retention; `components` supplies package component rules; bundled `game.toml` supplies each game's display name, ModLoader-runtime flag, Nexus/Vortex integration ids and online-service/offline-launch policy (external packages can declare their own, with compiled mappings as fallback), driving online readiness, launch gates, preflight warnings, completion-gate items, ModLoader priority materialization and built-in dependency detection; bundled `launch.toml` declares direct game programs and GTA IV/V Rockstar launcher handoff games/programs, replacing the compiled platform-launcher tables when a package is loaded; bundled `compatibility.toml` declares manual-payload tool rules (OpenIV/archive extensions, binary patches), installer package extensions and GTA V's add-on pack folder/listing behavior, with compiled rules as fallback; installer-package detection for readme steps and unplanned payload filtering uses those package rules; `compatibility.toml` `[content]` rules declare loose overlay folders, loose game folders/extensions, game-directory-below-root behavior, variant folders, script/Mods-folder roots, add-on delivery support, 64-bit executable width, asset families, modloader-overlay folders and user-data file patterns, driving classification (including option families and architecture builds), loose-override detection, conflict asset grouping, compose family filters, manual-payload filtering, user-data operation dropping, readme overlay routing and copy-protection save classification with compiled rules as fallback; `PlanPlacement` resolves game context once and carries the package's compatibility rules for planning; `placement.toml` overlay folders and root aliases and `readme.toml` loader names/veto/free phrases now drive readme path vocabulary, install-root aliases, loader-folder target inference and loader veto/alternative detection for both bundled and external packages. Bundled packages own placement, adoption, saves and launch direct-program data (six packages covering all six adapters, including Saints Row 3 Remastered) with compiled fallbacks; discovery/classification/bootstrap/diagnostic built-in tables remain compiled. |
| P2 | Generalize components and destinations | External packages done | Package components are data; per-component destination ids route through `DestinationMap`; built-in `TargetKind`/`Component` remain compiled. |
| P2 | Remove human-readable strings from execution | Done | Typed `TargetStrategy` on `InstallCandidate`; execution never reads `target_strategy` labels. |
| P2 | Resolve strategies once per operation | Done for planning and analysis | `PlanPlacement` resolves placement once per build; `GameContext` resolves the install and external packages once per operation for analysis, bootstrap, doctor, inspection, launch, adoption and save policy. |
| P3 | Externalize save, bootstrap and diagnostic policies | External packages done; built-in saves packaged | `saves.toml` drives save roots, scanning, snapshots and restore for external packages and (with compiled fallback) all six bundled adapter packages; `adopt.toml` and `load-order.toml` policies are data (bundled adopt data now includes complete bootstrap items and Saints Row runtime-patch folder rules, parity-tested against the compiled adopters; external packages declaring `style = "mods-tree"` or `style = "modloader"` use the same adoption collectors, and adopted identity-root selection follows package adopt style); `bootstrap.toml` drives bootstrap checks and `diagnostics.toml` doctor checks/log rules for external packages; bundled Saints Row packages declare bootstrap checks and large-address-aware executable checks (`[[large_address_aware]]`) as data, with the compiled collectors as fallback; `diagnostics.toml` also declares runtime log tails (`[[runtime_log]]`) for `last-run` and GTA IV/V doctor log findings, bundled for GTA SA, GTA IV and GTA V, and Saints Row no longer inherits San Andreas log names; Saints Row doctor runtime-patch folder counts use `adopt.toml` rules. |
| P3 | Package dependency resolution | Done | `depends` supports id and `id <op> version`; missing/mismatched/cyclic dependencies reject the package; `PackageSet::dependency_order`. |
| P4 | Codec registry keyed by CodecId | Done (host-side) | `CodecId` and typed `CodecRegistry`/`CodecRoute` replace ad-hoc string dispatch in `CodecSet`. |
| P4 | Sandboxed executable extensions | Started | `codecs.toml` declares external codec modules with id, module file and contract version (`1.0`); `CodecSet` reports an explicit missing-sandbox error when a declared external codec is invoked. Execution runtime remains. |
| P5 | Separate adapter repositories | Not started | Distribution boundary (MM-D18 through MM-D20). |

## Acceptance test

`tests/smoke_cli.rs::an_external_package_game_is_discovered_and_placed_by_its_package`
creates a fictional `the-seventh-game` package declaring game/readme metadata,
discovery, placement, components, variants, bootstrap, saves, diagnostics,
codecs, load-order, adopt, compatibility, deployment, conflicts and launch
policies, and runs the real binary through discovery, `game` inspection,
`init`, save discovery/snapshot/restore, bootstrap verify, doctor diagnostics
and log findings, preview, import/classification/placement, variant refusal,
adopt, `prepare-run`, `cleanup-run`, registration by `games --register`, selection
by display name through `--install`, and package removal with profile/save
preservation plus a missing-adapter error for the registered instance.
Ambiguous roots are reported by `games`, including a smoke test.

Remaining for a full acceptance match: a live launched process from an external
package; an executable sandbox runtime for external codec modules; and moving
adapter packages into independent repositories (P5).
