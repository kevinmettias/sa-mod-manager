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

## Decisions

- XVPE: do not migrate the install engine now. Build the game/strategy seam locally, use GTA IV/EFLC/CE as the second consumer, then extract/reuse `xvpe-content-identity`, `xvpe-file-system`, `xvpe-record-log`, `xvpe-subprocess-execution`.
- Game strategy: placement/deployment/load-order/conflict/launch/saves/bootstrap are selected per target class, not one global deployment method.
- GTA IV: overlay-first (`update/`), loose files (`plugins/`, `scripts/`), archive edits (`.rpf`/`.img` via OpenIV) third, links last.
- Profiles belong to `(install_id, variant_id)`; profiles carry strategy overrides and a launch target.
- State target: manager root with `instances/<install-id>/`; preserve portable `<game>/.mod-manager`; migrate SA without moving files first.

## Remaining

1. [x] Game-aware read-only support for GTA IV/EFLC/CE: `doctor`, `bootstrap verify`, `saves discover`, `adopt` select the adapter; GTA IV save discovery/snapshotting works.
2. [~] Game registry/state: registered instances (`%APPDATA%\sa-mod-manager\instances.json`, `games --register`), global `--install <id|path>` / `--variant <id>`, variant-aware executable launch, profile `variant` field (round-trips; CLI wins over profile), UI instance/variant selectors. Descriptor-driven pages per adapter remain (pages are still SA-shaped).
3. [~] GTA IV deployment: generic `prepare-run`/`cleanup-run` deploys and restores `plugins/`; imports now route ASI/CLEO-equivalent content to `plugins`/`scripts`, keep `update/`, `common`, `pc`, `TLAD`, `TBoGT`, `plugins`, `scripts` trees when the package carries them, and keep proxy DLLs at the root (unit-tested). Episode-specific review rules, CE/legacy/EFLC profile presets, and real-game e2e remain.
4. [ ] GTA IV RPF/OpenIV strategy: `.oiv` generation, explicit external tool, archive backup, journaled result.
5. [x] Archive passwords, deep nested inspection, installer-payload refusal. Installer-only `.exe`/`.mmrc` payloads are refused; password routing through 7-Zip works (`--password-file`, `--password-env`, `--password`); `analyze --deep` (and the UI deep-inspect toggle) reports nested archive shapes within depth/budget.
6. [x] Package-shape classification and review gating. Shapes are classified and written to `mod.json`; direct/IMG/RPF/installer shapes require review and are blocked from a run until `"review": "approved"` is set. `review <mod-id> <approved|needs-review|auto>` and the Import panel's "Approve review" button change only that field (other fields preserved). Wrapper-shaped packages have their single top folder stripped when the source is the package root, so contents install without a redundant wrapper directory.
7. [x] Dependency catalog, explicit opt-in fetch, `report state`, deeper crash correlation. `report state` and the dependency catalog are implemented (`deps` reports present/missing from built-in detection rules merged with a user catalog via `dependency_catalog`/`SA_MOD_MANAGER_DEPENDENCIES`); `fetch <id> --yes` downloads HTTPS-only with SHA-256 verification and provenance, and refuses without confirmation/hash unless `--allow-unverified`. Doctor reports missing non-optional dependencies; `last-run` prints the failed run's profile/mods and a CrashInfo tail when present.
8. [x] Adversarial journal/archive test matrix, architecture docs, real-game e2e. Journal rollback/malformed/containment tests are green; added nested depth-cap and wrapper-shape coverage. `docs/architecture.md` and `docs/gta-semantics.md` are written. Real-game e2e on the live SA install: `prepare-run --activate` wrote `Profile = SAMM_...`, cleanup restored `modloader.ini` byte-identically; a one-mod profile materialized, a second run copied nothing (incremental), and cleanup left the pre-existing mod files intact. Test profile/journals were removed afterward.
9. [x] Naming-debt cleanup and UI polish. Removed the `*_from_arguments`/`remove_profile_fixture` naming debt (including the `profile-remove_profile_fixture` command, now `profile-remove`); added instance/variant selectors and review approval to the UI.
10. [ ] Saints Row 2/3 adapters (VPP/xdelta/Juiced) after GTA IV proves the seam.

## Next action

1. Package shapes + review gating (classify ModLoader root, CLEO, root ASI, direct game tree, IMG, wrapper, installer payload; require review for direct/IMG/installer).
2. Archive password support (route encrypted zips through 7-Zip, never persist the password), deep nested inspection, installer-payload refusal.
3. Dependency catalog + explicit opt-in `fetch`.
4. GTA IV profile/variant state, `update/`/`common`/`pc` targets, launch targets, UI game selector/pages.
5. Adversarial tests/docs/e2e; naming debt/UI polish.
