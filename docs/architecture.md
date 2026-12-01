# Architecture

`sa-mod-manager` is a single Rust binary. It began as a GTA San Andreas manager
and now selects a **game adapter** and a set of **strategies** per discovered
install. This document records the seams so new games can be added without
rewriting the install engine.

## Layers

| Layer | Modules | Responsibility |
|---|---|---|
| CLI | `src/cli_parts`, `src/cli.rs` | Argument parsing, global flags, dispatch, usage text |
| UI | `src/ui` | `eframe` desktop front end; calls the same domain functions as the CLI |
| Planning | `src/planning` | Package analysis, install plans, journals, rollback, ephemeral runs, content index, compatibility rules |
| Parsing | `src/parsing` | Archive backends (native zip, 7-Zip), listings, extraction, config readers |
| Model | `src/model` | Plain data: package reports/shapes, profiles, install plans, save policy |
| Workspace | `src/workspace` | Longer-lived behaviour: import, profiles, doctor, bootstrap, saves, adopt, instances, dependencies, state report |
| Game | `src/game.rs`, `src/game_launch.rs` | Install/variant discovery, strategy selection ids, executable resolution |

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
conflict handling, launch, saves and bootstrap. Ids are strings at the boundary
so a profile can override one without recompiling. Current implementations:

| Concern | SA | GTA IV | GTA V | Saints Row |
|---|---|---|---|---|
| placement | `modloader` | `gta-iv-loose` | `gta-v-loose` | `saints-row-loose` |
| deployment | `copy` (journaled) | `copy` | `copy` | `copy` |
| load order | `modloader-priority` | `asi-alpha` | `asi-alpha` | `none` |
| conflict | `modloader-virtual` | `path` | `path` | `path` |
| saves | `gta-sa` | `gta-iv` | `gta-v` | `saints-row` |
| bootstrap | `gta-sa` | `gta-iv` | `gta-v` | `saints-row` |

Strategy selection is consumed by doctor, bootstrap, saves, adopt, plan target
routing and launch. It is not yet a trait-object registry; the string ids are the
stable seam a later extraction can map onto implementations.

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
- `mods/<id>/mod.json` — install roots, shape, review state.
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
8. FNV-64 is change detection; SHA-256 is identity (`xvpe-content-identity`-like).
9. Permanent installs are serialized by `install.lock`; ephemeral runs have
   pending-run tracking.
10. `[Folder.Config] Profile` is user-owned unless the user activates a managed
    profile for a run.

## Package pipeline

`analyze` → `PackageReport`:

- `entries` — normalized paths and sizes.
- `shape` — one of `modloader-archive-root`, `modloader-folder`, `cleo-package`,
  `root-asi`, `direct-game-tree`, `img-pack`, `wrapper-folder`,
  `installer-payload`, `mixed`. `direct-game-tree`, `img-pack` (`.img`/`.rpf`)
  and `installer-payload` require review before a run.
- `readmes`, `readme_documents`, `readme_instructions`, `readme_insights`.
- `manifest_roots` from `.wrap` manifests.
- `install_candidates`, `option_groups`, `context_hints`, `risks`.
- `nested` — archives found by `analyze --deep` (depth- and budget-bounded).

`build_install_plan` turns a report into `InstallOperation`s. Target routing is
adapter-aware: SA uses ModLoader/CLEO bootstrap destinations; GTA IV routes
ASI/plugin content to `plugins/`, script content to `scripts/`, proxy DLLs to
the root, and preserves package trees that start with `update/`, `common`,
`pc`, `platform`, `TLAD`, `TBoGT`, `EFLC`, `GTAIV`, `plugins` or `scripts`;
Saints Row content is loose under the game root.

Archive packaging outside that flow is explicit: `oiv export` writes an OpenIV
package scaffold from a mod's source and never edits the game; dependency
fetching is catalog/URL-explicit and hash-verified.

The UI mirrors the descriptors: the Game tab renders the discovered adapter,
variants, strategy ids, placement rules and dependency status; the ModLoader tab
only appears for GTA SA installs.

## Compatibility and integrity

- `rules/sa-compat.json` is the bundled rule catalog (`conflict`, `warning`,
  `requires`, `ignore_file`, `priority_above`); a user file replaces rules by id.
- `workspace/integrity.rs` verifies library source against `import.json`
  (metadata always, SHA-256 tree with `preflight --verify`) and hashes the enabled
  profile manifest into each run journal.
- `workspace/trash.rs` backs `gc` and `mod remove`; pruned state is moved, not
  deleted, and restored explicitly. `workspace/gc.rs` applies count/size/age caps.

## XVPE boundary

The install engine stays local for now. Stable candidates for reuse later:

- `xvpe-content-identity` — SHA-256 file/tree identity (already mirrored).
- `xvpe-file-system` — containment and atomic copy primitives.
- `xvpe-record-log` — append-only provenance (journals, `*.jsonl`).
- `xvpe-subprocess-execution` — bounded tool invocation (7-Zip).

Do not extract until a second game (GTA IV or Saints Row) has exercised the
strategies on a real install. The manager must not become a second generic
package-manager implementation.
