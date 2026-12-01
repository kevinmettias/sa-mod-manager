# SA Mod Manager — multi-game and remaining work

Branch: `dev`. This file is the durable checkpoint for the `/loop` work. Update it every iteration.

## Implemented

- [x] Baseline hardening: prepare-run materialize-only, BOM stripping, tolerant rollback, single-file roots, backup dedup.
- [x] Content identity: SHA-256 file/tree manifests; import manifest hashes.
- [x] `doctor` / `last-run` + Health tab; known-benign SA log classification.
- [x] Explicit profile activation (`prepare-run --activate`) and `cleanup-run --keep-ini`.
- [x] Incremental materialization: identical destination files are skipped; no-op journals accepted.
- [x] Save policy, snapshots, provenance, Saves tab, `saves` command.
- [x] Read-only `adopt` discovery + Import panel.
- [x] `bootstrap verify` + Health bootstrap section.
- [x] Semantic SA `compat` checks and `explain <file>`.
- [x] Game install/variant discovery (`games`) with SA, GTA IV CE, SR2, SR3R.
- [x] Safety hardening follow-ups: shared `preflight` (review + compat) gating every materialize path and permanent install, with `--force` overrides journaled; priority-constraint solver (Proper Fixes above RoSA, stable/cyclic-detecting); run lock and atomic profile/mod/import writes; `gc` retention and `mod remove`; save→profile recording and timestamp reconstruction; re-import merges user edits; `--all-options` import selection; size+mtime hash cache; OIV content filtering; zero-warning build plus `tests/smoke_runs.rs`; per-profile/variant/CLI launcher selection.
- [x] Third improvement round: archive entry-name hardening (reserved Windows devices, trailing dot/space, case collisions) and linked source-tree refusal; SHA-256-keyed backup store (FNV stays journal-only); `conflicts` command and preflight conflict summary; vanilla `baseline create|diff` with doctor drift finding; profile `ignore_files` and per-folder priority CLI (`profile-ignore/unignore/priority`); journaled `modloader prune` for stale `[Profiles.SAMM_*]` sections plus `doctor --fix`; priority solver reads the compatibility catalog; `report state` includes preflight, conflicts, dependencies, baseline and trash; Health UI controls for baseline/prune; `mod list`/`mod info` library inspection; `wrap export` of an imported mod with its install roots (round-trips through analysis); `plan-run`/Play-panel preview of files, sizes, missing sources, overwritten destinations, and files held back by `skip_files` patterns or `winners` overrides; per-profile `skip_files` patterns (wildcards) that prevent individual scripts/ASIs from being materialized, verified end-to-end in the smoke suite; `adopt --apply` builds a draft profile from installed `modloader/` folders (matched configs plus local packages referencing live folders, no copies) and `doctor` reports ModLoader folders no manager mod owns; Saves tab lists/restores snapshots with the newer-save guard; Import panel can adopt installed state; Play panel edits skip_files and IgnoreFiles patterns; `profile-export`/`profile-import` move a profile plus mod configs as a portable JSON bundle (sources must exist or be re-imported), verified by round-trip test and a 15-mod real export. Per-destination `winners` overrides (`profile-winner/unwinner`) suppress losing mods copies during a run and are reflected by `plan-run`.
- [x] Second hardening round: repo moved to `F:\repos\sa-mod-manager` with registry-aware default roots and `config show`; GC size/age caps, content-addressed hardlinked backups and restorable trash; UI preflight/gc/reconstruct/library-removal surfaces and run locks held across UI launches/import/cleanup; library-integrity verification (quick + `--verify`) and profile manifest hashes in run journals; JSON compatibility catalog with user overrides, `requires`/`conflicts`, `compat --fix` (IgnoreFiles + priorities, recorded in provenance); conflict summary in preflight; `saves restore` with newer-save guard and `saves record`; atomic writes for all remaining state, cache flush on root switch, 7-Zip reparse-point rejection; Windows CI/release workflow; schema version/shape/review validation on read.

## Decisions

- XVPE: do not migrate the install engine now. Build the game/strategy seam locally, use GTA IV/EFLC/CE as the second consumer, then extract/reuse `xvpe-content-identity`, `xvpe-file-system`, `xvpe-record-log`, `xvpe-subprocess-execution`.
- Game strategy: placement/deployment/load-order/conflict/launch/saves/bootstrap are selected per target class, not one global deployment method.
- GTA IV: overlay-first (`update/`), loose files (`plugins/`, `scripts/`), archive backups and journaled results for anything the manager writes. `.rpf`/`.img` editing is a manual OpenIV step; the manager gates review and can generate the `.oiv` scaffold.
- Dependency fetch is catalog-only, HTTPS, hash-verified and explicitly confirmed; one-off URLs are allowed only with explicit confirmation/hash. No auto-download or auto-enable.
- Saints Row: loose deployment only; VPP/xdelta/Juiced editing is gated for review and left to the game's own tools.
- Profiles belong to `(install_id, variant_id)`; profiles carry strategy overrides and a launch target.
- State target: manager root with `instances/<install-id>/`; preserve portable `<game>/.mod-manager`; migrate SA without moving files first.

## Remaining

1. [x] Game-aware read-only support for GTA IV/EFLC/CE: `doctor`, `bootstrap verify`, `saves discover`, `adopt` select the adapter; GTA IV save discovery/snapshotting works.
2. [x] Game registry/state: registered instances (`%APPDATA%\sa-mod-manager\instances.json`, `games --register`), global `--install <id|path>` / `--variant <id>`, variant-aware executable launch, profile `variant` field (round-trips; CLI wins over profile), UI instance/variant selectors, and a descriptor-driven Game tab (installs, variants, strategies, placement rules, dependencies; Ctrl/Cmd+9). ModLoader tab is hidden for non-SA installs.
3. [x] GTA IV deployment: imports record the plan's adapter-aware target (ASI content → `plugins`, scripts → `scripts`, overlays keep `update/`/`common`/`pc`/episode trees, proxy DLLs at root). Proven end-to-end on the live GTA IV CE install with a probe plugin: import → profile → `prepare-run` wrote `plugins/Probe.asi` → `cleanup-run` removed it; profile/mod/library/journal/backup artifacts were then removed. Episode-specific presets remain a profile-level concern (variant selection covers launch targets).
4. [x] GTA IV RPF/OpenIV strategy. The manager never edits an RPF itself. `.rpf`/`.img` packages classify as `img-pack` and require review; `oiv export <mod-id> --archive <file.rpf> --dest <folder>` builds an OpenIV package scaffold (copied `files/`, `assembly.xml`, `plan.json`, `README.txt`) with traversal/non-RPF validation. The user applies it in OpenIV and runs the normal doctor/launch checks. Unit tests cover the package build and path rejection.
5. [x] Archive passwords, deep nested inspection, installer-payload refusal. Installer-only `.exe`/`.mmrc` payloads are refused; password routing through 7-Zip works (`--password-file`, `--password-env`, `--password`); `analyze --deep` (and the UI deep-inspect toggle) reports nested archive shapes within depth/budget.
6. [x] Package-shape classification and review gating. Shapes are classified and written to `mod.json`; direct/IMG/RPF/installer shapes require review and are blocked from a run until `"review": "approved"` is set. `review <mod-id> <approved|needs-review|auto>` and the Import panel's "Approve review" button change only that field (other fields preserved). Wrapper-shaped packages have their single top folder stripped when the source is the package root, so contents install without a redundant wrapper directory.
7. [x] Dependency catalog, explicit opt-in fetch, `report state`, deeper crash correlation. `report state` and the dependency catalog are implemented (`deps` reports present/missing from built-in detection rules merged with a user catalog via `dependency_catalog`/`SA_MOD_MANAGER_DEPENDENCIES`); `fetch <id> --yes` downloads HTTPS-only with SHA-256 verification and provenance, accepts one-off `--url`/`--sha256`, and refuses without confirmation/hash unless `--allow-unverified`; `deps --write-catalog` writes a fill-in template. Health shows the catalog with a two-click Fetch button. Doctor reports missing non-optional dependencies; `last-run` prints the failed run's profile/mods and a CrashInfo tail when present.
8. [x] Adversarial journal/archive test matrix, architecture docs, real-game e2e. Journal rollback/malformed/containment tests are green; added nested depth-cap and wrapper-shape coverage. `docs/architecture.md` and `docs/gta-semantics.md` are written. Real-game e2e on the live SA install: `prepare-run --activate` wrote `Profile = SAMM_...`, cleanup restored `modloader.ini` byte-identically; a one-mod profile materialized, a second run copied nothing (incremental), and cleanup left the pre-existing mod files intact. Test profile/journals were removed afterward.
9. [x] Naming-debt cleanup and UI polish. Removed the `*_from_arguments`/`remove_profile_fixture` naming debt (including the `profile-remove_profile_fixture` command, now `profile-remove`); added instance/variant selectors and review approval to the UI.
10. [x] Saints Row 2/3 adapters. Detection, instance/variant registration, saves, launch, loose-file placement (targets the game root with journal/backup), `.vpp_pc` review gating, and adapter doctor findings (executable, `packfiles/pc`, `mods/`, proxy loaders) are implemented. VPP/xdelta/Juiced editing remains manual by design; the manager gates and reports it rather than writing untested archive formats.

## Next action

All planned workstreams are implemented and verified. Follow-ups, in priority order:

1. Validate an `oiv export` package in OpenIV on a copied `update.rpf` before relying on it for real edits.
2. Episode-specific profile presets (TLAD/TBoGT) and GTA IV conflict rules.
3. [x] Per-file conflict winner overrides in the UI (Play panel list/edit) and in reports: `conflicts` and `explain` now name the override winner (or `none` when an override suppresses every copy), and preflight blocks overrides whose winner provides none of the matched files or whose patterns disagree.
4. Run the Windows CI/release workflow once the repo is pushed to GitHub.
5. Watch GTA IV/Saints Row real use for strategy gaps before extracting shared primitives toward XVPE.
6. Keep `docs/architecture.md` and `docs/gta-semantics.md` current as schemas change.
