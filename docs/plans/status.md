# SA Mod Manager — multi-game and remaining work

Branch: `dev`. This file is the durable checkpoint for the `/loop` work. Update it every iteration.

## Implemented

- [x] Baseline hardening: prepare-run materialize-only, BOM stripping, tolerant rollback, single-file roots, backup dedup.
- [x] Content identity: SHA-256 file/tree manifests; import manifest hashes.
- [x] `doctor` / `last-run` + Health tab; known-benign SA log classification; pending-cleanup findings say when the run was prepared; enabled profile roots whose source is missing are reported.
- [x] Explicit profile activation (`prepare-run --activate`) and `cleanup-run --keep-ini`.
- [x] Incremental materialization: identical destination files are skipped; no-op journals accepted.
- [x] Save policy, snapshots, provenance, Saves tab, `saves` command. GTA IV and GTA V `Profiles/<id>` subtrees, Saints Row 2 `*.bbsave`/settings files, and Saints Row 3/Remastered `*.sr3s_pc` cloud saves are captured and restored (separator normalization), an `eflc`-bound profile prefers the EFLC save folder (discovery warns when several folders hold saves), and snapshot ids include a process-unique sequence so two snapshots in one second cannot overwrite each other. Doctor reports the resolved save folder and save count for every adapter.
- [x] Read-only `adopt` discovery + Import panel.
- [x] `bootstrap verify` + Health bootstrap section.
- [x] Semantic SA `compat` checks and `explain <file>`. The catalog is gated to SA installs (other adapters return no findings and `compat --fix` refuses), so SA rule ids cannot match by coincidence. Single-file install roots (root DLLs/ASIs such as `alsoft.ini`) now index under their own file names instead of an empty shared target, so `conflicts`/`explain` name the real file (verified on the real save profile: `alsoft.ini`).
- [x] Game install/variant discovery (`games`) with SA, GTA IV CE, SR2, SR3R.
- [x] Safety hardening follow-ups: shared `preflight` (review + compat) gating every materialize path and permanent install, with `--force` overrides journaled (Play panel has the same override as a per-launch checkbox); enabled mods with an unreadable `mod.json` block before copying, a missing non-optional install-root source is warned (the run would silently skip it), and an index failure degrades conflict/winner checks to an explicit warning instead of silence; priority-constraint solver (Proper Fixes above RoSA, stable/cyclic-detecting); run lock and atomic profile/mod/import writes; `gc` retention and `mod remove`; save→profile recording and timestamp reconstruction; re-import merges user edits; `--all-options` import selection; size+mtime hash cache; OIV content filtering; zero-warning build plus `tests/smoke_runs.rs`; per-profile/variant/CLI launcher selection (`profile-variant`/`profile-launcher` set what a profile persists, the profile panel edits variant/launcher/args with the saved value as the field hint, and an unknown variant or missing launcher fails before anything is materialized; `doctor` reports an unresolvable launch target).
- [x] Third improvement round: archive entry-name hardening (reserved Windows devices, trailing dot/space, case collisions) and linked source-tree refusal; SHA-256-keyed backup store (FNV stays journal-only); `conflicts` command and preflight conflict summary; vanilla `baseline create|diff` with doctor drift finding; profile `ignore_files` and per-folder priority CLI (`profile-ignore/unignore/priority`); journaled `modloader prune` for stale `[Profiles.SAMM_*]` sections plus `doctor --fix` (SA-only; other adapters report that no SA-specific fixes apply) (Health's Apply safe fixes button runs the same prune + catalog fixes); priority solver reads the compatibility catalog; `report state` includes preflight, conflicts, dependencies, baseline and trash (Telemetry's Export state report… writes it as Markdown or JSON); ModLoader priorities and the SA dependency catalog are omitted for other adapters; Health UI controls for baseline/prune; `mod list`/`mod info` library inspection; `wrap export` of an imported mod with its install roots (round-trips through analysis; the library card has an Export .wrap… button); `plan-run`/Play-panel preview of files, sizes, missing sources, overwritten destinations, files held back by `skip_files` patterns or `winners` overrides, and files already in place from adopted identity roots; per-profile `skip_files` patterns (wildcards) that prevent individual scripts/ASIs from being materialized, verified end-to-end in the smoke suite; `adopt --apply` builds a draft profile from installed `modloader/` folders (matched configs plus local packages referencing live folders, no copies; `adopt --merge` adds only folders missing from an existing profile, idempotently; on GTA IV the live `plugins/`, `scripts/` and `update/` folders are referenced with their own kinds and a `mixed` shape rather than a nonexistent modloader path/config; proven through the CLI by a smoke test) and `doctor` reports ModLoader folders no manager mod owns; Saves tab lists/restores snapshots with the newer-save guard; Import panel can adopt installed state; Play panel edits skip_files and IgnoreFiles patterns; `profile-export`/`profile-import` move a profile plus mod configs as a portable JSON bundle (sources must exist or be re-imported), verified by round-trip test and a 15-mod real export, with Export/Import bundle buttons in the profile panel. Per-destination `winners` overrides (`profile-winner/unwinner`) suppress losing mods copies during a run and are reflected by `plan-run`; `doctor` reports overrides that would copy nothing.
- [x] Second hardening round: repo moved to `F:\repos\sa-mod-manager` with registry-aware default roots and `config show`; GC size/age caps, content-addressed hardlinked backups and restorable trash (Health tab lists, restores and empties batches with a force-replace toggle); UI preflight/gc/reconstruct/library-removal surfaces (Health also offers confirmed recovery of an interrupted permanent install) and run locks held across UI launches/import/cleanup; library-integrity verification (quick + `--verify`) and profile manifest hashes in run journals; JSON compatibility catalog with user overrides, `requires`/`conflicts`, `compat --fix` (IgnoreFiles + priorities, recorded in provenance); conflict summary in preflight for every adapter (winner overrides included); `saves restore` with newer-save guard and `saves record`; atomic writes for all remaining state, cache flush on root switch, 7-Zip reparse-point rejection; Windows CI/release workflow; schema version/shape/review validation on read.
- [x] Bytes and running games: the `hex` and `memory` commands and the Bytes and Memory pages do what HxD, ImHex, 010 Editor and Cheat Engine are used for (editing with undo, searching a file, a folder or all mods with the files in their archives, comparing by bytes or by the names of a template and taking over from another file, the saves of a game followed as it writes them, lists of equal records as a table that is typed into or changed in a spreadsheet, lists that are described and go out as a template, the fields of a template typed over, patches, checksums with the one that a file carries found and kept right, files that stand inside of others and their pictures, a packed part that is changed and packed again, a repeating key that lies over a save found and laid over it again, a value that is found by what it was in two saves, letters of a game's own, parts and joining, changing what is marked, bytes as a picture, x86 code with the functions and texts it speaks of and the code that uses a place, ImHex patterns, templates and scripts of 010 Editor; value and pointer search with steps that can be taken back, values that stand together, what changes in a structure or differs from another, all people or cars as a table that goes on with the game, those of GTA San Andreas by their names, held values, values that are remembered and put back together, changes that are taken back, auto assembler scripts and ready ones for an instruction, letting the game stand still, what writes to a place, which people or cars an instruction works on, what the game does from a place on step by step, how fast the game goes, which plugins of the mods it loaded and why one is missing, which mods changed its code and where two do so side by side, who called whom on the way to a crash, keys that switch, add to or set a value while playing, `.CT` tables), and hand files, templates and tables to those tools. `memory.toml` and `byte-tools.toml` hold what is known about games and tools; GTA San Andreas 1.0 US and Saints Row 2 have a table of values. Edits of bytes can belong to a profile, notes about a file go out as templates or as fields of a save layout, and a package brings templates along in its folder `templates`. Left out on purpose: Lua scripts, a kernel driver, and anything against an anti-cheat. Not there yet: a debugger that is stepped through by hand, the node editor of ImHex, and tables of values for the other games. See `docs/bytes-and-memory.md`.

## Decisions

- XVPE: do not migrate the install engine now. Build the game/strategy seam locally, use GTA IV/EFLC/CE as the second consumer, then contribute or adopt shared primitives. The local crates are `sa-mod-manager-content-identity`, `sa-mod-manager-file-system`, `sa-mod-manager-record-log` and `sa-mod-manager-subprocess-execution`; canonical XVPE crates with similar concerns have different contracts, so the manager does not claim their names.
- Game strategy: placement/deployment/load-order/conflict/launch/saves/bootstrap are selected per target class, not one global deployment method.
- GTA IV: overlay-first (`update/`), loose files (`plugins/`, `scripts/`), archive backups and journaled results for anything the manager writes. `.rpf`/`.img` editing is a manual OpenIV step; the manager gates review and can generate the `.oiv` scaffold.
- Dependency fetch is catalog-only, HTTPS, hash-verified and explicitly confirmed (the HTTP agent rejects non-HTTPS requests and re-checks the final URL after redirects); one-off URLs are allowed only with explicit confirmation/hash. No auto-download or auto-enable.
- Saints Row: loose deployment only; VPP/xdelta/Juiced editing is gated for review and left to the game's own tools.
- Profiles belong to `(install_id, variant_id)`; profiles carry strategy overrides and a launch target.
- State target: manager root with `instances/<install-id>/`; preserve portable `<game>/.mod-manager`; migrate SA without moving files first.

## Remaining

1. [x] Game-aware read-only support for GTA IV/EFLC/CE: `doctor`, `bootstrap verify`, `saves discover`, `adopt` select the adapter; GTA IV save discovery/snapshotting works, and the Saves tab scans with the install's adapter rather than the SA pattern. Dependency panels are labelled and gated as the SA catalog. The GTA IV doctor uses the active profile and reports interrupted installs, last-run outcomes/cleanup, library drift, winner-override problems, the `scripts/` inventory with missing ScriptHook/ScriptHookDotNet loaders, duplicate ASI loaders (dinput8 + dsound), and ScriptHook/ScriptHookDotNet/ASI-loader log errors like the SA path (`last-run` tails those logs on GTA IV instead of modloader/cleo logs).
2. [x] Game registry/state: registered instances (`%APPDATA%\sa-mod-manager\instances.json`, `games --register`), global `--install <id|path>` / `--variant <id>`, variant-aware executable launch, profile `variant` field (round-trips; CLI wins over profile), UI instance/variant selectors, and a descriptor-driven Game tab (installs, variants, strategies, placement rules, dependencies; Ctrl/Cmd+9) that can register the current folder (and forget stale installs, `games --forget`) without the CLI, and selecting an install in the UI updates the registry's last-used entry so CLI runs resolve the same root. ModLoader tab is hidden for non-SA installs.
3. [x] GTA IV deployment: imports record the plan's adapter-aware target (ASI content → `plugins`, scripts → `scripts`, overlays keep `update/`/`common`/`pc`/episode trees, proxy DLLs at root). `scripts/` content and loose `*.net.dll` scripts form one scripts root (ScriptHookDotNet, covered end-to-end by a smoke test that imports a `scripts/` archive, materializes it into `scripts/`, and cleans it up), and overlay roots preserve their full prefix (`update/common/...` no longer flattens into `update/`, proven end-to-end by a smoke test that imports an `update/common/data` archive and materializes it). Proven end-to-end on the live GTA IV CE install with a probe plugin: import → profile → `prepare-run` wrote `plugins/Probe.asi` → `cleanup-run` removed it; profile/mod/library/journal/backup artifacts were then removed. Episode-specific presets remain a profile-level concern (variant selection covers launch targets).
4. [x] GTA IV RPF/OpenIV strategy. The manager never edits an RPF itself. `.rpf`/`.img` packages classify as `img-pack` and require review; a package carrying an OpenIV `assembly.xml` is refused at import (“apply it in OpenIV”); `oiv export <mod-id> --archive <file.rpf> --dest <folder>` builds an OpenIV package scaffold (copied `files/`, `assembly.xml`, `plan.json`, `README.txt`) with traversal/non-RPF validation, and the Game tab offers the same builder for GTA IV (pick a library mod, archive and in-archive destination, optionally include every file). The user applies it in OpenIV and runs the normal doctor/launch checks. Unit tests cover the package build and path rejection.
5. [x] Archive passwords, deep nested inspection, installer-payload refusal. Installer-only `.exe`/`.mmrc` payloads are refused; password routing through 7-Zip works (`--password-file`, `--password-env`, `--password`), the Import panel has a masked in-memory password field (a later value replaces an earlier one, so one session can import several encrypted archives), and `analyze --deep` (and the UI deep-inspect toggle) reports nested archive shapes within depth/budget.
6. [x] Package-shape classification and review gating. Shapes are classified and written to `mod.json`; direct/IMG/RPF/installer shapes require review and are blocked from a run until `"review": "approved"` is set. `review <mod-id> <approved|needs-review|auto>` and the Import panel's "Approve review" button change only that field (other fields preserved). Wrapper-shaped packages have their single top folder stripped when the source is the package root, so contents install without a redundant wrapper directory.
7. [x] Dependency catalog, explicit opt-in fetch, `report state`, deeper crash correlation. `report state` and the dependency catalog are implemented (`deps` reports present/missing from built-in detection rules merged with a user catalog via `dependency_catalog`/`SA_MOD_MANAGER_DEPENDENCIES`); `fetch <id> --yes` downloads HTTPS-only with SHA-256 verification and provenance, accepts one-off `--url`/`--sha256`, and refuses without confirmation/hash unless `--allow-unverified`; `deps --write-catalog` writes a fill-in template. Health shows the catalog with a two-click Fetch button. Doctor reports missing non-optional dependencies; `last-run` prints the failed run's profile/mods and a CrashInfo tail when present.
8. [x] Adversarial journal/archive test matrix, architecture docs, real-game e2e. Journal rollback/malformed/containment tests are green; added nested depth-cap and wrapper-shape coverage. `docs/architecture.md`, `docs/gta-semantics.md` and `docs/state-schema.md` are written. Real-game e2e on the live SA install: `prepare-run --activate` wrote `Profile = SAMM_...`, cleanup restored `modloader.ini` byte-identically; a one-mod profile materialized, a second run copied nothing (incremental), and cleanup left the pre-existing mod files intact. Test profile/journals were removed afterward.
9. [x] Naming-debt cleanup and UI polish. Removed the `*_from_arguments`/`remove_profile_fixture` naming debt (including the `profile-remove_profile_fixture` command, now `profile-remove`); added instance/variant selectors and review approval to the UI.
10. [x] Saints Row 2/3 adapters. Detection, instance/variant registration, saves, launch, loose-file placement (targets the game root with journal/backup), `.vpp_pc` review gating, and adapter doctor findings (executable, `packfiles/pc`, `mods/`, proxy loaders) are implemented. SR2 specifics: saves are `*.bbsave` under `%LOCALAPPDATA%\THQ\Saints Row 2` (scan + snapshots, Documents fallback), `Mods/<folder>` trees are adopted as identity roots (and packages carrying `Mods/<mod>/…` import and materialize exactly there, proven by a smoke test; the same adopt path serves SR3/Remastered; a `Mods/<name>` whose name matches an imported mod id reuses that config instead of creating a duplicate local package; Juiced's own `JUICED - …` core folders are classified as bootstrap/patch content, not adoptable mods), Juiced patch/patched-exe detection (both `SR2_pc.exe.bak` and `sr2_pc_unpatched.exe`, `patches/xdelta3.exe` assets, executable LAA/4GB flag) and a "Mods without Juiced" warning (SR2 only), `.vcdiff`/`.xdelta` packages flagged as manual patcher work, plus Juiced crash-dump reporting (`Juiced/CrashDumps/`, newest dump named) and Juiced log scanning (`Juiced/logs/`, error lines quoted; placeholders ignored), plus SR2 preflight warnings for `Mods/` content without Juiced and wholesale `.vpp_pc` archive replacements (the vpp warning applies to all Saints Row adapters, including nested `packfiles/`/`cache/` archives, and mod-provided `display.ini` is flagged too), and SR3 lists its DX11 and launcher executables as launch targets. SR3 `packfiles/pc/...` archives are review-gated and, once approved, keep their tree as managed copies (proven by a smoke test: blocked before review, then materialized under `packfiles/pc/cache/` and cleaned up); Remastered `cache/*.vpp_pc` replacements likewise keep the `cache/` folder (proven by a smoke test). SR3/Remastered saves are discovered in Steam cloud (`userdata/<uid>/<appid>/remote`, `sr3save_*.sr3s_pc`) with snapshots, and `bootstrap verify` follows each game's layout (SR2 Juiced/Mods, legacy SR3 `packfiles/pc`, Remastered required `cache/` plus videos/steam_api64) instead of the SA checks — all verified read-only against the real SR2 and SR3 Remastered installs. VPP/xdelta/Juiced editing remains manual by design; a `.vpp_pc` package is review-gated and, once approved, the archive file is replaced wholesale as a journaled/backed-up managed copy (never edited inside). The manager gates and reports archive work rather than writing untested formats.
11. [x] GTA V adapter (first slice). Detection of `GTA5.exe` (Legacy) and `GTA5_Enhanced.exe` (Enhanced) as separate variants with `PlayGTAV.exe` as launcher, strategy ids (`gta-v-loose` placement, `asi-alpha` order, `path` conflict, `gta-v` saves/bootstrap), launch resolution, registration, placement (`plugins/`/ASI at the root, `*.net.dll` to `scripts/`, overlays keep `update/`, `common/`, `platform/`, `x64/`, `mods/`, `lml/` prefixes), saves under `Documents\Rockstar Games\GTA V\Profiles\<id>\SGTA5xxxx` with snapshots, GTA V bootstrap checks, a GTA V doctor (executable, ASI loader, ScriptHookV, `scripts/`/`mods/` inventory, ScriptHookV log errors, run/library/winner/launch findings), adopt of `mods/`/`scripts/`/`lml/`/`plugins/` as identity roots (vanilla `update/` RPF/DLC trees are deliberately not adopted), and preflight hazards (replaced executables/`update.rpf`, mod-provided `commandline.txt`, missing ScriptHookV/dotnet loaders, base-vs-`update/` duplicates), the OpenIV builder in the Game tab (with the CLI `oiv export`), Deployment smoke coverage exists for `scripts/` archives, a loose root `.asi`, and an `lml/<Mod>/…` tree. Detection, `doctor`, and `bootstrap verify` were run read-only against a real GTA V Legacy install (G: Steam library), which corrected the bootstrap layout to the real `update/` + `x64/` folders (no root `common/`/`platform/`). Mod-id catalog rules still need a modded install.

## Next action

All planned workstreams are implemented and verified. Follow-ups, in priority order:

1. Validate a `tool-package export` package in OpenIV on a copied `update.rpf` before relying on it for real edits.
2. Episode-specific profile presets: a variant-bound profile is one click in the Game tab (`Profile for this variant`), and profiles persist their variant (`profile-variant`). GTA IV preflight now warns about content-level hazards (mod-provided `commandline.txt`, replaced `GTAIV.exe`, wholesale `update/update.rpf`, `plugins/` content with no ASI loader or with duplicate loaders, `.net.dll` scripts with no ScriptHook loaders; paths duplicated between the base tree and `update/`; adopted identity roots are exempt); catalog rules keyed to specific mod ids still need real-install evidence.
3. [x] Per-file conflict winner overrides in the UI (Play panel list/edit; a mod's Conflicts tab reports the effective winner, and the Content tab labels its column as the load-order winner) and in reports: `conflicts` and `explain` now name the override winner (or `none` when an override suppresses every copy), and preflight blocks overrides whose winner provides none of the matched files or whose patterns disagree.
4. Run the Windows CI/release workflow once the repo is pushed to GitHub.
5. Watch GTA IV/Saints Row real use for strategy gaps before extracting shared primitives toward XVPE.
6. GTA V next slices: verify deployment and adoption against a real install (Legacy and Enhanced), and add OpenIV `.oiv` validation alongside item 1.
7. Keep `docs/state-schema.md`, `docs/architecture.md` and `docs/gta-semantics.md` current as schemas change.

## Autonomous loop status

The `/loop 1m` improvement run stopped here (last commit before the stop note).
Its scope is complete: the full phase plan is implemented, the suite is green
(277 unit + 7 smoke), and the CLI/UI parity gaps found along the way are closed
(winner overrides everywhere, trash and interrupted-install recovery in Health,
profile bundles, `.wrap`, state report, archive passwords, OpenIV builder,
profile variant/launcher persistence, adapter-aware saves and dependency
panels, atomic instance registry with forget/register/last-used sync).

A second `/loop` pass targeted GTA IV and fixed real defects: `scripts/`
content and loose `*.net.dll` scripts route to `scripts/` (proven end-to-end),
overlay roots keep their full prefix (`update/common/...`, proven end-to-end),
adopt references live folders as identity roots (proven via the CLI), GTA IV
save snapshots capture `Profiles/<id>` on Windows and use collision-free ids,
`eflc`-bound profiles prefer the EFLC save folder, doctor/last-run read the
ScriptHook/ASI loader logs and flag missing or duplicate loaders, preflight
warns about `commandline.txt`/`GTAIV.exe`/`update.rpf` replacements, missing
loaders and base-vs-`update/` duplicates, OIV packages are refused at import,
FusionFix is required only on Complete Edition, and SA-only commands (catalog,
`doctor --fix`, `compat --fix`, state-report sections) are gated away from
other adapters.

A third `/loop` pass added a GTA V adapter (item 11): Legacy/Enhanced detection
and variants, a `gta-v-loose` strategy set, placement (ASI at the root,
`*.net.dll` to `scripts/`, overlay prefixes for `update/`/`x64/`/`mods/`/`lml/`
and friends), saves under `Documents\Rockstar Games\GTA V\Profiles` (scan,
snapshot, restore), bootstrap and doctor checks, adoption of mod folders as
identity roots (vanilla `update/` deliberately excluded), preflight hazards,
the OpenIV builder, and smoke coverage for `scripts/`, root `.asi`, `lml/` and
adopt. Detection, doctor, bootstrap, adopt and save discovery were validated
read-only against the real GTA V Legacy install; that testing corrected the
bootstrap layout to `update/` + `x64/`, excluded the 71 GB vanilla update tree
from adoption, and fixed a duplicate save-folder warning.

A fourth `/loop` pass targeted Saints Row 2 and was driven by the real installs:
SR2 saves are `*.bbsave` under `%LOCALAPPDATA%\THQ\Saints Row 2` (discovery and
snapshots; Documents fallback), SR2 `Mods/<folder>` trees are adopted as identity
roots and packages carrying `Mods/<mod>/…` materialize exactly there,
Juiced/patched-exe diagnostics and a "Mods without Juiced" warning were added,
`bootstrap verify` now follows each Saints Row game's real layout (SR2
Juiced/Mods, legacy SR3 `packfiles/pc`, Remastered required `cache/` plus videos/steam_api64) instead
of the SA checks, SR3/Remastered saves are found in Steam cloud
(`userdata/<uid>/<appid>/remote`, `sr3save_*.sr3s_pc`), SR3/Remastered adopt the
same mods folders, SR2 preflight warns about Mods content without Juiced and
wholesale `.vpp_pc` replacements, and a reviewed `.vpp_pc` package is deployed
as a journaled/backed-up archive copy (previously it silently copied nothing).
Smoke coverage: SR2 Mods archives, SR2 adopt, and the vpp review gate.

A fifth `/loop` pass targeted Saints Row 3 and was again checked against the
real installs: the `sr3` variant lists `SaintsRowTheThird_DX11.exe` and
`game_launcher.exe` as launch targets, the wholesale `.vpp_pc` preflight hazard
now applies to every Saints Row adapter (Juiced warnings stay SR2-only),
legacy SR3 `packfiles/pc/...` archives are review-gated and keep their tree
when materialized, Remastered `cache/*.vpp_pc` replacements keep the `cache/`
folder (previously flattened into the root), and `bootstrap verify`/
`doctor` now require and inventory Remastered’s `cache/` archives (44 on the
real install). Smoke coverage: SR3 packfiles placement and the SR3R cache path,
both through the review gate.

A sixth `/loop` pass continued SR3 work: nested `.vpp_pc` replacements
(`packfiles/`, `cache/`) are now covered by the wholesale-archive preflight
warning, mod-provided `display.ini` is flagged (video settings), doctor reports
Remastered crash dumps — count, newest dump and its UTF-16 build id — and
Saints Row 3/Remastered cloud-save snapshots are covered by a restore test.
The missing-save-folder error now says the game may not have been launched yet,
and Steam userdata discovery probes `ProgramW6432` too.

A later SR3 pass made archive inventories consistent
(“38 .vpp_pc archive(s) under packfiles/pc” for legacy, “44 … under cache” for
Remastered), both count-verified read-only against the real installs, and
reported the 4GB/LAA flag for both legacy SR3 executables in doctor and
`bootstrap verify` (real install: both applied), and reported the legacy SR3
Steam changelist build marker (real install: 985785).

A seventh `/loop` pass returned to SR2: Juiced crash dumps under
`Juiced/CrashDumps/` are reported (count + newest), Juiced's own `JUICED - …`
Mods folders are classified as bootstrap/patch content instead of adoptable
mods, and doctor’s Mods inventory now reports files and folder counts (real
install: 313 files across 9 folders). Adoption on the real install now lists
those nine core folders under bootstrap and explains that there is nothing to
adopt.

An eighth pass tightened Juiced core matching to the exact `JUICED - …` naming
(a user mod like `JuicedFix` still adopts), distinguished core vs user folders
in the Mods inventory (real install: “313 files across 9 folders (9 Juiced
core)”), rendered crash-dump timestamps (`2026-11-21 21:14:52 UTC`), reported
adopted identity files as “already in place” in `plan-run`/preview instead of
counting them as copies, and added a doctor `saves` finding (resolved folder +
save count) across every adapter — on the real SR2 install: 3 saves.

A ninth pass recognised Juiced’s full patch shape (unpatched backup
`SR2_pc.exe.bak`/`sr2_pc_unpatched.exe`, `patches/xdelta3.exe` assets, `.vcdiff`
packages flagged as manual patcher work), scanned `Juiced/logs/` for failing
`Mods/` entries (placeholders ignored), and matched adopted `Mods/<name>` folders
to already-imported mod ids so adoption reuses configs instead of duplicating
them.

A tenth pass added the SR2 executable’s large-address-aware (4GB) check to the
doctor and to `bootstrap verify` (real install: applied), so a missing 4GB patch
is visible before memory-heavy mods crash.

An eleventh pass named the newest Juiced log in doctor, and made the
“Mods/ without Juiced” preflight warning count adopted identity content as well
as files a run would copy — an adopted profile no longer passes silently when
Juiced is missing.

A return pass on San Andreas, checked against the live profile: pending-cleanup
findings now say when the run was prepared, and single-file install roots (root
DLLs/ASIs such as `alsoft.ini`) index under their own file names instead of one
empty target — the real profile now reports the true conflict
(`alsoft.ini`, winner `earshotmod`) in `conflicts`, `explain` and preflight.
Baseline (232/232 unchanged) and ModLoader prune (no stale sections) remain
clean on the real install.

Further progress needs the owner: items 1, 4, 5 and 6 above (OpenIV validation on
a real archive, a pushed CI run, real GTA IV/EFLC, GTA V and Saints Row play
testing — especially mod-id-keyed compatibility rules, which need evidence from
a modded install). Restart any loop anytime with `/loop 1m continue to find ways
to improve the <game> modding functionality, flexibility, reliability,
security, and user experience of the manager.`

A stress-test pass turned real mod archives into design input instead of
guessing: readme prose is now layered onto the package plan and reconciled by
specificity (generic "how to install" guidance and negated "cannot be
installed" sentences no longer become install roots), identical operations are
deduplicated, folders that mix component destinations are split into per-file
operations, ModLoader trees are found under wrapper folders, loader/proxy DLLs
become explicit bootstrap candidates, and `generated_roots` +
`import --refresh-roots` let corrected planner routing reach already-imported
packages while preserving hand edits. Details and the open requirements are in
`docs/plans/stress-test.md`.

A follow-up stress batch added resolution/runtime/extra variant detection and
option ownership: sibling variant folders are treated as one mutually
exclusive choice instead of installing every copy, readme sentences naming one
variant inherit that optionality, and `available_options` is refreshed from
analysis while hand-added options are preserved.

An explain-diff pass made file conflicts legible at line level: `explain
<file> --diff` resolves every provider's source file and shows the settings
lines the winner adds or overrides, ignoring comment-only noise. Load-order
and external-tool strategy (LOOT, MO2, Fabric/Forge metadata, patch layer) is
recorded in `docs/plans/conflicts-and-load-order.md`.

A load-order pass made ordering rules executable and visible: a generic
constraint solver (`planning/load_order.rs`) is fed by SA catalog
`priority_above` rules and per-mod `priority_above` lists, `load-order
[--json] [--apply]` reports the proposed order with every constraint's
evidence and status, and the Profile view gained a "Solve load order" button.
Rule tokens now match mod id, name and install-root paths, so folder-named
catalog rules find id-named imports; on the stress profile the RoSA/Proper
Fixes rule is applied instead of silently missing.

A GTA IV stress batch (14 mods, profile `stress-test` on the GTA IV install)
drove two generalizations recorded with the SA work: overlay trees are found
at any depth with adapter-declared root aliases stripped (`GTAIV/pc` -> `pc`,
`Some Mod/Main Files/common` -> `common`), and sibling payload folders that
ship the same file names (Main Files / Minimal Edition / Backups) are treated
as mutually exclusive options. Adapter variant folders (IV/EFLC/TBoGT/TLAD,
GTA V legacy/enhanced) are explicitly cumulative. Preflight on that profile
reports real cross-mod conflicts (handling.dat, playerped.rpf), update-overlay
duplication, and review blockers; `explain --diff` resolves GTA IV providers
too. Remaining gap: IMG/RPF-only packages import with no operations and should
become explicit manual payloads.

A manual-payload pass closed the GTA IV IMG-only gap and generalized it: any
uncovered file whose extension the adapter cannot copy (IMG/RPF and archive-
bound assets -> OpenIV, xdelta/vcdiff -> patcher) is recorded in mod.json as a
manual step with path, tool and reason, shown by analyze, mod info and a
preflight warning. Files a planned root installs are filtered out. On the GTA
IV stress profile the map/radar, Hi-Res misc, LibertyTweaks, Improved
Animations and Beaten & Bruised packages now report 3-28 manual steps instead
of importing empty.

A GTA V stress batch (10 mods, `stress-test` on the GTA V install) fixed
three generic planning bugs and closed a safety gap: option detection matches
path segments rather than words inside file names (ExtendedCameraSettings is
payload again), unknown top-level payload folders in GTA IV/V keep their name
under the game root (menyooStuff), and a copy-time invariant blocks any known
loader/proxy DLL or game executable from being materialized by an ordinary
root (ScriptHookV's bin no longer copies dinput8.dll/ScriptHookV.dll silently;
the journal records blocked_bootstrap). Nested .oiv packages are manual
payloads (OpenIV). ReShade-style resource packs remain an open "unrecognised
payload" case.

A Saints Row 2 stress batch (4 mods) added the containment and safety
generalizations the imports demanded: readme/manifest sources are validated
like targets (Gentlemen of the Row's readme named an absolute path), shared-
payload alternatives are matched at any depth (the standalone texture mod now
imports as 24 options and zero roots), and packages with no candidates and no
manual artifacts name their top-level payload paths as `manual placement`
instead of importing empty (SR2 videos, ReShade Shaders/Textures). Resolution
Fix is refused as an installer payload.

A Saints Row 3/save-data pass closed a cross-game data-placement hole and an
archive-listing bug: save packages (SA GTASAsf, SR3 100%, GTA IV saves) and
the profile files written beside saves are now user data — manual payloads,
never install roots, with a copy-time `blocked_save` guard — and the 7-Zip
listing header (the archive's own absolute path) is no longer counted as an
archive entry, which also removes the bogus `E:` manual payload. SR3 female
nude imports as a readme root; its remaining structured-root gap is recorded.

A patch-layer pass turned fine-grained edits into data: profiles can carry a
`patches` map of game-relative targets and ordered line operations
(replace/remove/insert-after/append). Patches run after every mod copy, keep
the file's encoding (UTF-16 stays UTF-16), journal applied/unmatched/missing
edits, and participate in run cleanup so the pre-run bytes are restored.
`profile-patch`, `profile-patches` and `profile-unpatch` manage them; a smoke
test proves apply-and-restore end to end. Remaining patch work: format-aware
key operations, UI editor, portable patch files.

A metadata pass connected the manager to ecosystem manifests instead of
readme guessing: `fabric.mod.json` and Forge/NeoForge `META-INF/mods.toml`
are parsed into `package_metadata` (id, name, version, requires/conflicts/
suggests, ordering BEFORE/AFTER). The data is written to mod.json, shown by
analyze/mod info/report state, and Forge ordering declarations feed the
generic load-order solver as `mod-metadata` edges. Remaining integration work
is recorded in docs/plans/conflicts-and-load-order.md: Bethesda master lists,
pack.mcmeta, LOOT/MO2 importers.

A Bethesda metadata pass extended declared-metadata reading beyond Minecraft
ecosystems: .esp/.esm/.esl plugin headers are parsed (TES4 record, HEDR
version, MAST master files) through a new binary package reader, with each
master recorded as an `after` ordering declaration (master loads first).
Forge/NeoForge/Bethesda ordering now feeds the same load-order solver, and the
import smoke test covers Fabric JSON plus a synthetic plugin header round-trip.
Remaining integration: pack.mcmeta, LOOT user rules/masterlist, MO2 modlist.

An external-tool integration pass added MO2-compatible ordering import:
`load-order --import-list <file> [--mo2]` applies a modlist.txt (top =
highest priority, reversed) or a plain ordered list to the profile, reports
unmatched names, and keeps unlisted mods in their current order. Verified on
the SR3 stress profile. SR3's stress profile now has its two imported mods
added.

MO2 list import also recognises Bethesda plugins.txt: the leading '*' enabled
marker is stripped and the file order is applied directly, so the same
load-order --import-list path serves MO2, Bethesda and plain lists.

Declared metadata now also covers Minecraft resource/data packs: pack.mcmeta
records the pack format and description (format "minecraft-pack"), keeping
ecosystem identification complete across Fabric, Forge/NeoForge, Bethesda and
Minecraft packs.

report state now counts each mod's manual steps (external-tool files) in the
JSON, so the durable state record shows what still needs OpenIV/patcher work.

The bootstrap-provider hint now covers every adapter: SA's missing runtime-layer
checks (ModLoader/CLEO/ASI-loader files) and GTA IV's ASI-loader, ScriptHook and
ScriptHookDotNet findings name the imported library mod that contains the
missing file when one exists, with the same "enable it and run prepare-run"
guidance as GTA V. Healthy installs are unchanged (both still 0 warnings);
unit test covers the SA case.

A UI parity pass surfaced two more pieces of recorded data: the Play panel's
run-preview summary now says how many mods offer option groups (content
included only when chosen at import), and the Install-roots tab lists a mod's
readme load-after constraints with their evidence line on hover. Compile- and
suite-verified.

A durable-state pass completed `report state`: each profile mod now records its
option-group and readme-constraint counts beside manual steps, and the report
records the profile's patch targets and operations. The Markdown table gained
Options / Readme rules columns and a "Profile patches" summary line. Verified
on the live SA profile; tests cover the columns and counts.

A UI conflict-patch pass put the same bridge in the mod details Conflicts tab:
each overwritten file has a "Keep mine" button that builds the patch template
restricted to this mod's losing values and merges it into the selected profile
through a new reusable `merge_patch_document` API. Writing its test exposed a
real validation hole in the portable importer — the target map was passed to
`parse_profile_patches` without a `patches` key, so operations were never
validated; fixed, and an invalid operation now refuses with nothing written.

A conflict-to-patch pass connected analysis to the patch layer:
`explain <target> --patch-template` emits a portable patch document whose
`set-key` operations carry the losing provider's values for every key the
winner overrides, in the shape `profile-import-patches` reads. Verified on the
live GTA IV `handling.dat` conflict (APC/AVAN/… with the losing lines' values);
unit test covers INI keys and token tables. This makes "patch it automatically
or manually" a one-step review: explain → template → import/review.

A doctor-hint pass distinguishes a missing bootstrap that was never imported
from one that is imported but not materialized: the GTA V ASI-loader and
ScriptHookV warnings now name the library mod that contains the file ("`dinput8.dll`
is in imported mod `scripthookv_1.0.3095.0`; enable it in the profile and run
prepare-run") — verified on the real GTA V install; unit test covers the
provider lookup.

A Saints Row loose-content pass closed F15's last gap: adapters declare the
extensions their game loads as loose overrides (SR: `.xtbl`/`.str2_pc`/
`.asm_pc`/`.crc`), and detection routes top-level files as game-root sources
while nested payloads use their folder, so SR3 Female Nude imports as six
game-root files with `Pubic Hair`/`Waxed` option groups instead of one manual
step. Verified on the real package (roots and options as intended, readme root
reconciled); analysis test covers a synthetic SR3 package. The seam is scoped
to legacy SR3 by evidence — SR2 uses `Mods/` and Remastered is unverified, so
neither declares loose extensions (adapter-scope test covers it).

A readme-to-constraints pass closed the load-order roadmap's "readme edges"
item: a "load after X"/"priority after X" line now names its target, import
persists it as `readme_order` in mod.json, and the generic solver consumes it
as a `readme` edge with the author's line as evidence (generic continuations
stay evidence-only). Verified by parser, mapping and solver tests plus a CLI
smoke test that imports a readme-ordering package; `Requires`/`Conflict`
readme lines remain evidence because their targets are runtime layers the
dependency catalog already covers.

A portable-patches pass closed the last recorded patch-layer item:
`profile-export-patches <profile> --output <file>` writes a profile's patch map
as JSON and `profile-import-patches <profile> <file> [--replace]` merges it into
another profile (imported operations validated by the runner's parser;
`--replace` swaps the whole map). Unit round-trip covers merge and replace; the
key-patch CLI smoke test now exports and imports into a second profile.

A UI follow-up surfaced the same information in the per-mod details window:
the Install-roots tab lists the mod's option groups (with the choose-at-import
hint, so roots that look incomplete are explained), and the Notes tab has a
collapsed "Analysis notes" section with the risks, context hints and readme
insights recorded at import. Compile-checked with the full suite and the gate.

The F44 follow-up fixed the tool-package misroute: the SA-oriented
known-game-directory detection is adapter-gated (a top-level `Data/` is not a
GTA IV/V game tree; nested `update/common/data` still routes), and import now
refuses a standalone tool (no candidates/options plus a root-level non-game
`.exe`) with guidance to run it directly. Verified on the real IVDowngrader
(refused; bogus library entry removed) and on Console.HUD (roots unchanged);
unit and CLI smoke tests cover each side.

A twentieth GTA IV batch finished the archive folder: `simple_enb`, `Excellent
ENB` and two FusionFix variants imported into the `stress-test` profile
(manual OpenIV/config steps as expected); `Radio Restoration` is OpenIV `.dat`
resources and stays analyze-only (1 GB). The leftover `IVDowngrader` tool
exposed a misroute — the SA-oriented known-directory rule routes its `Data/`
libraries as `Data -> plugins` — recorded as F44 with the adapter-gating and
tool-package proposal; it is in no profile, so the misroute is inert.

A nineteenth batch finished the GTA IV `_2026-pack` Console set (six members:
Anims, Clothing, Fences, Loading Screens, TBoGT Hud Colors, Vegetation),
imported into the GTA IV `stress-test` profile with no new findings — the
episode-only package routes as a normal ModLoader root, confirming the F33
cumulative-variant rule on real data; remaining manual steps are OpenIV
texture/`.wad` content.

A doctor/adopt audit on the live SA stress profile found 0 errors and 0
warnings, but the suggested `adopt --merge` for three unmanaged ModLoader
folders is a no-op: each matches an already-imported mod whose roots target the
game root. The doctor side is fixed: such a folder now gets a
`modloader.unmanaged_matched_folder` finding that names the matched mod, the
targets its roots use, and a fix that does not suggest the no-op; the generic
adopt suggestion covers only unmatched folders (verified on the live install;
unit test covers both). The identity-root semantics for matched folders remain
an owner decision (F43). Doctor also reports a pending
real-profile run journal (`run-save-july-2026…`, prepared 2026-12-01 01:34
UTC), which the end-of-run cleanup covers.

A plan/option-visibility pass made option ownership visible where it matters:
`plan-run` now lists every enabled mod's detected option groups (their content
is included only when chosen at import, so a missing payload is explained),
and `mod.json` records `generated_options` alongside `available_options` so a
re-import replaces stale planner detections while keeping hand edits
(`--refresh-roots` adopts the fresh set outright). Verified on the live SA
stress profile: the plan names SA_DirectX's 13 tiers, the Willowfield
conditional and the HD/SD pair, and a re-import dropped a stale option the
earlier union could never remove.

A coverage pass marker-scanned all 108 GTA V car archives: the pool repeats
the already-covered add-on/replace, `.oiv` and FiveM/SP shapes (no `mods/`
trees, almost no loose `dlclist.xml`), so the remaining cars add no new
structure and are imported on demand only. The multilingual readme-evidence
item is recorded as not pursued (detecting equivalent translations needs
language detection; plan-level dedupe already prevents duplicate operations).

The F42 follow-up made sentence-style conditional folders ("If you also use X
add this") optional options instead of unconditional roots, and excludes them
from shared-file alternative grouping so the condition's own file names do not
make the main payload the "other alternative" — verified on the real
Willowfield package (only the conditional is optional; the main tree installs
normally). Tests cover both behaviours.

An eighteenth SA batch (HD Ten Green Bottles, 90s Atmosphere Weapons,
Willowfield Retextured, HD CJ) added two general rules: `hd`/`sd` join the
resolution variant markers, so HD/SD deliveries of the same content are one
choice; and filesystem metadata (`desktop.ini`, `Thumbs.db`, `.DS_Store`,
`.gitkeep`, `.keep`) is never payload, through the same predicate as
documentation. A conditional support folder named as a sentence
("If you also use … add this ->") is recorded as an open class (F42). Both
fixes verified on the real packages; tests cover each.

An inspection pass surfaced the data the planner already records: `mod info`
now prints a mod's detected `option groups` (with the `--include` hint) and
its `notes` (risks, context hints, readme insights), both previously written to
mod.json but invisible. `ModConfigJson` gained `available_options`/`notes`
fields (serde-defaulted, so existing configs load unchanged); verified on
SA_DirectX, whose 13 quality tiers and notes now show in `mod info`; parsing
unit test covers the fields.

A seventeenth SA batch (RagDollPhysics, remastered-cj-insanity,
RealVehiclesSoundsII) fixed two detections: a ModLoader folder named as a
phrase (`to modloader/…`) is recognized as the tree at any depth, and the
installer-payload heuristic now counts audio/video/raw-texture payloads as
content, so a real vehicle-sounds package shipping a game executable and 187
`.wav` files imports instead of being refused as an installer. Both verified
on the real package; unit tests cover the phrase folder and the heuristic
boundary.

A sixteenth batch returned to San Andreas (password-protected MixSets,
SA DirectX 2.0, Atmosphere Interface Pack, Proper Vehicles Retex 2K). Three
general fixes: quality tiers (`1 - High`, `2 - Medium`, …) are one choice and
shared-file alternatives collapse to their family folder; a script config
named with an author suffix follows its script; and synthesized manual
payloads collapse to their option folder (SA_DirectX went from 605 per-file
manual steps to 21 tier-level steps). The password route was verified on the
real encrypted archive.

A fifteenth GTA IV batch (Console.HUD, Console.Peds, SupremacyArms) fixed two
placement/reporting defects: base and episode overlay trees
(`update/common` beside `update/TBoGT/common`) are cumulative rather than
mutually exclusive options (the variant-token exclusion now checks every path
segment), and extensionless file names (`WEAPONS`, `EXPLOSIONS`) no longer
match ordinary prose as readme evidence. Both verified on the real packages;
tests cover each.

A fourteenth GTA IV batch (FusionFix, Rivers of Blood, iCEnhancer, plus the
multi-volume Fusion Overloader pack) added two general fixes: later volumes of
a `…partN` split archive are refused with guidance to import the first volume
and keep every part beside it (unit-tested; the 2.3 GB set itself was
integrity-tested with 7z and not imported), and readme evidence no longer
matches generic folder prose (`textures` no longer inherits a "HD blood
textures" line; distinctive names like `Fivem Files` still do).

The F30 follow-up extended the option vocabulary: loader-delivery tokens
(`wrapper`/`injector`) join the install-mode family, and an architecture
family (`x64`/`x86`/`x32`/`win64`/`win32`/`amd64`/`64-bit`/`32-bit`) groups
sibling builds. Verified on the real ENB package (`available_options` records
`Injector version`/`Wrapper version`); tests cover both families, and a lone
`x64` game-tree folder stays an ordinary folder.

A thirteenth batch returned to GTA IV with ENB, DXVK and ZolikaPatch packages.
It produced one general fix: a `.ini` whose stem matches a candidate plugin
now becomes a `same target as plugin` candidate instead of a manual step
(verified: `ZolikaPatch.ini` plans beside its ASI). The ENB wrapper/injector
pair and an architecture-folder family are recorded as the next option gap
(F30).

A readme-table pass closed the last recorded option-group gap in part: a
readme table describing two or more same-kind payloads with choice wording
becomes a `readme.choice-table` option-set insight (alternatives listed with
the readme line as evidence), `analyze` now prints readme insights at all, and
re-import unions analysis notes with hand edits rather than letting the old
`notes` array erase them. Verified on RSE5.3 (`analyze` and mod notes both name
the two `.oiv` alternatives); analysis and merge unit tests cover it.

A patch-preview pass added a read-only check for fine-grained patches:
`profile-patches <profile> --preview <target>` applies the profile's patches
for that target in memory using the same parser, engine and text decoding as
a run, and reports operations, applied/unmatched counts and the lines that
would be added, changed or removed — without writing or journaling. Unit test
proves the file is untouched and a target without patches is refused; the
key-patch smoke test now previews before it runs.

A twelfth GTA V batch (a car shipped as FiveM server assets, a loose
`dlc.rpf` and an `.oiv`) extended the install-mode family to distribution
targets (`FiveM`, `SP`, `MP`, single-/multi-player spellings), so the same
content offered for different runtimes is one mutually exclusive option group.
Verified on the real package; analysis test covers the FiveM/SP pair.

An executable-payload pass closed the other recorded SA stress item: a package
file that matches the target install's declared executables (any variant of
the discovered install) is now an explicit `game executable` manual step with
its readme evidence, instead of a risk note with no operation. Verified on
`SA_-_Essentials_Pack` (`gta_sa.exe`, `.pdb`, `bass.dll` and the fix folder all
surface with their readme lines); unit test covers the adapter-driven match.

A documentation-class pass acted on a recorded SA stress finding: files under
folders named as examples, samples, templates or docs are documentation, not
payload — the predicate excludes them from install candidates, manual
payloads and synthesized payload names, while whole-token matching keeps a
real `ExampleMod` folder installable. Verified on `silents_asi_loader_13`
(the `advanced_plugin_management_example` folder is no longer a manual step;
its three real roots are unchanged); unit tests cover both sides.

An explain-diff legibility pass paired the winner's and loser's changed lines
by key (text before `=`/`:` or the first whitespace token), so a config record
is one `override` block with both line numbers instead of two lists a reader
had to match by eye. Verified on the live GTA IV `handling.dat` conflict
(APC, AVAN, BUFFALO, … each paired); unit tests cover keyed records and
INI-style settings.

A fifth GTA V batch (the RSE5.3 sound pack) added readme-to-payload evidence:
a readme line naming a payload's file or parent folder is attached to that
manual step (`readme_evidence`, shown by `analyze` and `mod info`), so
descriptions like "Full Mod" / "Only Sound Version" and the FiveM-runtime note
reach the user instead of being dropped as prose. The field is persisted in
mod.json and documented in `state-schema.md`; analysis test covers file-name
and folder matches and the no-evidence case.

A fourth GTA V batch (a wrapped nested-`.oiv` car plus a link-only placeholder
archive) added one guard: `import` now refuses a documentation-only package
(no install candidates, no manual payloads, no option groups) instead of
creating an empty mod, with a smoke test and verification on the real
`LINK.zip`. The Veneno package imported correctly as a nested OpenIV manual
step.

A third GTA V batch (three add-on/replace car packages) drove three more
generalizations: the variant-folder vocabulary now treats add-on and replace
distributions as one mutually exclusive choice, and sibling comparison runs at
any depth under a shared parent, so choices under a wrapper folder are found;
the uncovered-payload safety net filters documentation by the file's own name,
not only its top-level folder; and the dlc-pack registration guidance reads the
pack name from `dlcpacks/<name>/dlc.rpf` as well as a bare `<folder>/dlc.rpf`.
Verified on the real packages (options detected for all three; manual steps
10/15/5 after documentation filtering; `bc`/`300sl` registration guidance).

A second GTA V stress batch (3 mods plus two refused bare `.oiv` packages)
drove two generalized readme/payload fixes: documentation files are converted
to plain text before readme analysis (`parsing/documents.rs` turns `.rtf`
control words and `.html` tags into text, so instructions in Word/HTML notes
are no longer invisible), and the unknown-payload safety net now always runs
(an uncovered file beside existing manual artifacts is named individually, so
RER's `pedhealth.meta` is no longer silently dropped). All Saints Row archives
under `E:/Mods/sr2`/`sr3` are imported; the SR3 stress profile lives on the
legacy G: install. Open findings recorded in `stress-test.md`: the add-on car's
`dlclist.xml` entry (inside an RPF). Two follow-ups closed both: the
package-kind gate now refuses known external containers with the tool named
(`.oiv`, `.rpf`, `.img` → OpenIV; `.vpp_pc` → the game's packfile tools)
instead of "unsupported package type", the install-discovery error lists GTA V
among supported games, and GTA V add-on content (`<folder>/dlc.rpf`) now
carries the dlcpacks registration guidance on its manual step. No GTA V
findings remain open.

A patch-layer pass added format-aware key operations beside the line
operations: `set-key`/`remove-key` parse `key=value`, `key: value` (colon only
before the first whitespace) and whitespace token tables, honor an optional
`[Section]` scope, replace in place preserving the separator text, append a
missing key with the file's inferred separator (creating the section when
needed), and report an unmatched remove. `profile-patch` gained `--key`,
`--value` and `--section`; unit tests cover INI sections and token tables and a
smoke test proves set/remove apply after a run and cleanup restores the
original bytes. The profile/Play panel now has the patch editor: it lists each
target with its operation count and per-target removal, and adds operations
(including key ops) through the picker and argument fields using the same
validated add path as the CLI. Remaining patch work: portable patch files.

A declared-dependency pass turned package metadata into an actionable
dependency model (`workspace/declared_dependencies.rs`), general across games:
every enabled mod's Fabric/Forge `requires`/`conflicts` is evaluated against
the imported library using the same id/name/install-root/metadata matcher as
the load-order solver (ecosystem ids resolve to the package that declares
them). Statuses are `satisfied`, `available` (provider imported but disabled),
`platform` (loader/runtime ids) and `missing`; mandatory conflicts with an
enabled provider are `conflicting`. `deps --declared [--profile name]
[--json]` reports them, `deps --satisfy` enables the imported providers (no
downloads), and preflight — for every adapter — blocks on a missing mandatory
provider or a declared conflict while warning about an imported-but-disabled
provider. Rule-token matching now includes package metadata ids/names, so
load-order rules can name ecosystem ids too. Covered by unit tests (statuses,
satisfy idempotence, platform/conflict classification) and a CLI smoke test
(report → satisfy → preflight blocker).

A LOOT integration pass added the last planned external ordering import:
`load-order <profile> --import-loot <userlist|masterlist> [--apply]` reads the
ordering subset of LOOT YAML (`plugins:` name/after/before/req/group and
`groups:` name/after, block or inline lists, quoted scalars, comments, with
`msg`/`dirty`/other metadata skipped) through a small line parser
(`parsing/loot.rs`). Rules become the same `LoadOrderConstraint` edges as
catalog and metadata rules (source `loot`, evidence = the YAML file): `after`
and `req` load the target first, `before` loads the subject first, a group
`after` orders one group relative to another, and ungrouped plugins sort in
LOOT's `default` group. The command previews by default, `--apply` writes the
solved order and refuses a cycle, and unmatched plugin names plus missing rule
targets are reported; `--json` emits the whole report. Previewed against the
live GTA IV stress profile (rules matched real mods, moved one mod, reported an
absent plugin and a missing target); a smoke test proves the apply path. The
same pass stopped profile writes from printing to stdout, so `--json` output
for load-order and profile commands is parseable.

A LOOT-reader robustness pass hardened `parse_loot_rules` for hand-written and
non-canonical YAML: Windows line endings, tab indentation, flow lists whose
items contain commas inside quotes, empty `[]` lists and double-quoted `#`.
The one real defect found was an indentationless block sequence (`after:`
followed by `- 'X.esp'` at the key's own indentation, which YAML permits): the
items were read as new plugin entries, fabricating an empty-name entry and
silently dropping the ordering edge. They now join the open list, while a
mapping item inside an ignored key's block (`msg:`/`dirty:`) stays that
block's content instead of becoming an entry. Tests cover each shape; gate
held at its 400-finding baseline.

A GTA V gameplay stress batch imported `DriveV 7.0` and `Realistic Weapon Play`
into the GTA V `stress-test` profile (21 mods). It found a silent-loss defect:
`Install.oiv`/`Uninstall.oiv` were classified as readmes because readme
detection matched the word "install" with no extension check, so their binary
contents were dumped as readme text and the package's actual OpenIV payloads
appeared in no root and no manual step. A readme must now be a text document
(extension allowlist), which restored both `.oiv` files as OpenIV steps. The
same batch showed uninstall artifacts (`Uninstall.oiv`, an `Uninstall/` copy of
the game's original data files, `Uninstaller.oiv`) listed as ordinary install
steps; a path whose segments name an uninstaller is now a removal step (tool
`uninstall`) and never an install candidate. Both fixes are generalized at the
name-vocabulary and payload layers with unit tests; findings F46/F47 recorded
in stress-test.md, gate held at 400 blocking findings.

A GTA V util stress batch imported `AddonSpawner 1.5.4`, `GTAV Config v30` and
the `fwBoxStreamerVariable/DecalsLimit` patch into the GTA V `stress-test`
profile (24 mods). Two generalizations came out of it: a plugin's config now
follows it whatever its container format (the `.toml` beside the decals-limit
`.asi` joined the plan; `plugin_config_stem` accepts ini/cfg/toml/json/yaml/xml
by shared stem), and "main <game> folder" wording is recognized as the game
root, so AddonSpawner's data folder is planned as `AddonSpawner -> .`
(direct-managed) instead of being left manual, with game subfolder qualifiers
("main mods folder") excluded. The import summary now reports only manual steps
the plan does not install — it had claimed a manual step for a folder the same
plan installed. Two open items recorded in stress-test.md: F50 (GTAV Config's
goal/multiplier option tree and readme-declared `update.rpf` destination) and
F51 (re-import unions stale analysis notes with fresh ones). Tests 419 unit +
25 smoke, gate held at 400 blocking findings.

A re-import-staleness pass closed F51: `mod.json` now records
`generated_notes`, the analysis notes the last import produced, mirroring
`generated_options` and `generated_roots`. On re-import, a note still matching
that snapshot is replaced by the fresh analysis — so a corrected readme parser
no longer leaves its old contradictory notes behind — while a note outside the
snapshot is a hand edit and survives; `import --refresh-roots` adopts the fresh
set outright. Configs written before the snapshot keep the old union so no user
text is lost, and one `--refresh-roots` re-import cleans them (verified on
AddonSpawner: 18 notes with the stale "unknown target" line, 15 after, stable
across further re-imports). Tests cover stale-drop, hand-note survival, legacy
union and refresh adoption; gate held at 400 blocking findings.

A GTA V graphics/util batch closed F52: `NaturalVision+Evolve...zip` (7.1 GB)
uses Deflate64, which the native zip reader refuses ("unsupported Zip archive:
Compression method not supported"), so analysis failed outright even though the
configured 7-Zip backend reads the archive. `is_native_zip_supported` now probes
the archive's first entries and routes every zip operation — listing, readme
previews and extraction — through 7-Zip when the native reader refuses an
unsupported zip feature; corrupt and encrypted archives keep their own errors,
and listing falls back a second time on an unsupported-method error. Verified
on the real package (79 entries listed, HTML install guide parsed) and end to
end on a synthetic Deflate64 zip imported and removed; unit test covers the
backend choice. The OpenIV setup packages (`300_openiv.zip`,
`OpenIVSetup_offline.rar`, bare `ovisetup.exe`) are refused with tool guidance.
Tests 422 unit + 25 smoke, gate held at 400 blocking findings.

A choice-vocabulary pass advanced F50. The variant-family key now recognizes
degree words ("For Less Mods" / "For More Mods", "Default" / "More" /
"Remove", "Stock") and multiplier tiers ("0,1x traffic", "5x peds"), so
sibling folders that state one setting level each are one choice instead of
unrelated payloads. Generic path classification also treats superseded-version
trees ("Old Versions", "Previous Versions", whole phrase) and "Backup(s)"
folders as reference material — excluded from candidates, option families,
manual payloads and synthesized names, so a downgrade or stale copy is never
offered as a choice. Measured on GTAV Config v30: 754 options / 748 manual
steps mid-pass (every old-version tree made families) → 44 options and 42
manual steps after the exclusion, with no Old Versions or Backup entries while
the files stay visible in the library. Tests cover level families and
reference-folder names; gate held at 400 blocking findings.

A regression-sweep pass refined F50's reference rule: superseded-version and
backup trees are reference material only when they are not under an explicitly
optional ancestor, because iCEnhancer ships `Optionals/Miscellaneous/Older
versions/` as a documented choice. The predicates are now split —
`is_documentation_folder_name` (examples/samples/templates/docs) and
`is_reference_folder_name` (old/previous versions, backup) — with the reference
half bypassed inside `Optionals`/conditional folders. Re-importing the two
affected mods gives the intended results: `beaten_bruised` drops its `2.
Backups/` copies (10 → 5 manual steps) while keeping all five main files, and
iCEnhancer keeps its older-version entries under the Optionals choice. A sweep
of all 127 imported mods found only three configs with level-word install roots
and none is reclassified by the new family key. Tests cover the optional
exemption and reference names; gate held at 400 blocking findings.

A readme-destination pass finished F50's remaining layer and found a hidden
readme (F53): GTAV Config's only install guidance is `Read Me.txt`, and
readme-name matching required the joined word `readme`, so the spaced name was
invisible and its destination statement unreachable. Spaced and hyphenated
forms now name a readme (`read me`, `read-me`, `leia me`, `leia-me`, still
text-extension-gated). With the guide parsed, a readme line that names an
archive destination (`Mods/Update/update.rpf/common/data/`, `models/gta3.img`)
and a shipped file by stem now records that file as an OpenIV manual step
carrying the destination in its reason and the line as evidence (F54); planned
files, documentation and uninstall artifacts are skipped, and specific readme
evidence is not overwritten by the generic evidence pass. Verified on GTAV
Config v30: 42 per-file OpenIV steps with the update.rpf destination instead of
42 opaque folder placements; analysis test covers the mapping. Tests 426 unit
+ 25 smoke, gate held at 400 blocking findings.

A GTA V graphics batch (D:/GTA 5/Graphics) imported six packages into the
stress profile (30 mods): V Remastered World, Sparky's Traffic Overhaul,
INTER QuantV/ReShade preset packs, E.R.O 1.9.4 and the INTER preset for
Extended Camera Settings. The add-on `dlc.rpf` guidance, preset option
families and root-level preset install all behaved as intended. F55 fixed: the
superseded-folder rule now understands abbreviated names (first tokens
old/older/previous/outdated + version(s)/ver/vers), so E.R.O's
`Old ver. 1.9.3/` installers are reference material (3 steps → 1) while
`Legacy`, a live build variant for some games, stays payload. F56 recorded
open: sibling alternative *files* (`Sparky's … Realism Version.oiv` vs
`… Variety Version.oiv`, RSE's pair) are not grouped as a choice, so both read
as required steps; the proposed layer is an alternative group on manual
payloads. Tests 426 unit + 25 smoke, gate held at 400 blocking findings.

A manual-payload choice pass closed F56. Sibling installer files that are
alternatives — Sparky's `Realism Version.oiv` / `Variety Version.oiv`, RSE's
`StandardFull.oiv` / `OnlySound_NoMeta.oiv` — previously read as two required
OpenIV steps. `ManualPayload` now carries an optional `choice_group`; the
analysis groups sibling payloads with the same parent, extension and tool whose
names carry a choice marker (`version`, `full`, `only`, `edition`, `replace`,
`add-on`, …), records the group on each payload, adds a context hint
("N alternative `.oiv` packages under `<folder>` — apply one"), and `mod info`
prints "choice: <group> (apply one)". Sequential installers (`PART ONE`/`PART
TWO`, disks, volumes) are excluded; the field is written to mod.json only when
present. Verified on both real packages (RSE's four FiveM `.rpf` files stay
ungrouped because all are needed; NaturalVision's two-part installer is not
grouped). Tests 427 unit + 25 smoke, gate held at 400 blocking findings.

A mod-details UI pass closed the remaining parity gap from the manual-payload
work: the per-mod window gained a "Manual steps" tab listing every external-
tool file with its tool and reason, its alternative-installer choice group
("choice: … (apply one)"), and the readme line that names it. Previously these
steps were visible only through preflight, `mod info` and `report state`, so
the conflicts-and-manual-tooling story that F46–F56 built was invisible in the
UI. Compile- and suite-verified (egui view added beside Install roots; no state
or schema change).

A GTA V/IV stress batch imported QuantV SinglePlayer, Custom Muzzle Core
Effects and CityLights into the GTA V profile (33 mods) and the EFLC vehicle
compatibility files into the GTA IV install (first import went to the wrong
install; removed and re-imported, and added to the IV stress profile). The SA
`realistichnye-hd-jeffekty-nextgen` package is a single encrypted `txt.zip`
inside a plain zip; its import aborted with "…which is not supported" even
though --password-file/--password-env apply to nested archives too. The
encryption error now names that route (and says when a supplied password did
not open the archive), verified end to end with a nested encrypted probe that
imports with the password. Two open findings recorded: instruction-named path
prefixes ("Paste to your GTA IV directory/…") are routed correctly but kept as
source prose (F58), and CityLights' readme-prose choices (HPS vs LED, Manual
install vs OIV installer) are not detected as families (F59). Tests 428 unit +
25 smoke, gate held at 400 blocking findings.

A large-package SA batch imported the two remaining sizeable San Andreas mods
(E:/Mods/GTa Sa): Jefferson and Idlewood Retextured (501 MB, two nested
ModLoader loader folders) and Proper Fixes (527 MB, conditional `(optionals)`
tree, plain and RoSA variants, four `.img` replacements). Both are in the SA
stress profile (64 mods) with no new structural findings: Jefferson is one
`modloader/100_…` root, Proper Fixes awaits review as an img-pack and lists 14
honest OpenIV/manual steps (its `.ide`/`.ipl`/`.col` merge files genuinely need
hand placement). Preflight afterwards exercised the conflict knowledge base on
real data — `rules/sa-compat.json` fired "Storyline Improvement and Proper
Fixes both replace the mission script; do not enable both" — and reported
accurate review blockers and runtime-layer warnings. No code change this tick;
F58/F59 remain the open findings.

A delivery-mode pass advanced F59: `manual`, `install` and `installer` join the
install-mode marker vocabulary, so a package that ships a loose
`Manual install/` beside the tool's `OIV installer/` presents them as one
choice instead of unrelated folders. Verified on CityLights: the option tree now
lists both delivery folders beside the four per-method Low/Medium LOD choices
(10 options; previously 8 LOD-only). The package's HPS-vs-LED light sets remain
invisible because the labels exist only in readme prose; the readme-enumerated
option-set insight is the remaining F59 item. Tests 429 unit + 25 smoke, gate
held at 400 blocking findings.

A readme-prose option pass completed F59: a line that talks about install
choices ("install option", "option to choose", "choose one of", "choose
between") and names sibling folders by a distinctive word now makes those
folders option roots, with a context hint; generic words never count as
labels and a choice needs at least two sibling folders. Verified on CityLights:
the option tree now carries Manual/HPS, Manual/LED and their OIV counterparts
beside the eight LOD choices (14 options), matching the readme. A sweep of all
imported readmes using choice phrasing re-imported five mods; four were
unchanged, and the fifth exposed F60: Storyline Improvement's core folder is
listed as an option (and a manual placement) although its readme names it as
the install — pre-existing on HEAD, recorded open with the proposed ordering
fix. Tests 430 unit + 25 smoke, gate held at 400 blocking findings.

A payload-ordering pass closed F60. Storyline Improvement's core folder was an
option (and a manual placement) although its readme names it as the install,
because the shared-file-name alternatives rule saw that every `.Bonus` file name
exists in the main tree (29/29 in 69) and treated bonus as an alternative. The
rule now drops a candidate whose names are a strict subset of another's: that is
an overlay of the same files, not a different complete choice; equal name sets
stay alternatives. Verified on Storyline (core is now a modloader root, `.Bonus`
and `.Recommended` stay options) and swept by re-importing the nine mods that
had used the rule: seven unchanged, Proper Fixes lost one redundant nested
option (content still installs under its option parent), Excellent ENB lost a
false pairing (two standalone extras now independent roots), and `sa_mixsets`
could not be re-imported without its password so its options are unchanged.
Tests 431 unit + 25 smoke, gate held at 400 blocking findings.

A GTA IV leftover batch imported FusionFix v5.1.2 (208 MB) into the IV stress
profile (35 mods); `Modded Files/` turned out to be the extracted copy of the
already-imported Realistic Handling & Physics, and the 2.3 GB multi-volume set
and 1 GB Radio Restoration stay analyze-only by size. With three FusionFix
versions in one profile, a visibility gap appeared: their external-tool steps
name the same four `.img` paths (and two ship `vulkan.dll`), yet nothing
reported the collision because those steps are never materialized. New
`collect_manual_step_collisions` groups enabled mods' external-tool steps by
normalized package path and `conflicts` now lists shared paths after the file
conflicts (even when there are none), while preflight warns with examples
(F61). Verified on the real profile: five shared paths across the three
FusionFix versions. Tests 432 unit + 25 smoke, gate held at 400 blocking
findings.

A UI parity pass surfaced F61's manual-step collisions where the user works:
opening a mod's details now records which of that mod's external-tool step
paths another enabled mod shares (computed once at open from the profile's
mod configs), and the Manual steps tab marks each colliding step "shared with
<mods> (apply one)" in the warning color beside its readme evidence and choice
group. The mod details view carries the peer map; no state or schema change.
Compile- and suite-verified (432 unit + 25 smoke), gate held at 400 blocking
findings.

A preflight-clarity pass made manual-step warnings honest about choices: the
per-mod warning now appends "alternative installers — apply one per choice"
when the mod's steps include F56 choice groups, and "option-folder steps apply
only when that option is included" when steps live under an option root
(both clauses when both apply). Verified on the GTA V stress profile:
Sparky and RSE gain the alternative-installer note, the add-on/replace car
packages (Mercedes 300SL, Ford GT) gain the option-folder note. Tests 433
unit + 25 smoke (new preflight test), gate held at 400 blocking findings.

A presentation pass closed F50's last item: option groups are no longer
printed as a flat list. `mod info` and the mod-details Roots tab render them as
an indented tree (two spaces per option ancestor, parents before children, so
detection order cannot indent a child above its parent), making a
goal → light-set → LOD hierarchy readable — verified on CityLights (Manual
install/OIV installer → HPS/LED Lights → Low/Medium LOD). Shared helper
`option_tree_lines` with a unit test; no state change. F50 is now fully
closed (choices, reference material, archive destinations, nested presentation).
Tests 434 unit + 25 smoke, gate held at 400 blocking findings.

A kind-vocabulary pass closed the open GTA IV finding: operations whose target
is not inside a `modloader/` tree are relabelled `direct-managed` at plan
build, so GTA IV/V game-tree copies no longer claim a ModLoader that does not
exist (their ModLoaderContent component was the source of the label), while SA
roots under `modloader/…` keep their kind. Verified on the live packages: the
EFLC compatibility-files overlay now records `common` as `direct-managed` and
Storyline's `modloader/100_…` root stays `modloader`; unit test covers the
modloader/direct/other-kind cases. Tests 435 unit + 25 smoke, gate held at 400
blocking findings.

An attempt to close the open GTA IV edition-choice finding (IV/EFLC inside an
optional tree need a variant decision) was designed, implemented, tested and
then deliberately reverted. The candidate rule let a variant segment count as
a choice when an option ancestor precedes it; verified on Responsive Plus it
produced not just `IV` vs `EFLC` but also `EFLC/common`, `EFLC/TLAD/common` and
`EFLC/TBoGT/common` as independent options, inviting a partial EFLC install. A
two-level model (IV-vs-EFLC as one choice, TLAD/TBoGT cumulative inside EFLC)
is needed first; the finding now records that analysis and the rejected
approach. The experimental import's option list was restored with
`import --refresh-roots`; suite and gate unchanged (435 unit + 25 smoke, 400
blocking) with no code change this tick.

A two-level edition model closed the last open GTA IV finding. New
`mark_edition_option_families` makes adapter edition folders (`IV/` beside
`EFLC/`) one choice when a package offers them inside an explicit option tree,
while episode trees inside an edition (`TLAD/`, `TBoGT/`) stay cumulative —
exactly what the reverted first attempt lacked. Verified on Responsive Plus:
options are now Additional options, and `{IV,EFLC}` under each of Clean Color
Filters, Improved Animations Pack compatibility and The Hardcore Lost MC
compatibility; no TLAD/TBoGT options are produced. Analysis test covers the
family and the cumulative negatives. Tests 436 unit + 25 smoke, gate held at
400 blocking findings.

A docs pass closed the two remaining non-owner items in the stress record.
F58 (instruction-named path prefixes such as `Paste to your GTA IV
directory/common/data/…`) is decided, not pursued: routing is already correct
(the destination tail is detected and recorded `direct-managed`), while
stripping the phrase would require renaming the extracted folder during staging
and keeping analysis and staging renames in lockstep; the source path is also
the package's own truth. The state schema now documents the kind relabel (a
root outside a `modloader/` tree is `direct_managed`). The only remaining open
items are owner-gated (F43's identity-root decision and the end-of-run
cleanup) plus re-importing `sa_mixsets` when its password is supplied.
Suite and gate unchanged (436 unit + 25 smoke, 400 blocking).

A health audit ran across all five stress installs after the vocabulary
changes. `doctor`: SA, GTA IV, SR2 and SR3 are 0 errors / 0 warnings; GTA V
keeps its two known install-state warnings (no ASI loader, missing
ScriptHookV.dll) with provider hints. `preflight` JSON parses for every
profile (SA 8/12, IV 20/29, V 9/26, SR2 3/3, SR3 0/1 blockers/warnings — the
blockers are deliberately unreviewed packages). `conflicts`: SA 1, IV 162 file
conflicts plus 5 external-tool collisions, SR2 3, SR3 0. The audit surfaced
one false positive in the new collision report: GTA V flagged `Uninstaller.oiv`
shared by two unrelated mods; uninstall steps are now excluded from collision
grouping (like save data), and the profile reports none while IV's FusionFix
collisions remain. Suite 436 unit + 25 smoke, gate held at 400 blocking
findings; audit results recorded under Verification in stress-test.md.

A docs-truth pass closed the last non-owner bullet in the stress record. The
Verification section's stale suite line now distinguishes the early batch
count (306 unit + 16 smoke) from the current suite (436 unit + 25 smoke, gate
at its 400 baseline), and the remaining "Observed requirements" entry about
readme-table options is marked done: tables stay explicit insights (F28),
readme prose choices become option folders (F59), and alternative installers
share choice groups (F56); only RSE5.3 in ~140 imports produced a choice-table
insight and its pair is already grouped, so no table-specific application was
added without evidence. No code change; suite and gate unchanged.

A size-deferred import was completed: the 2.3 GB multi-volume
`Installation.through.FusionOverloader.part1–3.rar` set imported into the GTA
IV stress profile (36 mods) with its sibling volumes beside it, proving
7-Zip multi-volume extraction end to end (2.3 GB library). The pack routes
four `update/…` trees as direct-managed roots plus six OpenIV `.img` steps
(Various Fixes for IV/TLAD/TBoGT); its 51 update files share no names with the
FusionFix or console overlays, so no new file conflicts appear, and the pack
ships no documentation. With this, every size-feasible package on the scanned
drives is imported; only `Radio.Restoration.Mod` (1 GB, OpenIV `.dat`
resources) remains analyze-only by the earlier size decision. Suite and gate
unchanged (436 unit + 25 smoke, 400 blocking).

The last size-deferred package was re-examined: `Radio.Restoration.Mod` (1 GB)
is not a set of OpenIV `.dat` resources to import but the standalone
`IVCERadioRestoration.exe` tool with its `Resources/` data (including a bundled
`7za.exe`). Import refuses it with the standalone-tool guidance (the same
generalized gate as F44), which is the correct outcome; the stress records now
say so instead of "analyze-only by size". With this, every package on the
scanned drives is either imported, refused with a named reason, or blocked on
supplied credentials (`sa_mixsets`), and no size deferrals remain. Suite and
gate unchanged (436 unit + 25 smoke, 400 blocking).

A plan-building audit completed the post-run health check: `plan-run
stress-test --json` builds the whole plan on all five profiles and reports
zero missing sources — SA 92 roots / 4,135 files / 5.4 GB, GTA IV 79 / 763 /
4.0 GB, GTA V 18 / 78 / 26 MB, SR2 2 / 334 / 396 MB, SR3 6 / 6 / 13 MB — with
overwrites matching the conflicts counts (SA 1, IV 165, V 2, SR2 3, SR3 0).
Every root recorded across ~150 re-imports still resolves to real files, and
GTA V's low root count reflects its manual OpenIV content rather than missing
plans. Recorded under Verification; no code change, suite and gate unchanged.

The owner answered F43: implement the per-profile identity root. `adopt
--merge --apply` now writes a profile `root_overrides` entry (source unchanged,
target `modloader/<folder>`) for a matched live ModLoader folder whose mod
roots do not own it, instead of silently skipping the folder; re-applying is
idempotent, the mod config is never modified, and the CLI reports "identity
roots for matched live folders: N". `doctor` reads the active profile's
overrides when deciding ownership, so modelled folders no longer produce the
matched-unmanaged finding, and the remaining finding's fix names the adopt
command. Verified on the live SA stress profile: three identity roots added
(Immersive Weapons Pack, LivelyTrailers, Open Limit Adjuster) plus one
unmatched local package (RoSA Project Evolved); doctor then reports 0 unmanaged
folders. Schema documents `root_overrides`; tests 438 unit + 25 smoke, gate
held at 400 blocking findings.

The owner restarted the loop with an expanded brief and added
`docs/plans/expanded-scope.md`. New scope recorded there: real-world stress
data doubles as test data (E1), deep ReShade/ENB config integration including
preset mixing (E2), file-level asset picking and texture-pack composition (E3),
replace-to-add-on conversion as a GTA V adapter feature (E4), a mod-development
workflow with an xvpe-facing deploy/diagnostics surface (E5), external manager
integration starting with the DMC5 manager and GTA managers (E6), and
multi-game adapters for the owner's game list (E7) — explicitly deferred until
the GTA/SR phases are declared finished so real-play feedback informs them.
The ordering constraint, layering, open owner decisions and the first unit
(E2 preset inspect/mix) are in the plan. Hardcoding remains confined to
adapters, rules data and tests/fixtures; tests may encode real-world
specificity deliberately.

E2's first slice landed: `preset inspect` (settings with section, value and
line number, `--json` available) and `preset mix` (apply chosen overlay values
onto a base through the existing `set-key` patch engine, preserving comments,
layout, duplicate sections and `=`-in-values; `--only Section/Key|Key`,
`--dry-run`, unmatched selectors reported; no `--only` means shared settings
that differ take the overlay value). New `planning/presets.rs` parses the
comment/section/key=value shape ReShade presets, ReShade.ini and ENB ini files
share. Verified on the real QuantV ReShade presets (cinematic `Techniques`
into basic applied one line) and real enbseries.ini inspection; 3 unit tests +
an end-to-end smoke test (fixture comment names the source package). Tests
441 unit + 26 smoke, gate held at 400 blocking findings.

E2's second slice landed: `preset diff <a> <b> [--json]` lists exactly the
settings that differ between two configs (or exist in only one), with both
values and line numbers, and `preset export-patches <base> <overlay>
--target <game-relative path> --output <file> [--only …]` emits the same mix
as a portable profile patch document, validated by the runner's own parser so
`profile-import-patches` consumes it without materializing a config file.
Verified on the real QuantV ReShade presets (diff and a one-operation
Techniques export) and end to end in the smoke suite (export → profile-new →
profile-import-patches → profile-patches shows the target/key). Tests 443
unit + 26 smoke, gate held at 400 blocking findings.

E3's first slice landed: `compose <output-dir> --take <target pattern>
[--from <mod-id>]... [--profile name] [--dry-run] [--json]` builds a package
folder from files picked out of the profile's content index — the winner per
target by default, a named mod's copy with `--from` — reporting unmatched
patterns and targets the chosen mod does not provide, refusing output paths
that escape the package or sit inside the game state, and writing
`compose.json` provenance (target → mod → source). Verified on the real GTA V
profile (`ExtendedCameraSettings.ini` resolves to the preset mod; `--from` on
the QuantV preset mod selects its two presets and reports the `.ini` files it
does not provide) and end to end in the smoke suite (winner default, loser via
`--from`, unmatched pattern). Tests 443 unit + 27 smoke, gate held at 400
blocking findings.

Compose's provenance handling was finished so a composed pack imports cleanly:
the package now carries a `README.txt` (documentation, ignored by import) with
human-readable provenance, and the machine-readable manifest is written beside
the folder as `<output>.compose.json`, keeping the package free of a stray JSON
payload. Verified with a real compose on the GTA V stress profile (one picked
`.ini`, README inside, sibling manifest) and updated the smoke expectations
(manifest beside the folder, README contents). Tests 443 unit + 27 smoke, gate
held at 400 blocking findings.

E3's asset-family slice landed: adapters declare which extensions belong to an
asset family (`asset_family`: SA txd/dff, GTA IV wtd/wdr/yft, GTA V ytd/ydr;
Saints Row none until evidence), and `compose --take-family texture|model`
selects every matching target with the same winner/`--from` semantics and
reports an unmatched family when nothing matches. Verified on real profiles:
the SA stress profile yields 1,647 texture targets from clean loose content,
while GTA V honestly reports `unmatched: family:texture` because its textures
live inside `.rpf`/manual OpenIV steps. Unit test covers the adapter mapping;
the compose smoke test now also proves a family pick takes only that family.
Tests 444 unit + 27 smoke, gate held at 400 blocking findings.

E3 selections became documents: `compose --save-plan <file>` writes the picks
as a versioned plan (`{version, picks:[{take|family, from?}]}`) and `compose
--plan <file>` replays it, so a curated texture pack is a shareable, re-runnable
recipe. Plans are validated (exactly one selector per pick; a newer version is
refused) and verified on the real GTA V profile (save then replay picked the
same preset `.ini`); replay is covered in the smoke suite and the plan
conversion has unit tests. Tests 446 unit + 27 smoke, gate held at 400
blocking findings.

E6's DMC5 survey landed (`docs/plans/dmc-manager-survey.md`) and produced a
concrete integration: Fluffy Manager 5000's `modinfo.ini` is now package
metadata (`fluffy-modinfo`, name/version). The readme documents `key: value`,
but the manager's own shipped sample uses `key=value`; the parser accepts
either separator (first `:` or `=`) and a real DMC5 package now reports its
metadata. The survey maps Fluffy's archive installs, `installed.ini` state,
backups and features to our manager, and lists next candidates (import a
`Games/<GAME>/Mods` set, read `installed.ini` once its per-file suffix is
understood, screenshot preview) plus three open questions. Tests 448 unit +
27 smoke, gate held at 400 blocking findings.

E6 gained a foreign-archive reader: `foreign scan <dir> [--json]` describes
every archive in a manager's mod folder without importing or extracting it —
shape, entry count, declared package metadata and per-archive errors. Verified
on the DMC5 Fluffy folder: 22 archives listed, names read from `modinfo.ini`
(e.g. `Awakened Rebellion DSD HUD Recolor`), shapes ranging over
mixed/wrapper-folder/installer-payload, and the one archive without modinfo
reported plainly. Unit test covers a flavored archive beside a plain one and a
non-archive file being ignored. This is the groundwork for importing a scanned
set as library entries; reading `installed.ini` still waits on understanding
its per-file suffix. Tests 449 unit + 27 smoke, gate held at 400 blocking
findings.

E2 gained profile-level preset mixing: `preset mix-profile <profile> --target
<game-relative config> --from <mod-id> [--only <Section/Key>|Key]...`
locates both providers of a deployed config (winner as base, the named losing
provider as overlay), takes the chosen differing values and records them as
`set-key` profile patches applied after copies — ReShade/ENB remixing inside
the profile model without materializing a file. Verified on the real SA stress
profile (`alsoft.ini`: one `[eax] enable=true` patch written from earshotmod's
copy, then removed via profile-unpatch), with a smoke test proving the patch
lands and a dry run adds none. `profile-patches` now prints key operations with
key/value/section instead of empty backticks. Tests 449 unit + 28 smoke, gate
held at 400 blocking findings.

E6's foreign install-state reader landed: `foreign state <installed.ini>
[--json]` parses Fluffy Manager's installed-mod records (section, ModName,
install type, game-relative file list). Investigating the survey's open
question showed the per-file numeric suffixes (`….efx.1769672`, `….uvs.7`) are
part of the mod file names (they appear identically in the source archives), not
manager metadata, so install state is a verbatim path list. Verified on the
real DMC5 file: six installed mods with their file counts. Unit test covers the
format. Tests 450 unit + 28 smoke, gate held at 400 blocking findings.

E6 added a migration comparison: `foreign diff <installed.ini> [--profile
name] [--game path] [--json]` unions the foreign manager's installed game
paths and compares them with a profile's plan targets, reporting counts and
the paths only one side has (sampled in text, full in JSON) — what a switch to
or from the other manager would drop and add. Verified on the real DMC5 state
(433 installed files across six mods; no plan given, so all reported
only-installed) and end-to-end in the smoke suite with a synthetic plan where
each side has one unique file. Tests 450 unit + 29 smoke, gate held at 400
blocking findings.

E1 fixture work produced a real fix: a DriveV-shaped integration test
(Install/Uninstall `.oiv`, FiveM resource, `Optional Traffic Edits` with the
game's originals under `Uninstall/`, a readme-declared archive destination)
first failed to see the `Optional Traffic Edits` option because the fixture zip
stored no directory entries — option detection only ran on stored folders. Name-
based option detection now derives folders from file paths as well
(`mark_named_option_folders`, skipping documentation/uninstall paths), so a
package behaves the same whether it is a folder or a zip written by any tool.
The integration test covers the whole DriveV shape (install step OpenIV,
uninstall steps `uninstall`, readme destination attached, option recorded) and
names the real package in its comment. Tests 451 unit + 29 smoke, gate held at
400 blocking findings.

E2's profile inspect side landed: `preset diff-profile <profile> --target
<game-relative config> [--from <mod-id>] [--json]` lists the settings that
differ between a deployed config's winner and a losing provider (nearest loser
by default, both values and line numbers), reusing the preset parser/diff and
the same provider lookup as mix-profile; the difference printer is shared by
`preset diff` and the profile report. Verified on the real SA profile
(`alsoft.ini`: nextgen weapon sounds vs earshotmod) and in the smoke suite
alongside the mix assertion. Tests 451 unit + 29 smoke, gate held at 400
blocking findings.

E3 gained the pick-list: `assets [profile] [--family texture|model] [--match
pattern] [--json]` lists every content target a profile deploys with its
providers in load order (winner last), filterable by adapter asset family and
name pattern, sampled in text and full in JSON. Verified on the real SA stress
profile (1,647 texture assets with their providers), with family filtering and
the JSON listing covered in the compose smoke test. Tests 451 unit + 29 smoke,
gate held at 400 blocking findings.

E4's analysis slice landed and its conversion question was decided: analysis
now emits a replace-only delivery hint for GTA V packages that offer
`[Replace]`-style folders with no add-on sibling in the same family — stating
that the content installs as a replacement and that add-on delivery needs the
author's add-on pack or an OpenIV-built `dlc.rpf`. Automatic replace→add-on
conversion is decided against: the add-on layout is an archive plus
registration data, a repack operation the manager does not do; packages that
ship both already surface the choice. Unit/analysis test covers hint present
and silent cases; the imported car library ships both variants or add-on only.
Tests 452 unit + 29 smoke, gate held at 400 blocking findings.

E6's screenshot parity landed: Fluffy `modinfo.ini` `screenshot` values are
recorded in package metadata (`screenshot` on `PackageMetadata`, printed by
`mod info`), and the mod details Roots tab offers "Open screenshot" for a
modinfo screenshot present in the library source, opening the file in the
system viewer (no image-decoding dependency for one preview). Unit and
analysis tests assert the field parses and is collected; schema and the DMC
survey's feature map updated. Tests 452 unit + 29 smoke, gate held at 400
blocking findings.

E5's first slice landed: `dev-link <folder> --profile <name> --target
<game-relative path> [--source <subpath>] [--id name]` registers a working
folder as an in-place local package (manifest under `local-packages/`, config
under `mods/`, nothing copied to the library) and adds it to the profile, so a
prepare/run reads the live folder and edits are picked up without re-import —
the mod-development loop for working folders. Verified on the real SA profile
(a scratch folder appeared in `plan-run` and `mod remove` cleaned the config,
manifest and profile entry) and end to end in the smoke suite (a file added
after linking is counted by the plan). Tests 452 unit + 30 smoke, gate held at
400 blocking findings.

The assets pick-list gained a provider filter: `assets [profile] [--from
<mod-id>]` limits the listing to targets that mod supplies, alongside the
existing family and pattern filters (verified on the real SA profile: the
Urbanize mod's texture subset). Filters are bundled in an `AssetFilter` so the
function stays within the arity rule; the compose smoke test now also asserts
that a `--from` listing excludes another mod's targets. Tests 452 unit + 30
smoke, gate held at 400 blocking findings.

A generic bulk import landed: `import-batch <folder> [options]` imports every
`.zip/.7z/.rar/.wrap` in a folder serially under one run lock, prints each
failure and continues, then summarizes imported/failed and exits non-zero when
anything failed — usable directly on a foreign manager's `Mods` folder for any
game with an adapter. Smoke test covers a good archive beside a corrupt one
(good imported, failure reported, `mod list` shows the imported mod). Tests
452 unit + 31 smoke, gate held at 400 blocking findings.

E1 added a NaturalVision-shaped integration fixture (the real 7.1 GB package's
classified shape): PART ONE/PART TWO installers stay cumulative with no choice
group, INSTALL `.oiv` pairs are OpenIV steps while their UNINSTALL counterparts
are `uninstall` removal steps, the Default/More Trash Density folders form one
level choice in the option list, and `Optional Add-Ons` is recognized as an
option folder even though the zip stores no directory entries. No production
change was needed — the existing rules hold on the larger shape. Tests 453
unit + 31 smoke, gate held at 400 blocking findings.

E3's composition loop closes in one step: `compose … --import` imports the
composed package into the library and adds it to the profile it was built
from (one run-lock section, refusing `--dry-run`), so a remixed texture pack is
immediately part of the profile. The smoke suite proves the full loop in the
compose fixture (compose with `--import`, `mod list` and the profile both show
the new pack). Tests 453 unit + 31 smoke, gate held at 400 blocking findings.

A live run-loop verification on the real SA install exercised the core promise
with today's code: a scratch profile (`runprobe`) contained one dev-linked
folder (`modloader/DevRunProbe`), `prepare-run` materialized the file,
journalled the run and snapshotted saves, and `cleanup-run <journal>` restored
the pre-run state (probe file removed, journal closed, backups pruned). The
probe mod, profile, save snapshot, its provenance record and probe trash
batches were then removed so the install is left as it was; the active profile
is unchanged (`stress-test`) and fixtures are intact. Nothing failed; this
validates materialize/cleanup on a real install end to end with the recent
dev-link feature. No code change; suite and gate unchanged (453 unit + 31
smoke, 400 blocking).

A tooling audit re-ran the new workbench commands against real state:
`doctor` stays 0/0 on SA, IV, SR2 and SR3 (GTA V keeps its two real install
warnings); `plan-run` builds every profile with zero missing sources (SA 93
roots / 4,135 files — one more root than the earlier audit after later
re-imports); `assets --family texture` lists 1,647 SA targets and honestly none
for GTA V; `preset diff-profile` resolves the SA `alsoft.ini` conflict; and the
DMC5 foreign readers stay healthy (22 archives, 6 installed mods, 433 files).
No defects; the stress-test health section now records the current numbers. No
code change; suite and gate unchanged.

E3 UI picker landed: the mod-details window (Roots tab) now computes the
selected mod's content targets in the profile when the window opens
(`list_profile_assets` with a `from_mod` filter, capped at 200) and lists them
under a collapsible `Compose assets (N)` section; each row's copy button puts
`--take "<target>" --from <id>` on the clipboard, the exact arguments `compose`
accepts, so a texture-pack remix is built straight from the mod you are
inspecting. No new semantics — the list is the same evidence `assets --from`
prints, surfaced where the decision is made. Full suite green (453 unit + 31
smoke) and the gate holds at 400 blocking with no new findings.

Load order became two-way with external tools: `load-order --export-list
<path>` writes the profile's current order as an MO2 `modlist.txt`
(`--mo2`: highest priority first with `+`/`-` activation markers) or a
Bethesda-style `plugins.txt` of enabled entries in load order — the exact
inverse of the existing `--import-list`, so an order survives a round trip
through MO2 or a Bethesda tool unchanged. The export is read-only (it refuses
`--apply` and the import flags in the same invocation), the MO2 sort is
`load_order` descending with an id tiebreak, and both formats are smoke-tested
end to end (export → scrambled import → export; a Bethesda-style check) plus a
unit test covering the disabled-entry marker. Verified against the real GTA IV
stress profile (36 mods exported in both formats). Tests 454 unit + 32 smoke;
gate held at 400 blocking findings.

Conflict clarity scaled from one target to a profile: `conflicts --diff
[--limit N]` (the plain list gains `--diff`) runs the same per-provider
line comparison `explain --diff` prints for a single target across every
text/config conflict in one content scan, reporting the target, winner,
providers and keyed override lines, or stating that only comments/blank
lines/ordering differ. Binary targets are counted but left out of the entries
(the report says how many conflicts and how many carry line evidence), and
`--limit` (default 100) caps the output with an honest truncated count. The
smoke suite drives a two-mod `settings.ini` conflict through both the JSON and
text forms; on the real GTA IV stress profile the command reads 162 file
conflicts and 33 with line-level differences, resolving the
`TBoGT/common/data/handling.dat` build conflict into per-vehicle winners with
both sides' line numbers in about a second. Tests 454 unit + 33 smoke; gate
held at 400 blocking findings.

ReShade/ENB remixing can now draw from several presets in one recipe: `preset
mix-plan <base> --plan <file> --output <file> [--dry-run] [--json]` reads a
versioned selection document (`{version, picks:[{from, only?}]}`, refused like
the compose plan when newer than supported) and applies the picks in order
with the same overlay engine as `preset mix`, so each pick contributes only the
settings it names and later picks see earlier results. The report is per
source — applied count, unmatched keys, unmatched selectors per pick, plus a
total — and a dry run writes nothing; `--json` stays pure JSON. Verified on
real GTA IV ENB configs: Excellent ENB's medium settings as the base, the Low
settings preset contributing SHADOW/SSAO FilterQuality and a second ENB
contributing BloomQuality (three settings applied, unselected settings
untouched). Unit tests cover pick order and newer-version refusal, and the
smoke suite runs the plan, dry run and JSON report end to end. Tests 456 unit +
34 smoke; gate held at 400 blocking findings.

Preset selectors gained whole-section and whole-overlay forms: `--only
Section/*` matches every setting the overlay has in that section (including
keys the base lacks, so a complete quality block can move in one selector) and
`--only *` matches the entire overlay, distinct from passing no `--only`
(which takes only settings the base already has). One matcher change covers
every consumer — `preset mix`, mix-plan picks, `mix-profile`, export-patches
and diff-profile — and unmatched selectors still report. Unit test covers the
section wildcard (values replaced, new key added, other sections untouched,
`*` applying a different section too); the smoke preset test now also takes a
whole `GENERAL/*` section. Verified on the real GTA IV ENB pair: `EFFECT/*`
from the simple ENB applied its two differing switches and left base-only
EFFECT keys alone. Tests 457 unit + 34 smoke; gate held at 400 blocking
findings.

Conflict evidence reached the window: the mod-details Conflicts tab now has a
per-file **Values** button that loads the keyed lines this mod sets and the
winner overrides (winner and loser line numbers with both texts), rendered
above the conflict grid and capped at 40 lines with a pointer to `conflicts
--diff` for the rest. The load runs on request, never per frame, and stores
the result on the open details view; "Keep mine" now selects its values
through the same extracted filter (`losing_differences_for_mod`), so the
preview and the patch it can become cannot drift. The filter is unit-tested
(loser-only, case-insensitive target match, winner excluded); the window
builds and the full suite is green, though interactive rendering was not
exercised from this session. Also cleared three unused prelude re-exports so
the build is warning-free again. Tests 458 unit + 34 smoke; gate held at 400
blocking findings.

Fine-grained manual patching reached the UI: every line in the Conflicts tab's
inline preview now carries a **Take mine** button that records just that
key/value as a `set-key` profile patch, while the file-level **Keep mine**
stays for taking all of a mod's losing values at once. Both go through the
same patch-document path: the single-value document is built by a shared
helper (`single_value_patch_document`) that emits the exact portable shape the
patch parser reads, and a unit test parses it back and checks
`op`/`key`/`value`. The UI build is warning-free and the suite is green;
interactive rendering was not exercised from this session. Tests 459 unit + 34
smoke; gate held at 400 blocking findings.

Preset recipes became writable from the command that creates them: `preset mix
... --save-plan <file>` writes the applied pick (overlay path plus its `--only`
selectors) as a one-pick versioned mix plan, the same document `preset
mix-plan --plan` replays — so a hand-tuned selection is the seed for a larger
recipe instead of hand-written JSON. The document builder is unit-tested
(shapes, omitted empty `only`), the smoke preset test now saves and replays the
mix (identical output), and the real GTA IV ENB pair confirmed a saved
`EFFECT/*` mix replays byte-identically. `preset mix` also moved to a request
struct to keep its argument count within the gate's limit. Tests 460 unit + 34
smoke; gate held at 400 blocking findings.

E1 continued with a real-binary integration case for the NaturalVision-shaped
package (stress batch 23), which until now had only unit coverage: the smoke
suite imports the synthetic 6-entry package through `import`, then reads it
back with `mod info --json` and asserts the run's real findings — shape
`mixed`, zero install roots, six manual OpenIV steps, PART ONE/TWO present
without a choice group (cumulative), the UNINSTALL sibling classified as
`uninstall` (removal, not an install step), and the trash-density folders
recorded as `available_options` under `Optional Add-Ons`. No production code
changed; this pins the import pipeline and JSON surfaces to the observed
package shape. Tests 460 unit + 35 smoke; gate held at 400 blocking findings.

The DriveV-shaped package joined the real-binary fixture set: the smoke suite
imports the 7-entry synthetic package and pins what the run actually produced —
no install roots; `Install.oiv` as OpenIV and `Uninstall.oiv` as `uninstall`;
`Optional Traffic Edits/popcycle.dat` as an OpenIV step because the readme
declares `Mods/Update/update.rpf/common/data/`, with the readme file/line kept
as `readme_evidence`; the originals under `Uninstall/` as removal steps; the
`FiveM` folder as `manual placement`; and `Optional Traffic Edits` in
`available_options`. No production code changed; the import pipeline and mod
info JSON are now pinned to two real-world batch shapes. Tests 460 unit + 36
smoke; gate held at 400 blocking findings.

The SR3 loose-override shape (stress batch 7, the F45 fix) joined the
real-binary smoke set: importing the synthetic Female Nude package produces two
game-root install roots (`customization_default_items.xtbl` and
`Female Player.str2_pc`, both `direct-managed` at `.`), zero manual payloads,
and the `Pubic Hair`/`Waxed` delivery files listed as options with the
"folders ship the same file names; treated as alternatives — include one" note.
This pins the adapter-scoped loose-content rule end to end, not just in the
analysis layer. No production code changed. Tests 460 unit + 37 smoke; gate
held at 400 blocking findings.

The Fluffy Manager layout got its real-binary integration case: importing a
synthetic `PinkSherry/` archive on a GTA V root yields shape `wrapper-folder`,
one manual-placement step for the folder (no install rule matches its
`natives/` layout), and `package_metadata` carrying the `fluffy-modinfo` entry read from
`PinkSherry/modinfo.ini` — name `Pink Sherry`, version `v1.0`, screenshot
`SS.png`, with the source path recorded. This pins the E6 metadata reader and
the `mod info` surface end to end on the manager's own archive shape; DMC5
itself still waits on an adapter. No production code changed. Tests 460 unit +
38 smoke; gate held at 400 blocking findings.

Preset remixing reached the Play panel: a "Preset remix (settings from a
losing provider)" section takes the game-relative config target and the losing
mod id, shows the differing settings with both values and line numbers on
request, and lets each row be taken individually ("Take") or the whole
comma-separated selection recorded with "Mix into patches" (empty selection
means every shared differing setting). The form calls the already-tested
`diff_profile_preset`/`mix_profile_preset` paths, so no mixing rules are
duplicated; the preview is computed on request and stored, never per frame.
The window builds warning-free and the suite is green; interactive rendering
was not exercised from this session. One new gate finding (a four-statement
match arm) was fixed by extracting the loaded-diff handler, keeping the gate at
its 400 baseline. Tests 460 unit + 38 smoke.

Texture-pack curation gained exclusion: `compose --skip <pattern>` (repeatable,
same wildcard rules as `--take`) applies to every pick, and plan documents
accept a per-pick `skip` array that `--save-plan` writes and `--plan` replays,
so a remix can take an asset family and leave out normal maps, readmes or one
file. The engine filters matched targets before choosing providers, so skipped
targets are never copied and the first-pick-wins rule is unchanged. Verified on
the real SA stress profile: with `--take-family texture --skip '*_1a.txd'` the
pick fell from 1,647 to 1,643, removing exactly the four matching files and
nothing else. Unit plan round-trip covers the skip list; the compose smoke test
now takes family textures minus one target. Tests 460 unit + 38 smoke; gate
held at 400 blocking findings.

The asset picker gained multi-selection: in the mod-details Roots tab, each
content target now has a checkbox (kept per mod in egui memory, so switching
tabs does not lose the pick) alongside the single "copy take" button, and a
"Copy compose command (N)" button assembles one shell-ready command with every
selected `--take`, `--from <id>` and `--profile <name>`. The command text comes
from a shared `compose_command_line` builder that quotes arguments containing
spaces (real mod folders do), pinned by a unit test; the window builds
warning-free and the suite is green. Interactive rendering was not exercised
from this session. No new gate findings; tests 461 unit + 38 smoke.

The UI compose picker learned exclusion: a "skip patterns (comma-separated)"
field sits above the target list (kept per mod in egui memory like the
selection), and "Copy compose command" appends one `--skip` per pattern, quoted
by the shared builder. The builder now takes the skip list, and its unit test
covers both the no-skip and skip forms, so a remix assembled in the window can
exclude normal maps or readmes exactly as the CLI does. The window builds
warning-free and the suite is green; interactive rendering was not exercised
from this session. Tests 461 unit + 38 smoke; no new gate findings.

A real-data false positive surfaced while inspecting SR2 batch 6 for a smoke
fixture: analyzing the actual Gentlemen of the Row Super Mod folder reported
`component_paths: CLEO` even though the package has no CLEO content — the
component rule's `contains: cleo` token matched inside
`CustVehicleOther.xtbl` ("vehi-cleo-ther"). Component `contains` matching now
requires a token boundary (start of path or after a non-alphanumeric
separator), fixed at the generic classification layer so every adapter
benefits. Verified both ways: the SR2 package reports no components now, and
the real SA Urbanize source still reports CLEO, ASI, IMG/DFF/TXD replacement
and ModLoader runtime. Recorded as F62; unit test covers the embedded-word and
real-path cases. Tests 462 unit + 38 smoke; gate held at 400 blocking findings.

The SR2 safety-net shape (batch 6, F14) joined the real-binary smoke set: the
synthetic `videos/`-only no-intro package imports with zero install roots and
exactly one manual payload (`videos`, tool `manual placement`), and the readme
phrase "Copy them over your install" is recorded as a low-confidence
instruction rather than a root — the behaviour that keeps an unrecognised
payload visible instead of silently importing an empty mod. (The larger
Gentlemen of the Row recreation was dropped as a fixture: its accepted readme
root depends on details of the real archive that a synthetic copy did not
reproduce, and pinning an invented variant would mislead.) No production code
changed. Tests 462 unit + 39 smoke; gate held at 400 blocking findings.

A post-fix health audit re-ran the workbench against every real stress install:
doctor stays 0 errors / 0 warnings on SA, GTA IV, SR2 and SR3 (GTA V keeps its
two known install warnings); conflicts are SA 1 (one with line evidence), GTA
IV 162 (33 with line-level differences), GTA V 0, SR2 3, SR3 0; `assets
--family texture` is still 1,647 on SA and 0 on GTA V. The F62 boundary fix was
re-verified both ways on real packages, and the `compose --skip` exclusion
count holds (1,647 → 1,643). No defect surfaced, so this tick recorded rather
than changed code: the health audit section gained the dated re-audit, and
`expanded-scope.md` gained the E1 fixture inventory (observed package →
analysis/smoke test) with two visible gaps (encrypted `sa_mixsets` fixture, F61
multi-version collision fixture). Tests unchanged at 462 unit + 39 smoke; gate
held at 400 blocking findings.

External-tool collisions reached the machine-readable surface: `conflicts
--json` now emits one document with the profile, copied-file `conflicts` and
`manual_step_collisions`, so a tool sees the F61 case (two mods naming the same
external-tool step) without scraping text. The collector gained its first
tests: unit cases for case/backslash normalization and for the deliberate
exclusions (uninstall and game-save steps never collide), plus a smoke test
with two mods sharing an `update/update.rpf` step. Verified on the real GTA IV
profile: 162 file conflicts and the five FusionFix `.img`/`vulkan.dll` step
collisions with all three provider versions listed. The E1 fixture inventory
now maps the F61 shape to these tests and the gap note no longer lists it.
Tests 464 unit + 40 smoke; gate held at 400 blocking findings.

OpenIV packages became readable: `oiv inspect <package.oiv> [--json]` parses
`assembly.xml` through the existing archive reader (native zip, 7-Zip fallback
or a folder) and reports the package name, version, author and every
`<archive path>`/`<add source>destination</add>` pair as an install target,
with backslashes normalized and CDATA/comments skipped by a small
dependency-free scanner. The `oiv` command now dispatches `inspect` and
`export` separately. Verified on the real GTA V libraries: Realistic Euphoria
Reactions reports its 4 targets (`update/update.rpf` + `common.rpf`) and
Sparky's Traffic Overhaul its 118 targets; a zip without `assembly.xml` is
refused with a clear message. Unit tests cover the manifest parse (metadata,
two archives, self-closing `<add>`), and the smoke suite runs inspect in both
text and JSON forms plus the refusal. This is the groundwork for cross-package
`.oiv` conflict reporting. Tests 466 unit + 41 smoke; gate held at 400 blocking
findings.

OpenIV target conflicts became visible (F63): `conflicts` now reads every
enabled `.oiv` payload's manifest from the mod's library source and reports
each `archive::destination` written by more than one mod, alongside the
existing same-package-path collisions, in both text (first 25 with a pointer to
`--json`) and JSON (`manual_step_targets`, `unreadable_manual_steps`). Removal
and save steps stay excluded; manifests that cannot be read are named instead
of silently skipped. Verified on the real GTA V stress profile: 122 shared
targets in ~1.2 s — Realistic Euphoria Reactions vs E.R.O on
`physicstasks.ymt`/`behaviours.xml`, the traffic overhaul vs DriveV on
`vehiclemodelsets.meta`, and three weapon mods on `weapons.meta` — all
previously invisible because the file-level conflict count was zero. Unit test
covers case-insensitive dedupe and per-mod uniqueness; the smoke suite drives
two differently-named packages into one shared target and asserts the text and
JSON forms. Tests 467 unit + 42 smoke; gate held at 400 blocking findings.

Shared OpenIV targets reached the pre-run gate: preflight now warns with the
count of external-tool targets written by more than one mod plus three
examples, and warns separately when any manifest could not be read (so silence
never looks like agreement). Verified on the real GTA V stress profile:
blockers 0 with `--force`, and the warning names the 122 shared targets —
Realistic Euphoria Reactions vs E.R.O, the traffic overhaul vs DriveV, and
three weapon mods — in the same ~1.3 s preflight. The smoke test now runs
preflight on the two-package fixture and asserts the warning; suite green and
gate at its 400 baseline. Tests 467 unit + 42 smoke.

`mod info` now shows what a manual OpenIV step actually writes: each `.oiv`
payload's declared targets appear under the step in the text form (capped at 8
with a count) and in full in `--json` (`step_targets`, plus
`unreadable_manual_steps` when a manifest cannot be read); the bulk `mod list`
does not pay the manifest cost. Two accuracy fixes came with it: payloads
whose path names an uninstaller are excluded from both shared-target and
same-path checks even when a stale import tagged them `OpenIV` (several real
GTA V mods shipped `Uninstaller.oiv` that way), taking the real profile from
122 to 120 shared targets without losing the genuine ones; and a gate-flagged
compound condition was turned into an `is_openiv_manual_step` predicate, with
the mod-info target printing extracted from the payload loop to keep nesting
within limits. Verified on the real GTA V library: Realistic Euphoria
Reactions shows its 4 declared writes under the installer and Sparky's traffic
overhaul its 118, both in text and JSON. Tests 468 unit + 42 smoke; gate held
at 400 blocking findings.

The mod-details Steps tab can now explain manual-step overlap in place: a
**Shared targets** button runs the profile-wide manifest scan on request (never
per frame), keeps the shared targets that involve the open mod, and lists each
`archive::destination` with the other mods that write it — the GTA V case where
the file-conflict list is empty but OpenIV steps collide. The action reuses
`collect_manual_step_targets`, so the window and `conflicts` agree by
construction; one new gate finding (a four-statement match arm) was fixed by
extracting the loaded-report handler, keeping the gate at its 400 baseline. The
window builds warning-free and the suite is green; interactive rendering was
not exercised from this session. Tests 468 unit + 42 smoke.

Shared external-tool targets gained a recorded decision: `step-choice
<profile> <archive::destination> <mod-id>` validates that the target is shared
and the mod is one of its providers, then stores the choice in the profile's
`step_choices` extra map; `step-unchoice` clears it and removes the field
entirely when the last decision goes, so an unannotated profile round-trips
byte-identically. `conflicts` marks the chosen provider and counts undecided
targets in its header; preflight warns only about targets with no choice and
points at `step-choice`; the Steps tab shows the decision. The manager still
never applies external steps — the map is the user's recorded intent, the
manual-step analogue of `winners`. Verified on the real GTA V profile: choosing
a provider for `update.rpf::common/data/ai/weapons.meta` made the text report
show `(apply: …)` and preflight drop to 119 undecided, and the profile was
byte-identical after the choice was cleared (checked against a backup).
Unit test covers case-insensitive choice attachment; the smoke fixture sets,
shows, validates (a non-provider is refused), and clears the choice. State
schema documents the field. Tests 469 unit + 42 smoke; gate held at 400
blocking findings.

Recorded external-step decisions gained a staleness check: `doctor` compares
the active profile's `step_choices` with the current shared-target report and
warns for any decision whose target is no longer shared or whose mod no longer
writes it, naming `step-choice`/`step-unchoice` as the fix — previously such an
entry silently looked like a resolved conflict. The check sits beside the
`winners` check in every adapter's doctor path. Verified on the real GTA V
profile: injecting a decision for `update/update.rpf::gone.meta` produced the
expected warning, and the profile was restored from a byte-identical backup.
Unit test covers the stale-entry case; the smoke fixture injects one and reads
it back through the doctor JSON. Tests 470 unit + 42 smoke; gate held at 400
blocking findings.

The shared-target list in the mod-details Steps tab is now interactive: each
game file written by more than one mod lists an "apply <mod>" button per
provider (the recorded provider marked with a check), plus a clear button when
a decision exists. Choosing calls the same validated `set_step_choice` path as
the CLI and reloads the list so the decision shows immediately; clearing calls
`clear_step_choice`. Two gate findings from the first draft (a four-deep
nesting and a compound condition chaining UI calls) were fixed by extracting
the per-row provider buttons into `mod_details_step_choice_row`, keeping the
gate at its 400 baseline. The window builds warning-free and the suite is
green; interactive rendering was not exercised from this session. Tests 470
unit + 42 smoke.

The owner added a standing architectural rule — "make full use of strategy
pattern here, especially when injecting game specific logic" — and this tick
applied it to payload placement: `target_root` is now a `GameAdapterId` method
in `game.rs` (SA ModLoader/CLEO layout, GTA IV `plugins/`+`scripts/`, GTA V
game root+`scripts/`, Saints Row game root), with the per-adapter helpers moved
beside it; the planner's `target_root_for` is a one-line delegation to the
detected adapter, keeping undetected roots on the historical SA placement. A
unit test pins one placement per adapter, the planner's existing placement
tests still pass through the strategy, and real plans are unchanged: SA 93
roots / 4,135 files / 0 missing and GTA IV 79 / 763 / 0, exactly the health
audit numbers. The rule is recorded in `expanded-scope.md` as the layer test for
future game-specific work. Tests 471 unit + 42 smoke; gate held at 400 blocking
findings.

The strategy rule reached overlay recognition: `GameAdapterId::overlay_target`
now owns the per-game question "does this source already carry a tree the
install uses, and where does it land" — GTA IV's `update/`/`common/`/`plugins/`
folders with `GTAIV`/`IV`/`EFLC` container aliases, GTA V's overlay folders
with root aliases, Saints Row's `Mods/`/`packfiles/`/`cache/` — with the
adapter helpers moved beside the method in `game.rs`; the planner's
`adapter_overlay_target` is a one-line delegation. The planner's eight GTA IV
overlay tests now call the strategy directly, a new unit test pins GTA V, SR
and SA behaviour, and the real plans are unchanged (SA 93 roots / 4,135 files,
GTA IV 79 / 763, zero missing). Tests 472 unit + 42 smoke; gate held at 400
blocking findings.

Another game-specific rule moved behind the adapter: `detect`'s "a top-level
`Data/` folder is tool data for GTA IV/V, but game-tree vocabulary for SA and
Saints Row" now asks `GameAdapterId::game_directories_only_below_root` instead
of matching ids in two places; nested segments still count for every adapter,
so behaviour is unchanged (the existing detection test that pins IV's
`Data/bin/...` tool-data case and the SA/None case still passes). A unit test
pins the strategy for all five adapters. Tests 473 unit + 42 smoke; gate held
at 400 blocking findings.

Save handling moved behind the adapter strategy: `save_locations` returns the
Documents-relative folders (including GTA IV's `EFLC` sibling), the Steam cloud
app id (SR3 `55230`, Remastered `978300`) and SR2's LOCALAPPDATA folder;
`save_scan_kind` returns the scanner (Rockstar `sgta4`/`sgta5`, SR2, SR3,
generic); `save_folder_prefers_eflc` owns the standalone-Episodes preference.
`workspace/saves.rs` now performs only environment probing and traversal over
that data, with undetected installs falling back to the SA strategy. Verified
on every real install: `saves discover` still finds SA (GTASAsf2), GTA IV
(SGTA40x), GTA V (SGTA50), and SR2's LOCALAPPDATA `THQ\Saints Row 2` saves;
SR3 reports its usual "not launched yet" because no Steam cloud folder exists,
unchanged from before. Tests 474 unit + 42 smoke; gate held at 400 blocking
findings.

Unknown-folder placement joined the adapter strategy: `unknown_folder_target`
returns the game-root-joined name for GTA IV/V (which have no ModLoader, so a
folder the manager cannot route keeps its own name — `menyooStuff/` for Menyoo)
and `None` for SA/Saints Row; the planner now computes only whether the source
is a file and delegates. A unit test pins the keep/flatten/file/dot cases, and
the real plans are unchanged (SA 93 roots / 4,135 files, GTA IV 79 / 763, zero
missing). Tests 475 unit + 42 smoke; gate held at 400 blocking findings.

Catalog and loader policy moved behind the adapter: `uses_sa_compatibility_catalog`
gates the SA-runtime compatibility rules (only SA profiles are checked; a
detected non-SA install skips them exactly as before) and
`mod_folder_requires_patcher` says SR2's `Mods/` needs the Juiced patch, so
`compat` asks the adapter instead of matching ids. A unit test pins both
predicates. Real check: the SR2 stress profile still reports its three usual
warnings and no Juiced warning because the patch is installed
(`Juiced/`, `JuicedSteamXDel.bat` present), which is the correct branch; the
missing-patcher branch is unchanged code behind the predicate. Tests 476 unit +
42 smoke; gate held at 400 blocking findings.

Adoption became the largest strategy migration yet: `adopt_style` selects the
collector (loose IV/V folder trees, Saints Row's `Mods/` scan, SA's ModLoader
scan), `adopt_bootstrap_items` owns the per-game runtime file tables (IV/V
executables, loaders and DXVK/FusionFix; SR2 exe/Juiced; SR3/SRTTR), 
`adopt_uses_identity_roots` decides identity vs ModLoader-shaped packages, and
`is_runtime_patch_folder` recognises SR2's Juiced core (doctor now asks the
adapter for that count). `adopt.rs` no longer contains a single direct
`GameAdapterId` match. Verified read-only on every real install: GTA V reports
its adapter and two bootstrap items, IV one loose candidate and eight bootstrap
items, SR2 thirteen bootstrap items from its `Mods/` layout, SR3 two, and SA's
ModLoader path still reports 32 candidates and eight bootstrap items. A unit
test pins the strategies. Tests 477 unit + 42 smoke; gate held at 400 blocking
findings.

Save-snapshot policy moved behind the adapter: `SaveSnapshotKind` +
`GameAdapterId::save_snapshot_kind` classify which files a snapshot keeps —
SR2 `.bbsave` saves plus `profile.dat`/`settings.dat`, SR3/Remastered
`.sr3s_pc`/`.sr3s`, Rockstar `Profiles/<id>` trees plus `controlmap.dat`, or
the generic save-slot rule — and `saves.rs` matches on the kind while keeping
traversal and the per-kind filters local. `saves.rs` now holds only the
documented SA fallback outside its tests. A unit test extends the save-strategy
case with all six adapters; suite green and gate at its 400 baseline. Tests 477
unit + 42 smoke.

Bootstrap verification joined the adapter strategy: `bootstrap_kind` selects
the runtime collector (GTA IV, GTA V, Saints Row, SA default), and the Saints
Row collector now reads `runtime_executable` and `runtime_checks` as data
(Juiced, Mods, d3d9, unpatched backup, xdelta; `packfiles/pc`; `cache/`,
videos, `steam_api64.dll`), with `large_address_aware_executables`, id/label and
missing detail also adapter data — `bootstrap.rs` keeps only filesystem
probing. Verified on real installs: `bootstrap verify` reports SR2's seven
checks (`exe`, Juiced, Mods, d3d9, backup, xdelta, LAA), SR3's four (`exe`,
packfiles, two LAA ids), SA's fifteen and IV's twelve unchanged. Unit test pins
the strategies. Tests 478 unit + 42 smoke; gate held at 400 blocking findings.

Runtime-log knowledge moved behind the adapter: `runtime_log_files` returns
the log paths and tail-line counts for a failed run — IV's `ScriptHook.log`/
`ScriptHookDotNet.log`/`asiloader.log`, V's `ScriptHookV.log`/
`ScriptHookVDotNet.log`, and SA's `modloader/modloader.log` + `cleo.log` as the
Saints Row fallback. The doctor's last-run tails, the IV and V script-hook
finding collectors now read that strategy instead of five duplicated lists.
Verified on real installs: `last-run` on SA prints the ModLoader/CLEO tails and
on GTA IV the three ScriptHook/asiloader tails, and doctor summaries are
unchanged. A unit test pins the lists. Tests 479 unit + 42 smoke; gate held at
400 blocking findings.

The accumulated adapter strategies now live in their own module,
`crates/sa-mod-manager-engine/src/game_strategies.rs` (placement, overlay recognition, unknown-folder
placement, save locations/scans/snapshots), split out of `game.rs` when the
migrations pushed it past the 1500-line gate trigger. `game.rs` re-exports the
three save strategy types so existing `crate::game::…` paths and the game
tests' `super::*` keep working; the new module imports its names explicitly
rather than by wildcard. Mechanical split: suite green (479 unit + 42 smoke),
gate back at its 400 baseline, and real behaviour unchanged — GTA V preflight
still reports 26 warnings / 9 overrides and adopt still reports two bootstrap
items.

Two more adapter strategies landed alongside the module split:
`content_hazard_kind` selects the preflight hazard checks (SA catalog, GTA IV
hazards, GTA V hazards, Saints Row hazards) so `preflight` dispatches through
one table instead of four adapter-id conditions, and
`dlc_pack_registration_reason` moved GTA V's add-on `dlc.rpf` guidance into the
adapter (returning `None` for other games), so `manual_payloads` asks instead
of matching GTA V. Verified on real installs: preflight reports SA 8
blockers/12 warnings, GTA IV 21/30, GTA V 9/26 and SR2 3/3, exactly the
recorded audit numbers, and the GTA V add-on reason tests still pass. Tests 479
unit + 42 smoke; gate held at 400 blocking findings.

The last direct adapter-id matches in policy code moved behind strategies:
`has_scripts_folder` (GTA IV/V scripts/ trees), `mods_folder_is_mod_root`
(Saints Row `Mods/<mod>`), `supports_add_on_delivery` (GTA V add-on vehicles)
and `has_sa_runtime_mechanics` (SA's ModLoader/CLEO/catalog runtime) now drive
`analyze`, preflight, run priorities, the load-order catalog gate and the CLI's
SA-only fix messages. Two identifiers were also renamed off the gate's
abbreviation list (`supports_add_on_delivery`, `add_on_pack_registration_reason`),
which took the gate one finding below its 400 baseline (399). Verified: plans
are unchanged (SA 93 roots / 4,135 files, GTA IV 79 / 763, zero missing) and
the suite is green. Tests 480 unit + 42 smoke.

MO2/Bethesda list import gained activation, not just order:
`--apply-activation` applies the list's `+`/`-` markers (and Bethesda's `*`)
to matching profile entries before ordering the enabled set, and the report
carries `activated`/`deactivated` counts (text and `--json`). Without the flag
the import keeps its reorder-only behaviour. The parser now returns
name+marker entries (separator `*` lines skipped, disabled `-` lines recorded
rather than dropped), and a new unit test plus a smoke test drive an MO2 list
that disables one mod and keeps the other; suite green and the gate sits at
399 (one below baseline after the earlier identifier renames). Tests 481 unit +
43 smoke.

The strategy discipline is now enforced by a test: `strategy_boundary_tests`
uses `include_str!` to read the eight policy modules that must never match game
ids again (`workspace/compat`, `preflight`, `adopt`, `bootstrap`, `load_order`,
`parsing/detect`, `planning/run_parts/part_01`, `cli_parts/part_04`) and fails
with the offending file and line if any mentions `GameAdapterId::`. Adapter-
scoped modules (per-game doctor collectors, UI wording, tests) are explicitly
exempt. Mutation-proved: inserting a real id match into `preflight.rs` made the
test fail with exactly that line, and the file was restored byte-identically.
Tests 482 unit + 43 smoke; gate at 399 (one below baseline).

The UI joined the strategy boundary: the game panel's per-game placement
guidance is now `GameAdapterId::placement_rules`, the OpenIV scaffold panel is
gated by `uses_openiv_scaffold`, and the SA-only panels/actions (Game Setup
summary, ModLoader tab, dependency catalog, doctor fixes) ask
`has_sa_runtime_mechanics`. The guard test now reads twelve modules, adding
`ui/views_parts/part_02.rs`, `part_11_health.rs`, `part_13_game.rs` and
`ui/actions_parts/part_05.rs`; all four contain zero direct game-id matches.
Window builds warning-free; suite 482 unit + 43 smoke green; gate at 399.

Post-refactor live check on the real SA install: created a scratch profile,
dev-linked a one-file working folder at `modloader/RefactorProbe`, ran
`prepare-run` (the file materialized at the strategy-computed target and saves
were snapshotted), then `cleanup-run` restored the folder and pruned the backup
set — the placement strategy and journal path work on real data after the
migration sweep. The scratch profile, mod config, local package, probe trash
batch and source folder were then removed; `doctor` reads 0 errors / 0 warnings
and the active profile is back to `stress-test`. No code change: this tick
recorded the verification and wrote the E7 "adding a game is a strategy
implementation" checklist (methods, detector, and the real-package
analysis+smoke evidence pattern) into `expanded-scope.md`.

A consolidated post-sweep health audit confirms no regressions: doctor is 0/0
on SA, GTA IV, SR2 and SR3 (GTA V keeps its two known install warnings);
`plan-run stress-test` is zero-missing on all five installs with exactly the
recorded root/file counts (SA 93/4,135, GTA IV 79/763, GTA V 18/78, SR2
2/334, SR3 6/6); conflicts are SA 1, GTA IV 162 + 5 step-path collisions,
GTA V 0 files + 120 shared step targets, SR2 3, SR3 0. Recorded in
`stress-test.md` as the 2026-12-02 health block. No code change.

Asset visibility completed for archive content: `assets --external [--json]`
lists every game file external-tool steps declare they write (not only those
shared by several mods), using the same manifest reader as conflicts and
`mod info`. Loose OpenIV adds (files written outside an archive, e.g.
`QuantV.asi`) are now labelled by their bare destination instead of an empty
`::` prefix, via a shared `oiv_target_label` used by conflicts and `mod info`.
Verified on the real GTA V profile: 630 declared targets across 48 packages with
zero unreadable manifests, while the shared-target count stays 120. Unit tests
cover loose adds and both label forms; the smoke fixture gained a fourth mod with
a single-provider target and asserts the inventory lists it. Tests 483 unit +
43 smoke; gate at 399.

The Steps tab now shows a mod's complete external write list rather than only
its shared targets: the **External-tool writes** button loads the profile's
inventory (single-provider targets included), annotates each row with the other
mods writing it when there are any, and keeps the per-provider `step-choice`
buttons and clear action. This reuses `collect_manual_step_inventory`, so the
window, `assets --external`, `mod info` and `conflicts` all report the same
targets and labels (including bare loose adds such as `QuantV.asi`). Window
builds warning-free; suite 483 unit + 43 smoke green; gate at 399.

Single-provider rows in the Steps tab's external-write list are now
information-only: the provider/choice buttons appear only when several mods
write the same game file, so the full inventory can list a mod's exclusive
targets without offering a `step-choice` that the CLI would reject. The guard
lives inside `mod_details_step_choice_row`, keeping the tab's rendering within
the gate's nesting limit (one new nesting finding was fixed this way; gate back
to 399). Window builds warning-free; suite 483 unit + 43 smoke green.

The new window code was exercised live for the first time: with the UI
preferences backed up, the app was launched against the real SA install and
each of the Game, Play (Run), Content and Health tabs was left rendering for six
seconds; all four stayed alive with empty stderr, so the strategy-driven game
panel, the preset remix/patch-editor panels and the content/health views render
without a frame-time panic. The probe restored the original preferences
(`tab: import`, untouched game root), killed every child process and removed
its stderr/stdout files. No code change; recorded here because earlier ticks
could only verify these panels at build and data-path level.

`explain` now closes the loop for external-tool conflicts: when no content
target matches, it resolves the query against the profile's external inventory
(label, destination path or bare file name) and reports `external_matches` —
each target with its providers and any recorded `step-choice` — in both text
and JSON. Matching prefers a whole label/destination, so a file name finds every
archive variant. Verified on the real GTA V profile: `explain physicstasks.ymt`
lists both `update/update.rpf::x64/.../physicstasks.ymt` (RER + E.R.O) and
`x64a.rpf::...` (E.R.O). The smoke fixture asserts the fallback for a shared and
a single-provider target. Tests 483 unit + 43 smoke; gate at 399.

The E1 fixture inventory's last open gap closed: a committed AES-256 zip
(`tests/fixtures/encrypted-package.zip`, 207 bytes, one `probe.asi`) drives a
smoke test that first imports it without a password and asserts the error names
`--password-file`/`--password-env`, then imports it with `--password-file` and
asserts the mod is listed. The fixture was created with the local 7-Zip and the
test relies on 7-Zip for extraction (the manager already requires it for
`.7z`/`.rar` packages); the smoke suite's first run also caught that a
documentation-only payload is refused after a correct password, which is the
existing "no installable content" rule working as intended. Tests 483 unit +
44 smoke; gate at 399.

The command surface now has a help-coverage guard: a unit test reads the
dispatcher (`cli_parts/part_01.rs`) and the usage text (`part_03.rs`) at compile
time and fails if any top-level command the dispatcher accepts has no help
line. The audit it encodes found one gap, the `save-history` alias (which
defaults to the saves history view), and that line was added. Mutation-proved:
removing the new line made the test fail naming `save-history`, and the file
was restored byte-identically. Tests 484 unit + 44 smoke; gate at 399.

The README caught up with the workbench: a new section documents line-level
conflicts, ReShade/ENB preset inspect/diff/mix/mix-plan and profile-level
mix/diff, asset composition with families/skips/plans, `assets --external`,
MO2/Bethesda/LOOT interop with activation, Fluffy `foreign` readers and
`import-batch`, `oiv inspect`/`oiv export` with `step-choice`, and the
`dev-link` development loop — plus the adapter-strategy boundary rule. The
stale "Next Implementation Steps" foundation list was replaced with the real
remaining work (E7 after the owner's phase declaration, environmental feedback,
and the owner-gated stress cleanup). No code change.

Preset work gained its discovery list: `configs [profile] [--match <pattern>]
[--from <mod-id>] [--json]` lists the profile's key=value configs (`.ini`,
`.cfg`, `.conf` whose winning file parses to settings) with providers and
setting counts, so ReShade/ENB remixing starts from what the profile actually
deploys instead of hand-known paths. Verified on real profiles: SA 122 configs
(Urbanize 12 settings, RagDoll 22, …), GTA IV 3 (FusionFix `.ini` with 78
settings from two providers; ZolikaPatch with 2,146), GTA V 13. The smoke
fixture checks counts, provider lists, the omitted readme and `--from`
filtering. The README workbench section lists it. Tests 484 unit + 45 smoke;
gate at 399.

The Play panel's preset remix form can now discover its inputs: a **Find
configs** button loads the profile's key=value config inventory (the `configs`
command's data) and lists each target with its providers and setting count;
a "use" button fills the target field, so remixing starts from what the profile
deploys instead of a hand-typed path. The data path is the smoke-tested
`list_profile_configs` (real SA profile: 122 configs; GTA IV: FusionFix `.ini`
from two providers, ZolikaPatch with 2,146 settings; GTA V: 13). Live-rendered
the Play tab for six seconds with empty stderr; preferences restored and probe
files removed. Window builds warning-free; suite 484 unit + 45 smoke; gate 399.

The CLI's oversized handler file was split rather than baselined:
`cli_parts/part_04.rs` (3,770 lines) became three include!-ed parts at handler
boundaries — part_04 keeps doctor/report/compat/conflicts/load-order/explain/
oiv/preflight/saves-through-gc (1,405 lines), part_05 keeps garbage collection
through saves (1,383), part_06 keeps preset/compose/foreign/assets/configs/
dev-link (1,139). The lone `handle_gc_command` was renamed
`handle_garbage_collection_command` (dispatch string unchanged) to clear an
abbreviation finding, so the gate stays at 399 even though the two new include
parts each add the known orphan-module finding. CLI checked after the move:
`gc --dry-run`, `configs` (122 on the real SA profile) and `help` all behave.
Tests 484 unit + 45 smoke.

`workspace/saves.rs` was split the structural way rather than baselined: the
save→run provenance/reconstruction cluster (profile-for-save, reconstruct,
snapshot listing, restore, record, and their helpers) moved to a real sibling
module, `workspace/saves_reconstruction.rs` (436 lines), while the policy,
discovery, scanning and snapshot-writing half stays in `saves.rs` (1,344
lines). The moved code names its imports explicitly (no wildcard) and the two
helpers the first half still uses (`append_jsonl`, `provenance_path`) are
`pub(crate)`; the tests stay in `saves.rs` with an explicit import of the moved
functions. This removes the 1500-line finding for saves and, with the explicit
imports, takes the gate to 398. Verified: `saves discover`, `saves history`,
`profile-for-save` and `saves snapshot` behave; the probe snapshot and a
leftover refactor-probe snapshot were removed afterwards, leaving the owner's
`save-save-july-2026` and older check snapshots untouched. Tests 484 unit + 45
smoke.

`assets --external` accepts the same `--match` and `--from` filters as the
content inventory, so the 630-target external list can be narrowed to one mod or
a name pattern. Verified on the real GTA V profile: `--from
23a564-rer_1.2` lists exactly its four declared targets (two `common.rpf`
files, ped bounds/health, and `physicstasks.ymt`), and `--match "*.ymt"` lists
four targets. The smoke fixture asserts both filters. Tests 484 unit + 45
smoke; gate at 398.

Fluffy integration gained its write path: `foreign apply <installed.ini>
--profile <name> [--apply] [--json]` enables the profile's mods the foreign
manager records as installed, matching names like every other rule token
(id/display name/metadata) and reporting unmatched names; it is a preview
without `--apply` and writes enabled flags only when something would change.
The smoke fixture drives a profile with one disabled mod and one already
enabled: preview reports one activation without writing, `--apply` enables it,
and an unknown installed name is reported unmatched. On the real DMC5
`installed.ini` against the GTA V profile the preview matches nothing and
changes nothing (six names unmatched), which is the intended safe behaviour when
the foreign state belongs to another game. The dispatch arm's body was extracted
into `foreign_apply_command` to keep the match a table (gate back to 398).
Tests 484 unit + 46 smoke.

Stale external-step decisions now reach the pre-run gate too: preflight warns
with the count and two examples when recorded `step_choices` no longer match
profile content, naming `step-choice`/`step-unchoice` as the fix (doctor already
reported each one). Verified on the real GTA V profile by injecting a decision
for `update/update.rpf::gone.meta`, seeing the warning, and restoring the
profile byte-identically; the smoke fixture asserts the preflight warning after
the doctor finding. Tests 484 unit + 46 smoke; gate at 398.

`preset mix-profile` now defaults `--from` to the nearest losing provider,
mirroring `diff-profile`, so remixing a deployed config starts from the mod it
would otherwise be compared against; naming `--from` still overrides, and a
single-provider target still refuses with a clear message. Verified on the real
SA profile: `mix-profile stress-test --target alsoft.ini --only eax/enable
--dry-run` reports winner `nextgen…`, overlay `earshotmod`, one operation, no
write. The smoke fixture asserts the default overlay and dry-run applied=false
before the explicit `--from` run. Tests 484 unit + 46 smoke; gate at 398.

Clippy became meaningful for this repo. First attempt at `cargo clippy --fix`
showed why nobody could use it: 1,498 of ~1,625 warnings were
`needless_return`, which directly contradicts the house `explicit-return` gate
rule, and the auto-fix rewrote 149 files and spiked the gate to 1,928 blocking
findings — reverted immediately with `git checkout -- .`. The fix: a
`[lints.clippy]` section in `Cargo.toml` documents that `needless_return`,
`collapsible_if` and `collapsible_else_if` stay off because the gate requires
explicit returns, Allman braces and guard-clause nesting; with those three
allowed, the machine-applicable fixes applied to 23 files (field shorthand,
`contains` over `iter().any`, borrow simplifications, test modules moved to
file ends) and the warning count fell from ~1,625 to 22, with `cargo build`
warning-free, the suite green (484 unit + 46 smoke) and the gate unchanged at
398.

The last 22 clippy warnings are gone by hand rather than by suppression. The
remaining classes were real: c-string literals in `game_launch.rs`
(`c"kernel32.dll"` instead of byte-slicing), `.get(k).is_none()` in tests
replaced with `!contains_key(k)`, struct-literal construction in place of
`Default`-then-assign, `filter_map`→`map` where the iterator yielded `(bool,
path)` pairs, `std::slice::from_ref` for a one-element slice, `contains` over
`iter().any`, and guard-clause rewrites in `settings_parts/part_02.rs` and
`workspace/doctor.rs`. `wrong_self_convention` was allowed as house style
(copy enums and small test states read better consumed by value). The
`usage_coverage_tests` module (every dispatched command must have a usage
line) moved from the end of `part_01.rs` to the end of `part_06.rs`, the
last-included CLI chunk, so it adds no orphan-module finding. Result:
`cargo build` and `cargo clippy --all-targets` at zero warnings, 484 unit +
46 smoke green, gate back to 398 blocking. Baseline is now zero clippy
warnings, so any new one is a regression rather than noise.

Conflict review now separates "two mods ship the same file" from "two mods
ship different content". On the real GTA IV stress profile the per-profile
diff reported 33 line-level conflicts; hashing the provider sources showed
many were byte-identical copies, yet the report counted them as differences
and printed "(no setting lines differ; comments, blank lines or ordering
only)" for files that were exactly equal. `provider_differences` now
classifies a provider whose text equals the winner's as `identical` rather
than `text` (no line work is produced, so "Keep mine"/"Take mine" already
no-op there), and `ConflictDifferenceReport` gains an `identical` total for
targets where every losing provider is identical. The printed summary reads
"162 file conflict(s); 19 with line-level differences; 14 byte-identical
(providers ship the same file)". Classification is per provider, so a target
with one identical copy and one changed copy still shows its real lines (the
GTA IV `update/pc/data/timecyc.dat` case: two FusionFix flavors differ, one
other copy is identical). Verified live on the real profile (19/14 split after
the change, 33 before), a new smoke test proves conflicts/diff/identical
counts and the printed summary on an identical-copy fixture, and unit tests
cover the identical classification, the `all_copies_are_identical` guard
(a lone reference is not a conflict), and the changed-copy negative. Tests
486 unit + 47 smoke; clippy 0 warnings; gate 398.

OpenIV packages now read back exactly what they declare. The `.oiv` reader
did not decode XML entities, so an assembly that escaped a real file name
(`Drum &amp; Bass/hit.wav`, which our own `oiv export` writes via
`xml_escape`) was reported with the literal `&amp;`, drifting from the file
the game would receive and from collision matching against other packages.
`xml_unescape` now decodes the five predefined entities in attribute values
and element text (one level only, so `&amp;amp;` stays a literal sequence),
applied at the two extraction points every target, destination and metadata
field flows through. A round-trip unit test exports a package containing
`models/car&co.wdr` and reads it back through `inspect_oiv_package`,
asserting the unescaped source and destination; a parser test covers an
escaped source/destination and metadata name; the `oiv inspect` smoke fixture
gained an escaped `sounds/Drum & Bass/hit.wav` add and asserts the CLI JSON
returns it decoded. Live-verified the export→inspect loop on the real GTA IV
stress profile (`responsive_plus_gta_iv` → 12 targets read back), probe output
removed. This is the in-process half of "validate an oiv export package";
applying one in OpenIV on a copied `update.rpf` still needs the owner.
Tests 488 unit + 47 smoke; clippy 0 warnings; gate 398.

Byte-identical detection now covers binary files too. The text-only pass left
the largest share of GTA IV's 162 conflicts unclassified: a script rebuilt
each provider's source path from its `mod.json` roots and hashed every pair,
finding 34 conflict targets where all providers ship exactly the same bytes
(shaders `.fxc`/`.sps`/`.dcl`, language `.gxt` files, `playerped.rpf`, …).
`provider_differences` now classifies a non-text provider as `identical` when
size and content match the winner (`files_are_identical`, bounded to 32 MiB so
a review never streams gigabytes of archive; larger pairs stay `binary`, and
identity is only claimed when proven). `collect_conflict_differences` no longer
skips non-text targets, so those groups count toward the `identical` total
while still staying out of the line-level `entries`. Verified live on the real
profile: 162 conflicts, **19** with line-level differences, **34**
byte-identical — exactly the independent hash measurement — in 1.5s; a
different-bytes binary target stays `binary`. Unit test covers identical and
differing same-size binaries; the identical-copies smoke fixture gained an
identical `model.wdr` and a differing `other.wdr` and asserts 3 conflicts /
2 identical / 0 with differences. Tests 489 unit + 47 smoke; clippy 0
warnings; gate 398.

Readme ordering is two-directional now. The readme reader understood only
"load after"/"priority after"; real readmes also state the inverse ("load
before X"), which previously fell through as no ordering at all. A new
`LoadBefore` action records a `before` entry in `mod.json` (`readme_order`
kind `before`), the solver turns it into the opposite edge (this mod first),
and preflight/load-order reports use the author's phrase as the reason
("… readme says load before X"). Marker matching is now phrase-boundary
aware, so "download before" is not an ordering instruction, and `loads
after`/`loads before` are accepted alongside the imperative forms. While
smoke-testing the import path with two adjacent ordering lines in one readme,
the test caught a real extraction bug: the target was read from the whole
paragraph, so "load after Proper Fixes." next to "Load before Overlay Base."
produced "proper fixes load before overlay base" for one and dropped the
other entirely (the combined name exceeded the length cap). The target is
now read from the marker's own line first, with the paragraph only as a
fallback for wrapped instructions; a unit test pins both the bleed case and
the wrapped case. No current library readme in SA or GTA IV uses "load
before" (checked), so this is symmetric language coverage rather than a new
observed package shape. The two solver unit tests moved to a CLI smoke test
(`readme_order_edges_apply_in_both_directions`) so `load_order.rs` stays under
the 1500-line limit; end-to-end: `before` flips a,b to b,a with an applied
edge, `after` keeps a,b. Tests 490 unit + 48 smoke; clippy 0 warnings; gate
398.

Shared external-tool targets got a bulk decision path. The GTA V stress
profile has 120 game files that two or more enabled `.oiv` packages would
write (Sparky's traffic overhaul vs DriveV, RSE5.3 vs Realistic Weapon Play
vs Custom Muzzle, …) and every one was undecided, needing a `step-choice`
command per file or a Steps-tab click per target. `step-suggest <profile>
[--json] [--apply]` lists each still-undecided target with the provider a
file copy would keep — the enabled mod latest in load order, the same rule
`conflicts` uses — and `--apply` records them all in one profile write;
targets the user already decided are never overwritten, and preview
(`applied: 0`) writes nothing. Real profile: 120 shared, 120 undecided, 72
defaulting to Sparky's, 39 to Custom Muzzle Core Effects, 8 to Realistic
Weapon Play, 1 to E.R.O; the profile file was unchanged after preview. The
existing targets smoke test now previews, applies, sees `chosen: beta` in
`conflicts`, then clears the decision and still proves the field disappears;
a unit test pins the load-order-latest pick and the empty second suggestion
pass. Tests 491 unit + 48 smoke; clippy 0 warnings; gate 398.

The bulk step decision reached the UI. The Steps tab now has a **Use
load-order defaults** button beside the external-tool write count: it calls
the same `suggest_step_choices` + `apply_step_suggestions` path as
`step-suggest --apply`, records the load-order-latest provider for every
undecided shared target in the profile, and reports the count in the status
line (or says every target already has a decision); the tab's per-target list
reloads so the new decisions show immediately. Preflight's undecided warning
now names both paths ("apply one per target … or record every undecided
target with `step-suggest --apply`"), so the bulk option is discoverable from
the run gate as well as the CLI. README and the expansion record mention the
button. The underlying suggestion/apply functions were already unit- and
smoke-covered; this tick adds the thin UI wrapper and the wording change.
Tests 491 unit + 48 smoke; clippy 0 warnings; gate 398. No live UI
interaction was possible without selecting a mod and clicking the tab, so the
button is compile- and logic-verified rather than click-driven this tick.

Conflict lists gained a per-mod load-order view. `conflicts [profile]
--by-mod [--json]` aggregates the same conflict list into wins and losses for
each mod (the winner after profile overrides counts a win for itself and a
loss for every other provider; a target whose override suppresses every copy
counts as undecided for each provider), sorted so the mod that only loses
comes first — the candidate to move later. Real data: GTA IV shows the
FusionFix hierarchy at a glance (v5.1.2 wins 148 files; three other FusionFix
variants lose 148/117/117; responsive_plus wins 2 / loses 8), SA shows
`earshotmod` losing its one shared config to the weapon-sounds pack, GTA V
reports no file conflicts. The summary is derived from `collect_profile_conflicts`,
so winner overrides and suppressions are reflected exactly as a run would
apply them. Unit test pins wins/losses/undecided and the loser-first order; the
cdiff smoke test checks the JSON summary and the "b: wins 1, loses 0" text
line. Tests 492 unit + 48 smoke; clippy 0 warnings; gate 398.

The mod-details Conflicts tab now answers "am I winning?" before the file
rows: it counts the effective winners across this mod's conflicting files
(respecting profile `winners` overrides, so a suppressed target reads
undecided) and shows "N conflicting files: X won, Y overwritten, Z
undecided", with a hint to move the mod later or use Keep mine when it is
losing. Two dead ends in the same area are gone: an identical copy used to
produce a "kept 0 value(s)" status and an empty patch write through Keep
mine, and the Values preview now says the copy is byte-identical to the
winner instead of only "no keyed lines differ"; Keep mine refuses with an
explicit status when the template has zero operations. Verified by a 6-second
live render of the UI against the real SA install (empty stderr) and by build,
suite and gate; the tab itself needs a selected mod and a tab click, so the
new line is compile- and logic-verified rather than click-driven. The same
win/loss arithmetic matches the CLI `conflicts --by-mod` view. Tests 492
unit + 48 smoke; clippy 0 warnings; gate 398.

A full health re-audit after the identity, readme-ordering and step-decision
work found no regressions on any of the five real installs: doctor 0/0 on SA,
GTA IV, SR2 and SR3 with GTA V's two known install warnings; plan-run counts
exactly matching the recorded plan (SA 93/4,135, IV 79/763, V 18/78,
SR2 2/334, SR3 6/6, zero missing sources); conflicts SA 1, IV 162 + 5 step
collisions, V 0 + 120 shared steps, SR2 3, SR3 0; and the new `step-suggest`
naming all 120 undecided V targets. Zero preflight blockers on every profile.
The one resulting edit: preflight's overwrite warning now points at
`conflicts --by-mod` alongside `explain <file>`, so the per-mod win/loss view
is discoverable from the run gate. Audit scratch removed. Tests 492 unit +
48 smoke; clippy 0 warnings; gate 398.

`conflicts --by-mod` now names the opponent, not just the score. The per-mod
list told a mod it lost 117 files but not to which mod; the report now also
aggregates winner/loser pairs (and their file counts), sorted by count, so
the smallest actionable ordering unit is explicit. The JSON shape became
`{mods, pairs}` (it had been an array for one tick); the text view prints the
pairs after the mod list. Real data: GTA IV shows
`gtaiv.eflc.fusionfix-v5.1.2 beats fusion_fix-234-… on 117 file(s)` and the
same against `gtaiv.eflc.fusionfix`, plus the ENB/handling cross-pairs; SA
shows the single weapon-sounds pair. Undecided (override-suppressed) targets
contribute no pair, matching the win/loss counts. Unit test covers pair
counting, sorting, and the suppressed-target exclusion; the cdiff smoke test
checks the JSON pair and the "b beats a on 1 file(s)" line. Tests 492 unit +
48 smoke; clippy 0 warnings; gate 398.

The conflict review now accounts for every file it reports. `conflicts
--diff` said "162 conflicts; 19 with line-level differences; 34
byte-identical" and left 109 unexplained. The report gained
`without_line_review`: conflicts with no line evidence and no identity proof
(binary content, unreadable copies, or an override that suppresses every
copy), so the three buckets sum to the total. Real profiles after the change:
GTA IV 19 + 34 + 109 = 162, SA 1 + 0 + 0 = 1, GTA V all zero. Classification
is exclusive (all-identical first, then text evidence, else without review),
and a suppressed target now counts in the unreviewed bucket instead of
vanishing from every count. The printed summary names all three buckets; the
identical-copies smoke fixture gained the differing `other.wdr` assertion
(unreviewed 1) and the cdiff fixture asserts the two zero buckets. Tests 492
unit + 48 smoke; clippy 0 warnings; gate 398.

A conflict pair is now actionable, not just readable. `conflict-prefer
<profile> <winner> <loser>` moves the losing mod immediately after the
winning one in the profile's load order (every other mod keeps its relative
position), so the loser's copies win the pair's shared files on the next run;
unknown mods and identical arguments are refused. The center panel gained a
**Conflict pairs (load order)** section: "Show pairs" loads the profile's
`conflicts --by-mod` pairs on request (one content scan, never per frame) and
each row offers `Prefer <loser>`, which applies the same move and reloads the
pair list — the ergonomic version of reading the CLI report and hand-editing
order. Unit test proves the move rewrites the loser after the winner and that
an unknown mod is refused; the cdiff smoke test runs `conflict-prefer`, then
sees the pair flip (`a beats b`) in the next `--by-mod --json`. A 6-second
live UI render against the real SA install produced no stderr. Two gate
events from the growth were fixed rather than baselined: the actions part
crossed 1500 lines (the two new methods moved to part_05) and the new
`Ok(())` match arm held four statements (success body extracted to
`after_prefer_conflict`). No stress profile was reordered by the
verification; only the throwaway fixtures were. Tests 493 unit + 48 smoke;
clippy 0 warnings; gate 398.

The per-mod conflict view now includes the external-tool half. On GTA V,
`conflicts --by-mod` printed "no file conflicts in this profile" although 120
game files are written by more than one `.oiv` package — the copied-file
arithmetic simply cannot see inside archives. `ModConflictReport` gained
`steps`: shared/decided/undecided counts plus the provider a load-order
default would apply for each undecided target (the same
`suggest_choose`-style pass `step-suggest` uses, aggregated per mod). Real
data: GTA V now reads "120 shared external-tool target(s): 0 decided, 120
undecided" with 72 → Sparky's, 39 → Custom Muzzle Core Effects, 8 →
Realistic Weapon Play, 1 → E.R.O; GTA IV and SA have no shared external
targets so the section is absent. The text printer shows the section even
when the file-conflict list is empty. Unit test pins the decided/undecided
arithmetic and the per-provider counts; the cdiff smoke test asserts
`steps.shared == 0`, and the external-tool targets smoke test asserts
`shared/decided/undecided` 1/0/1 with beta suggested. Tests 494 unit + 48
smoke; clippy 0 warnings; gate 398.

The integration suite was split rather than allowed to keep growing in one
file. `tests/smoke_runs.rs` had reached ~3,900 lines (a 1500-line blocking
finding) and every tick added to it. The shared fixtures — temp root, real
binary invocation, profile/mod/zip writers and the failure runner — moved to
`tests/common/mod.rs` (declared by each test crate; a documented
`#![allow(dead_code)]` covers helpers a given crate does not use), and the 48
tests were grouped into three crates: `smoke_runs` (16: run path, conflicts,
GTA deployment, external-tool inspection), `smoke_packages` (15:
package-shape imports, adoption, encrypted package, batch import) and
`smoke_workbench` (17: load order, configs, declared dependencies, patches,
refusals, readme order, presets, compose, foreign state, dev-link). The split
was generated from the original item boundaries and the moved doc comments
checked, so no test text changed. Suite: 494 unit + 48 smoke green across the
three binaries; clippy 0 warnings; gate **397** (the smoke file-size finding
is gone; compat.rs and doctor.rs remain the two oversized files).

Two corrections completed the conflict-pair story. First, a pair's file count
now includes only targets whose winner load order decides: a target fixed by
a profile `winners` override cannot be flipped by moving the loser, so it was
removed from the pair (the per-mod win/loss counts still include it, because
it is still an effective win/loss). Unit test proves an override-decided
target stays out of the pair and in the mod counts. Second, the center panel's
conflict section now holds the whole per-mod report rather than just the
pairs, so beside the pair list it shows the shared external-tool total
("120 shared external-tool target(s): 0 decided, 120 undecided") — the GTA V
profile's ordering problem is visible where the file-pair list is empty.
Real data: GTA IV pairs unchanged (13 pairs, top FusionFix 148 files, no
overrides in the profile). A 6-second live UI render produced no stderr; the
panel loads on request. Tests 494 unit + 48 smoke (15/16/17 across the three
crates); clippy 0 warnings; gate 397.

The development loop gained its inventory. `dev-link` had no way to ask what
in-place packages exist or whether a working folder had changed since linking;
`dev-status [profile] [--json]` now lists every manifest under
`local-packages/` (dev links and folders adopted in place) with source and
target (a dev link records it; an adopted folder's target comes from its mod
config's first install root), recorded vs current file/byte totals so edits
show as drift, source-exists, and whether the package is enabled in the
selected profile. Real data: the SA stress profile reports
`local_rosa_project_evolved` [adopt] at 124 files, enabled, targeting
`modloader/RoSA Project Evolved`; GTA IV reports none. Unit test covers a
drifted dev link and a missing-source adopted folder with a config-derived
target; the dev-link smoke test adds a file after linking and asserts
`recorded_files` 1 vs `current_files` 2 plus the "changed: 1 -> 2 file(s)"
text. Adding the assertions pushed the workbench suite to the 1500 line, so
the bare-`.oiv` test moved to the packages suite (all three crates now hold 16
tests). Tests 495 unit + 48 smoke; clippy 0 warnings; gate 397.

Doctor now checks in-place packages on every adapter. The wrapper splits
adapter collection (`collect_adapter_doctor_report`) from a shared pass that
runs after it: a `dev-status`-style scan of `local-packages/` warns when an
in-place package's source folder no longer exists (the run cannot
materialize it), with the recorded path as evidence and a re-link/remove fix;
the report summary is recomputed after appending so counts and exit codes stay
truthful. This is adapter-independent because the development loop is. Real
installs: SA (the adopted RoSA folder's source exists), GTA IV and SR2 still
report 0 errors / 0 warnings. Unit test builds a profile plus a dev manifest
whose source is gone and asserts the warning id, severity and evidence.
Tests 496 unit + 48 smoke; clippy 0 warnings; gate 397.

The real-data pass found an author document that was never read at all.
iCEnhancer 3.0 Natural ships `Incompatible Mods.txt` with a heading and a
bullet list of incompatible mods (DXVK, latest FusionFix with color filters,
Shader Fixes, decompiled shaders, any ENB, anything replacing `d3d9.dll`);
the readme-name check knew "compatibility" but not "incompatib…", and even a
read file's bullets carried no marker. Fixed generically: `incompatib*`
documents count as readmes, "not compatible" is a conflict marker, and a
bullet line in a paragraph that declares incompatibility inherits the meaning
so each list item becomes its own quoted conflict insight (paragraph context
only, so a bare "Compatibility" section heading marks nothing). Unit tests
cover the name check (incompatible/incompatibilities) and a full package
analysis asserting the heading plus the DXVK and FusionFix bullets. Re-imported
the real package with `--refresh-roots`: 7 conflict insights (74%) now exist
where the file previously produced none, and the IV profile kept its exact
plan/health (79/763/0 missing, 162 conflicts, doctor 0/0). Recorded as F64 in
the stress-test findings. Tests 497 unit + 48 smoke; clippy 0; gate 397.

A second unread author document surfaced in the same package. `ENB Files
(READ or nothing will work!).txt` holds the real install steps (download
ENB's d3d9.dll from enbdev.com, move only that file from the wrapper folder
to the game root); its name has neither "readme" nor "install", so the
readme-name check skipped it. Once read (a standalone word "read" in a text
document's name now counts), the move line produced a bogus copy instruction:
the contents-based source fallback picked `Optionals` (which merely contains
an .ini) and proposed `Optionals -> .` at 97%, though the package ships no
`d3d9.dll` at all. The fallback now applies only when a package folder
actually contains the file the line quotes; a download stays unknown-source
at 84% (needs review) instead of being auto-proposed. Unquoted references
like "the folder where gta_sa.exe is" still locate the target, which the
pre-existing fuzzy-formatting test pins. Re-import of the real package: the
dependency insight ("You'll need to download ENB's d3d9.dll") appears and the
move line reads unknown-source; the IV plan/health are unchanged (79/763,
0 missing, doctor 0/0). Recorded as F65. Tests 498 unit + 48 smoke; clippy 0;
gate 397.

Arbitrarily named instruction documents are now read without opening the
door to option-readme noise. Two more files in iCEnhancer named no readme
keyword: `informations.txt` (says "You need OpenIV to install these files")
and a non-Latin-named file extracted as `?????? ??????.txt`; both open with
installation instructions. Analysis now probes unnamed text documents (≤64 KiB,
budgeted per backend: 512 in-process zip reads, 12 external 7-Zip reads) and
promotes any whose opening lines declare installation/instructions, placing
promoted documents first inside the bounded 12-document readme sample so
packages with dozens of option readmes cannot push them out. Real result:
`informations.txt` records its OpenIV dependency insight while iCEnhancer
keeps its three roots and the IV profile keeps its exact plan and health
(79/763, 0 missing; conflicts 162; doctor 0/0). A first attempt that raised
the zip sample to 128 instead let dozens of option readmes' "copy Optionals
-> ." prose drop every package root (mod imported with zero roots; plan
76/760) — reverted and recorded as an open reconciliation risk in
stress-test.md: readme copy instructions must never remove the last
package-derived operation, and contradictory readme operations should be
reported rather than win silently. Tests 500 unit + 48 smoke; clippy 0;
gate 397.

The reconciliation risk recorded last tick is fixed. The zero-roots import
was not readme copy operations winning directly: with many option readmes
parsed, a readme line named "Main Files" among install choices, and
`add_readme_install_options` added it as an option. Because an option path
that contains a candidate source makes that candidate optional,
`is_optional_source` then dropped every main-payload root when no option was
included. `add_readme_install_options` now drops any readme-derived option
that strictly contains an install-candidate source, so option prose can never
make the package's main payload optional. Stress proof: the zip readme sample
was temporarily raised to 128 again; iCEnhancer keeps its three TBoGT/TLAD
roots (previously zero) under that load. At the shipped sample of 12 with
content-detected documents first, the real package records the Informations
dependency insight and the profile keeps its exact plan/health (79/763, 0
missing, conflicts 162, doctor 0/0). Unit test pins the ancestor rule,
including an option equal to a candidate (not an ancestor) and unrelated
option folders. The stress-test open-finding entry is marked done. Tests 501
unit + 48 smoke; clippy 0; gate 397.

Author-declared incompatibilities are now checked against the enabled
profile. Import persists each readme conflict line as `readme_conflicts`
(text plus file/line evidence), and preflight compares every line with the
other enabled mods: a shared distinctive token in the mod's id or name warns
("`icenhancer…` readme lists `gtaiv.eflc.fusionfix-v5.1.2` as incompatible:
-Latest FusionFix version … (Incompatible Mods.txt line N)"). Numeric
fragments, short words and generic vocabulary (enb, reshade, shader, preset,
settings, …) are ignored, so "any other ENB preset" cannot accuse every ENB
mod. Real data: the IV profile gains four evidence-backed warnings — three
enabled FusionFix variants versus the FusionFix line (the author's "old
version is still compatible" nuance remains in the quote) and the enabled
stutter/DXVK fix versus the DXVK line — with no ENB false positives;
preflight 30 → 34 warnings, doctor 0/0 and plan 79/763 unchanged. The state
schema documents the field; unit tests cover token matching (generic-word
negatives, FusionFix and DXVK positives) and conflict-entry extraction, and a
smoke test proves the preflight warning end to end. Tests 503 unit + 49 smoke;
clippy 0; gate 397.

Readme-declared incompatibilities reached the mod surfaces. `mod info` now
lists `readme-declared incompatibilities` (the author's lines with file/line
evidence; JSON carries the `readme_conflicts` array), and the mod-details
Readme tab opens with the same list above the readme documents, each line
showing its evidence on hover — on the real iCEnhancer import that is the
heading plus the DXVK/FusionFix/shader lines from `Incompatible Mods.txt`.
The smoke test that proves the preflight warning now also runs `mod info
alpha --json` and asserts the persisted text and evidence. A 6-second live UI
render produced no stderr; the tab needs a mod and a tab click, so the new
section is compile-checked like the rest of the details pane. Tests 503 unit
+ 49 smoke; clippy 0; gate 397.

Requirement lines got both a name and a negation guard. The line "no
additional mod like a map loader is needed" was becoming a dependency insight
because it contains "needed", and "You need OpenIV to install these files"
recorded target `unknown`. Requirement detection now skips negated clauses
("no … is needed", "not required", "don't need", …) and names the needed tool
from the original text up to a purpose/qualifier stop word ("OpenIV"), keeping
canonical CLEO/ModLoader/ASI-loader/SilentPatch targets first. Real data on
iCEnhancer: the false note is gone and the OpenIV requirement is named; plan
and health unchanged (79/763, doctor 0/0). Unit test covers the real negation
phrase, the positive control, the extracted target and the absence of the
negated instruction. Gate kept at 397 by lifting the negation phrase list and
window condition into named forms. Tests 504 unit + 49 smoke; clippy 0.

F67 was verified against the real imports. Six SA/SR2 packages whose source
text mentioned incompatibility were re-imported with `--refresh-roots`
(`first_person_mod_fixed`, `sa_skygfx_extended`, `rosa_evolved_june`,
`storyline_improvement-2952-v1-1766614258`, GotR and
`saintsrow2-fullmodpack`; `sa_mixsets` stays skipped: password). The expected
evidence persisted (Storyline's main.scm note, RoSA's SAMPFuncs note, GotR's
German-version warning) and the re-imports exposed four faults, all recorded
in `stress-test.md`:

- F69 (fixed): GPL `license.txt` in the FullModPack said "Installation
  Information" and "fundamentally incompatible", so it was probed as a readme
  and persisted as a conflict. Legal document names (license/licence/COPYING/
  GPLv…/AGPL/LGPL/EULA/copyright) are now refused by `is_readme_name` and the
  content probe; re-import removed the bogus entry.
- F70 (fixed): an inherited conflict kept only the bullet text (`* Nude Mod`);
  it now quotes the declaring line (`* Nude Mod — ## WARNING Incompatible with
  German version!`), preserving F64's heading-plus-items evidence.
- F71 (fixed): preflight accused unrelated mods through ordinary prose and the
  owner's own name tokens ("first", "main.scm", the RoSA family). Owner tokens
  are excluded from matching and "first"/"main" are generic; SA readme
  warnings 4 → 0 while the genuine alpha/Beta, FusionFix and DXVK cases pass.
- F72 (open): a readme's "not compatible with ModLoader installation" is not
  honoured — `first_person_mod_fixed` gets a modloader root (ASIs delivered
  twice) and `sa_skygfx_extended` fragmented 2 → 11 roots despite its explicit
  "extract SkyGfx to ModLoader" line. The 93 → 98 root delta is exactly
  first_person −4 / skygfx +9; files 4,135 → 4,136; conflicts 1; SR2 unchanged
  at 2 / 334 / 3; doctor 0/0 on both.

Tests 508 unit + 49 smoke; clippy 0; gate 397. Re-import scratch and gate
dumps removed; active profile remains `stress-test`.

Placement vetoes from readmes now drive root selection. GTA SA readmes can
rule out the loader layout ("… not compatible with ModLoader installation"),
and the adapter owns those phrases (`placement_veto_phrases`); after the
readmes are read, loader-strategy candidates are rewritten to a direct
game-tree root, with candidates the whole-package root already delivers
absorbed and their evidence merged. On the real package
`first_person_mod_fixed` now plans one root `.` → `.` (10 files) instead of a
modloader root plus two duplicated game-root ASI roots; SA plan 98 → 96 roots,
4,136 → 4,134 files, conflicts 1, doctor 0/0, SR2 untouched. The unit test
builds the real shape (SA exe, "Readme (or die).txt", ASI, ini, data file) and
asserts no loader strategy remains, the ASI evidence is absorbed and no file
is planned twice. F72's remaining half — a readme's explicit whole-folder root
losing to per-file candidates on `sa_skygfx_extended` (11 roots vs the
instruction's single root; functionally valid but noisy) — stays open in
`stress-test.md` with the next design step. Tests 509 unit + 49 smoke; clippy
0; gate 397.

Readme folder roots now resolve the split that per-file candidates create.
When one source folder produces candidates of different kinds, the plan had
been splitting it into one operation per file; a readme that names the folder
explicitly ("Extract the SkyGfx folder to the ModLoader folder") was then
discarded as coarser. Now, when the named source is a real folder, every finer
operation is one of its files, and any of them would land outside the named
target, the sentence is applied as one folder copy and the alternative
placements are dropped with plan warnings; if all candidates already land
inside the named target (CLEO script + CLEO text) the split still wins. A bare
canonical target ("modloader") now resolves through the adapter to the
manager's own package folder, so the author's instruction lines up with the
detector's root. Real data: `sa_skygfx_extended` re-imports to one root
SkyGfx → modloader/100_sa_skygfx_extended (13 files), SA plan 96 → 86 roots and
4,134 → 4,136 files, conflicts 1, doctor 0/0 (6 info); GTA IV 79/763/165 and
SR2 2/334/3 match the recorded plan. GTA V/SR3 profiles were not available to
re-check here (D:/GTA 5 holds mod downloads; the SR3 install root has no
`stress-test` profile). Unit tests cover the SkyGfx-shaped package and the
preserved CLEO split. Tests 510 unit + 49 smoke; clippy 0; gate 397.

Copy-vs-external-step conflicts are now reported. The conflict picture had two
halves that never met: copied files were compared with copied files, and
external-tool steps (OpenIV manifests) with other steps, so a file one mod
copies and another mod's step writes was invisible. `conflicts` now
intersects physical copy destinations with the external-target inventory
(case-insensitive, excluding archive-internal and ModLoader virtual targets)
and reports both provider sets in text, JSON (`cross_kind_collisions`) and
`--by-mod`; preflight warns with examples. Real GTA IV evidence: Rivers of
Blood's step writes `pc/data/timecyclemodifiers2.dat`, which
`responsive_plus_gta_iv` and `simple_enb` also copy — now 1 reported collision;
SA reports 0; doctor 0/0 unchanged and IV preflight warnings 30 → 31. Unit
test uses the real path casing. Tests 511 unit + 49 smoke; clippy 0; gate 397.

`explain` no longer hides half the picture for cross-kind files. It used to
skip external-tool matches whenever a copied target matched, so the GTA IV
file `pc/data/timecyclemodifiers2.dat` explained only the copy-winner providers
while the Rivers of Blood step writing it stayed invisible. External matches
are now always listed for the query, and a `cross_kind` section (JSON field of
the same name) names files the query matches that a copy and a step both
claim. Verified on the real GTA IV profile: one explanation shows the two
copies, their winner, the external target and the collision line. Tests 511
unit + 49 smoke; clippy 0; gate 397.

The profile's "Conflict pairs" panel now shows copy-vs-step collisions: the
panel lists "N file(s) are copied and also written by an external-tool step"
with the copy and step provider sets (capped like the pair rows), and the
report status line counts them alongside pairs and shared step targets.
Compile-checked like the rest of the details pane; the CLI surfaces were
verified on the real GTA IV profile in the previous tick. Tests 511 unit + 49
smoke; clippy 0; gate 397.

Copy-vs-step files now accept a recorded decision. `step-choice` resolves a
target through shared external-tool targets first and then through cross-kind
collisions, where the valid providers are the copying mods plus the step's
mod; the stored choice is canonicalized to the provider's spelling. The
decision appears as `chosen` in `conflicts` (text, JSON, `--by-mod`, `explain`
and the profile panel), preflight's copy-vs-step warning counts only
undecided files and stops warning once one is recorded, and
`stale_step_choices` rejects a decision whose provider no longer copies or
writes the file. Verified on the real GTA IV profile: recording the Rivers of
Blood provider removed the warning and surfaced `chosen`; clearing it restored
the warning, leaving the stress profile unchanged. Unit test covers canonical
spelling and the stale-provider case. Tests 512 unit + 49 smoke; clippy 0;
gate 397.

The consolidated folder root was verified by a live materialization probe. A
scratch `probe-skygfx` profile holding the real imported `sa_skygfx_extended`
config was created, `prepare-run --no-modloader-profile` materialized exactly
13 files under `modloader/100_sa_skygfx_extended` with the `data/`, `models/`
and `neo/` subtrees preserved (the single root from the F72 consolidation
rather than the former 11 file operations), and `cleanup-run` rolled the run
back byte-identically; the directory was gone. The scratch profile, its
automatic save snapshot and the journal were removed, the active profile
remains `stress-test`, and doctor reads 0 errors / 0 warnings (6 info). No
code change this tick; no scratch remains.

Warning-shaped conflict entries no longer accuse mods that merely share the
bullet's words. GotR's stored entry `* Nude Mod — ## WARNING Incompatible with
German version!` made preflight report
`sr2_female_nude_standalone_1-1-1558318499` as incompatible, although the
warning is about the German version. When a stored entry combines a bullet
with a warning/note rule, matching now uses only the rule's object;
list-shaped rules ("These mods are NOT compatible with this preset:") still
match the whole entry because the bullet is the named target. Real data: SR2
readme warnings 2 → 0, SA stays 0, and the alpha/Beta smoke case plus the
FusionFix/DXVK matches still pass. Tests 513 unit + 49 smoke; clippy 0; gate
397.

Conflict identity now ignores case, matching what Windows actually writes.
`common/data/visualSettings.dat` (simple_enb) and
`common/data/visualsettings.dat` (responsive_plus_gta_iv) were indexed as two
single-provider targets on the real GTA IV profile, so their collision was
invisible. The content index folds identities to lowercase and keeps the first
spelling for display; conflicts, `explain`, per-mod flags, cross-kind matching
and preflight all use the same identity. Real data: IV conflicts 162 → 163
with the merged entry (winner simple_enb by load order); SA 1 and SR2 3
unchanged; doctor 0/0. Unit test covers the case-variant fixture. Tests 514
unit + 49 smoke; clippy 0; gate 397.

Cross-profile health re-audit after the readme, conflict-identity and decision
work. `doctor`: SA 0/0 (6 info), GTA IV 0/0 (9), SR2 0/0 (9). `plan-run`:
SA 86 roots / 4,136 files / 1 overwrite, IV 79 / 763 / 165, SR2 2 / 334 / 3,
zero missing sources. `conflicts`: SA 1, IV 163, SR2 3, with IV also reporting
5 shared external-step paths and 1 copy-vs-step file. Preflight warning lines:
SA 12, IV 35, SR2 5, zero blockers; readme-declared incompatibility warnings
are 0 on SA and SR2. GTA V and SR3 could not be re-checked (no modded install
or profile present). Recorded in `stress-test.md`; scratch JSON removed. No
code change this tick.

Runtime/bootstrap collisions are now reported. Bootstrap roots are never
copied by a run, so two mods shipping the same loader (an ASI loader, proxy
DLL, or the ModLoader runtime) appeared only as separate "has bootstrap
root(s)" warnings. A collector walks each enabled mod's bootstrap roots to
file destinations (case-insensitive) and reports every duplicated target in
`conflicts` (text, JSON `bootstrap_collisions`, `--by-mod`) and the profile
panel; preflight warns that one provider's layer must be installed by hand.
Real data: SA reports `modloader.asi` (Mod Loader + Essentials Pack) and
`vorbisFile.dll`/`vorbisHooked.dll` (Essentials + Silent's loader); GTA IV
reports `d3d9.dll` (Simple ENB + two FusionFix versions) and `dinput8.dll`
(three FusionFix versions); SR2 none. Preflight 12 → 13 on SA and 35 → 36 on
IV; doctor 0/0 unchanged. Unit test covers the real names and load-order
providers. Tests 515 unit + 49 smoke; clippy 0; gate 397.

Duplicated runtime/bootstrap files accept a recorded provider decision.
`step-choice` now resolves a target through shared external-tool targets,
copy-vs-step files and bootstrap files; the choice is validated against the
mods that ship the file and canonicalized to their spelling, and appears as
`chosen` in `conflicts` (text, JSON, `--by-mod`), `explain` and the profile
panel. Preflight counts only undecided duplicates, and `stale_step_choices`
reports a decision whose mod no longer ships the file. Verified on the real SA
profile: recording Silent's ASI Loader for `vorbisFile.dll` changed the
preflight warning from 3 to 2 collisions; `step-unchoice` restored it, leaving
the profile unchanged. Unit test covers canonicalization and the undecided
case. Tests 515 unit + 49 smoke; clippy 0; gate 397.

`explain` now covers duplicated runtime files. Bootstrap files are not content
targets and carry no external-tool manifest, so `explain modloader.asi` said
"no content target matched" although `conflicts` listed the collision. The
explanation carries `bootstrap_matches` (target query matching, case-
insensitive) and prints the providers with any recorded decision. Verified on
the real profiles: SA shows Mod Loader + Essentials Pack for `modloader.asi`,
GTA IV shows Simple ENB plus two FusionFix versions for `d3d9.dll`. Unit test
covers the query matching. Tests 516 unit + 49 smoke; clippy 0; gate 397.

The profile's "Conflict pairs" panel can now record decisions for files load
order cannot settle. Cross-kind and duplicate runtime/bootstrap rows gained a
"Use N" button per provider (the full mod id on hover), calling the same
`step-choice` path as the CLI and reloading the panel so the `[apply: …]`
marker appears immediately. The row helper is an associated function (no
receiver) to satisfy the gate, and the panel stays compile-checked like the
rest of the details pane. Tests 516 unit + 49 smoke; clippy 0; gate 397.

The load-order rules can now move outward into a mature tool. `load-order
--export-loot <path>` writes the derived ordering edges (catalog, metadata,
readme and creator rules; edges imported from a LOOT document are not echoed)
as a LOOT userlist with correctly quoted names, one `plugins:` entry per rule
subject. This is the inverse of `--import-loot` and lives in
`workspace/load_order_export.rs` so the solver file stays under the size gate.
Real data: the SA stress profile exports its two catalog rules for
`local_rosa_project_evolved` and `rosa_evolved_june` after `proper_fixes`;
importing the file back reports 2 rules, 0 unmatched names, preview only. GTA
IV (no ordering edges) writes `plugins: []`. Unit tests cover deduplication,
skipping LOOT-sourced edges, quoting/escaping and the empty document. Tests
518 unit + 49 smoke; clippy 0; gate 397.

A full-profile activation probe and a save-provenance fix closed the real-run
path. `prepare-run stress-test --activate --force` materialized the SA profile
(~2 minutes, two review-gated img-pack mods skipped), wrote
`Profile = SAMM_stress-test`, and `cleanup-run` restored `modloader.ini`
byte-identically (SHA-256 back to `a349233d…`), removed the materialized files
(ModLoader entries 35 → 47 → 35), and doctor stayed 0/0. The probe's automatic
save snapshots (one per attempt) tripped the 10-snapshot retention, pruning the
two oldest entries — a manual `save-july-2026` snapshot from Nov 30 and one
`e2e-check` entry; live saves were untouched and all probe snapshots/journal
were removed. That exposed F77: `saves history` listed pruned snapshot
directories as if restorable. Snapshot entries now carry `available` and the
CLI reports the pruned count. Tests 519 unit + 49 smoke; clippy 0; gate 397.

Automatic save snapshots no longer duplicate unchanged saves. The activation
probe showed every `prepare-run` attempt — including one refused by preflight —
creating a snapshot that counted against retention, evicting older snapshots.
A `prepare-run` snapshot now hashes the current saves and reuses the newest
existing snapshot for the profile when names and SHA-256 match; manual
snapshots always create a new entry and changed saves take a fresh one.
Snapshot bookkeeping moved to `saves_reconstruction.rs` (with a
`snapshot_directory_exists` predicate and a named hash comparison) to keep
`saves.rs` under the size gate. Unit test covers reuse, the single directory
and the changed-save path. Tests 520 unit + 49 smoke; clippy 0; gate 397.

Automatic save snapshots now follow a successful prepare. The activation probe
showed that a `prepare-run` refused by preflight still wrote a snapshot (and
counted against retention); the CLI now calls `prepare_run` first and snapshots
only after it succeeds, so a blocked profile or unresolved launch target never
consumes a snapshot. The smoke suite proves a refused profile leaves zero
snapshots and the same profile made valid leaves exactly one; F78's
unchanged-save reuse still applies to repeated successful runs. Tests 520 unit
+ 50 smoke; clippy 0; gate 397.

The UI launch path now snapshots saves like the CLI run does. Play called
`materialize_and_launch_profile` without any automatic save snapshot, so real
use through the UI depended on remembering the manual button. It now resolves
the save policy and snapshots after a successful materialization, before the
executable starts; failed preflight/launch-target/materialization paths return
first. Reason `launch` shares the automatic-snapshot reuse rule with
`prepare-run` (unchanged saves reuse the newest snapshot; manual snapshots
always create one). Tests 520 unit + 50 smoke; clippy 0; gate 397.

Decisions recorded from the profile panel can be cleared there too. Each
copy-vs-step and runtime/bootstrap row with a recorded choice now shows a
"clear" button that calls the same `step-unchoice` path and reloads the panel,
so the row returns to its undecided state without a CLI trip. The row helpers
were split (provider buttons and clear control) to keep the gate's parameter
cap and named-condition rules satisfied. Compile-checked like the rest of the
details pane. Tests 520 unit + 50 smoke; clippy 0; gate 397.

The automatic save snapshot now lives inside the run, before materialization
and launch. F79's first cut took it after `prepare_run` returned, which for
`prepare-run --launch` meant snapshotting while the game was already starting
and possibly writing saves. `PrepareRunOptions.save_policy` carries the
resolved policy; `prepare_run` snapshots after preflight and the launch-target
check and before the run lock, copying or spawn, so refused runs take none and
a launch cannot race the game. The CLI resolves the policy (honouring
`--save-backup`/`--save-root`) and passes it; other callers default to none.
The refused-snapshot smoke test still passes. Tests 520 unit + 50 smoke;
clippy 0; gate 397.

The automatic snapshot moved after materialization, still before launch.
Taking it before the copy phase would also have been race-free, but a failed
materialization (missing source, journal error) would then leave a snapshot
behind; taking it once the run is fully materialized and before the spawn
gives the same pre-session save state with no snapshot for any failed prepare.
The refused-profile smoke test still proves zero snapshots on a blocked run
and one on a valid run. Tests 520 unit + 50 smoke; clippy 0; gate 397.

The GTA IV stress profile was verified end to end without touching saves:
`prepare-run --no-save-backup --force` materialized it in 1.7 s (27
copy/new journal lines, one review-gated img-pack skipped), `cleanup-run`
rolled back in 0.3 s, and file counts returned exactly (`plugins/` 3 → 9 → 3,
`update/` 260 throughout, `scripts/` absent). Doctor stayed 0/0 (9 info) and
the probe journal was removed. Recorded in `stress-test.md`; no code change
this tick.

The SR2 stress profile was probed end to end. Its three img-pack mods had been
reset to `needs-review` by the re-imports; `--force` correctly skipped them
(and F81 now says so: "this run will skip it until you run `review <id>
approved`"). The mods were reviewed/approved to restore the profile's intended
state, and the re-run planned 2 roots / 334 files but the live install already
held identical content: only `juiced.ini` differed (backup + copy), 330 files
were incremental no-ops, and the package's `d3d9.dll` runtime layer stayed
protected. Cleanup restored `juiced.ini`, file count stayed 522, doctor 0/0
(9 info), no review blockers, journal removed. Tests 520 unit + 50 smoke;
clippy 0; gate 397.

SR3 (original, `G:`) is now part of the stress fixtures: the 100 Percent Save
imports as three `game saves` manual steps (correctly not install roots), and
the Female Nude mod joined the profile. That import exposed F82: the readme's
"pubic hair options (Waxed or with Pubic hair)" did not form an option family,
so neither variant was offered. `mentions_install_choices` now accepts the word
option next to an explicit alternative, the two sibling folders became
`available_options`, the six base files stayed planned, and `--include
"SR3_Female_Nude_V.2/Waxed"` adds that variant (plan 7 roots / 8 files). The
default import was restored; a mistaken first import into the Remastered
install was removed (Remastered rejects loose `.str2_pc` by design). Unit test
uses the SR3-shaped package. Tests 521 unit + 50 smoke; clippy 0; gate 397.

The SR3 stress profile was prepared and cleaned on the live install:
`prepare-run --no-save-backup --force` copied the six base files (234 → 240),
`cleanup-run` restored the tree to 234, doctor stayed 0/0 (8 info), and the
probe journal was removed. That completes live prepare/cleanup evidence for
all four in-scope installs (SA, GTA IV, SR2, SR3). No code change this tick.

The preset mixing path was verified on real configs without writing:
`preset inspect`/`diff` over the GTA IV simple_enb and Excellent ENB
`enbseries.ini` files (full key/line evidence), `preset mix --only
"EFFECT/*" --dry-run` selecting three overlay values, and
`preset diff-profile`/`mix-profile --dry-run` on the SA `alsoft.ini` conflict
(winner nextgen weapon sounds, loser earshotmod, four `[general]` patch
operations; a `GLOBAL/*` selector matches nothing, correctly). No profile or
file was modified. Tests 521 unit + 50 smoke; clippy 0; gate 397.

Texture picking/compose (E3) was verified on the real SA library:
`assets --family texture` lists 1,647 targets, `compose --take "*wheel*.txd"
--dry-run` selects six files from three mods, and a real compose wrote those
targets plus README and manifest with a replayable `--save-plan` recipe. The
scratch output, manifest and plan were removed; the profile was not changed.
Together with the preset checks this closes the remix path on real configs and
assets. Tests 521 unit + 50 smoke; clippy 0; gate 397.

F83 fixed a cross-variant readme bleed found with a real GTA V car package
(Mercedes-Benz 300SL `[Add-on & Replace]`, analyzed under a temporary stub
root that was deleted). Option groups are now detected before instructions are
parsed, and a readme inside one variant refuses a source inferred inside a
sibling option, while its own files and shared base files still pass. The
replace readme's generic lines stay unknown-source warnings instead of naming
`Add-on/x64`; the add-on readme keeps its own folder. The package otherwise
classifies correctly (mutually exclusive options, OpenIV dlc step with
dlclist guidance). Unit test covers both variants. Tests 522 unit + 50 smoke;
clippy 0; gate 397.

F84 fixed wrapped absolute readme destinations, found with a real Miura
add-on package (analyzed under a temporary stub root that was deleted). A line
ending in a connector now takes the next non-empty line; adapters expose their
overlay folders and install-name aliases so `x:\Grand Theft Auto V\update\
x64\dlcpacks` maps to `update/x64/dlcpacks`; and "copy the <name> folder to"
keeps the folder name in the destination. Literal-path instructions cap just
below the configured auto mode and stay review-only, since the path may name an
archive-internal location. Real import now records
`miura -> update/x64/dlcpacks/miura` at 84% (auto threshold 85%) instead of
unknown target. Tests 523 unit + 50 smoke; clippy 0; gate 397.

Scratch audit: an old `refactor-probe` run was cleared (probe.dll already
gone, modloader.ini already at the pre-run hash, journal/profile/mod config and
`F:\build\refactor-probe-src` removed; cleanup refused on the hash mismatch by
design instead of rewriting the file). Remaining pending items are owner-gated:
the two historical `run-save-july-2026-*` journals on SA, restoring
`save-july-2026`, and deleting `F:\build\stress` — all left untouched. All four
in-scope installs have `stress-test` active. Recorded in `stress-test.md`; no
code change. Tests 523 unit + 50 smoke; clippy 0; gate 397.

Readme literal-path mapping was hardened: the tail after the path now stops at
prose connectors and closing punctuation before trimming, so `…\dlcpacks and
copy the files` maps to `update/x64/dlcpacks` rather than a destination with
prose in it. A new `game_strategies` test module covers GTA V (drive/alias,
punctuation, prose, forward-slash), GTA IV alias, SA absolute path, Saints Row
`mods/`, and prose negatives. Tests 525 unit + 50 smoke; clippy 0; gate 397.

Profile bundle import no longer reports an existing in-place package as a
missing library source: it keeps a bundled `source_root`/`package` path when
that folder still exists (dev link or adopted folder), counts it in a new
`in-place sources kept` figure, and leaves `missing library source` for sources
that exist in neither the library nor in place. The real 65-mod SA bundle
round-trip now reports `kept existing 65, in-place sources kept 1, missing 0`
while remaining semantically identical. Unit test covers the in-place case with
the library copy absent. Tests 526 unit + 50 smoke; clippy 0; gate 397.

Profile-level preset remixing now accepts an ordered recipe:
`preset mix-profile <profile> --target <config> --plan <file>` reads the same
versioned `{version, picks:[{from, only?}]}` document `preset mix-plan` uses,
with `from` naming a provider mod id, and records the selected values from each
losing provider as `set-key` profile patches in recipe order — so later picks
win for a key more than one provider changes and one profile write covers the
whole remix. Each pick sees the previous result, exactly like the file-level
plan. `--save-plan <file>` writes the resolved selection (a one-pick recipe for
a single `--from`), and `--plan` refuses `--from`/`--only` so the recipe is the
only source of selection. Verified on the real GTA IV stress profile's
four-provider `plugins/GTAIV.EFLC.FusionFix.ini`: picks from `fusion_fix-234`
then `gtaiv.eflc.fusionfix` report 7 then 0 operations against the v5.1.2
winner (dry run only). The smoke test covers the recorded patch count and the
saved recipe. The CLI preset block moved the foreign-manager handlers to
part_02 and split the preset smoke tests into `smoke_presets.rs` to stay under
the 1500-line gate. Tests 526 unit + 50 smoke; clippy 0; gate 397.

`prepare-run --json` now gives tools a machine-readable deploy result:
`{profile, journal, overrides, launched, launch_args}` on stdout (log lines
stay on stderr). A driver can materialize a profile, keep the journal path for
`cleanup-run`, and see every preflight blocker `--force` waived; a launching
run reports `launched: true` and the arguments used, with its outcome already
available through `last-run --json`. `prepare_run` accordingly returns a
`PrepareRunReport`. Verified on the real GTA IV stress profile: a
`prepare-run stress-test --force --no-save-backup --json` printed the journal
and all 21 review overrides, `cleanup-run` rolled the 27-file probe back
completely, doctor stayed clean, and the probe journal was removed. Unit test
asserts the report names a real journal for a materializing run; the smoke
suite parses the CLI JSON. Tests 527 unit + 50 smoke; clippy 0; gate 397.

Line-level conflict evidence is now section-aware. Config diffs track the
enclosing `[Section]`, so uniqueness and pairing use `Section/Key` (bare keys
for section-less files), reports label overrides as `general/hrtf`, and the
generated `set-key` operations from `explain --patch-template`, "Keep mine" and
the UI "Take mine" button carry the section — previously such a patch rewrote
every copy of the key in the file, which is wrong for INI configs that repeat a
key under two sections. Real verification on the SA `alsoft.ini` conflict:
`conflicts --diff` prints section-qualified overrides and
`explain --patch-template` emits `section: "general"` for `hrtf` and
`sources`. Unit tests cover section-scoped uniqueness, pairing and both patch
document builders. Tests 529 unit + 50 smoke; clippy 0; gate 397.

`plan-run` now previews single-file install roots at the destination a run
actually writes. For a root whose source is one file and target is `.` (the
GTA V `.asi`/`.ini` shape), the plan previously joined an empty relative path
and reported the game-root directory itself as an overwrite, so `skip_files`
and `winners` could not match the real file name and two root-level files with
the same name could not be named. `planned_destination` mirrors the
materializer (`target_root/<file name>`); directory roots are unchanged. Real
GTA V evidence: 13 such roots, and the plan's bogus game-root overwrite is gone
(only the real `readme.txt` collision remains). Unit test covers same-name
collision, distinct names, and file-name skip matching. Tests 530 unit + 50
smoke; clippy 0; gate 397.

Live GTA V preparation exposed and fixed a rollback defect: two mods writing
the same root `readme.txt` under different spellings (`readme.txt`,
`ReadMe.txt`) were distinct journal destinations, so the second write backed up
the file the transaction itself had created and cleanup's hash guard refused.
Rollback now keys destinations by a case-folded identity: the first record per
destination wins (an intermediate backup is dropped) and copy hashes are folded
with the last write winning, so the guard checks the state the run left.
Verified end to end on the live GTA V stress profile: a `--force
--no-save-backup --json` prepare copied 78 files / 26.5 MB (30 root files,
48 under `menyooStuff/`); the first cleanup refused as described, and the fixed
binary's `cleanup-run` restored the root from 75 to 51 files, removed
`menyooStuff/` and both readme spellings. Probe journal and backup set removed;
doctor's remaining warnings (no ASI loader, ScriptHookV missing) are genuine
install state, not probe residue. This completes live prepare/cleanup evidence
for all five in-scope installs. Tests 532 unit + 50 smoke; clippy 0; gate 397.

Single-file install roots are now incremental like directory trees: the
single-file copy path lacked the `destination_is_identical` check, so a repeat
run backed up and rewrote every root-level `.asi`/`.ini`/`.toml` (13 roots in
the GTA V stress profile) and would have copied an adopted in-place file onto
itself. Verified live on GTA V: a second consecutive prepare produced a
3-line journal (only the real `readme.txt`/`ReadMe.txt` collision) instead of
153, and both probe journals cleaned back to 51 root files with `menyooStuff/`
removed. Probe journals, backup sets and scratch JSON were deleted. Unit test
covers identical and changed single-file roots. Tests 533 unit + 50 smoke;
clippy 0; gate 397.

The Play panel's **Preset remix** section can apply a `preset mix-plan` recipe:
a **recipe file** field plus **Apply recipe** reads the versioned document and
records each pick's settings in order through `mix_profile_preset_plan`, the
same engine the CLI and smoke tests exercise. A tick probe also confirmed the
incremental single-file behavior on GTA IV: a second consecutive
`prepare-run` journaled only 6 state lines (4 copies across the two genuine
`handling.dat`/`hud.dat` conflicts) instead of 34; both probe journals and
backup sets were cleaned up. Tests 533 unit + 50 smoke; clippy 0; gate 397.

`plan-run` stopped counting files a run never copies: review-blocked packages,
bootstrap roots, runtime-layer file names inside ordinary roots, and adapter
save files are excluded from planned totals and overwrite detection and are
reported as separate `review_blocked_files`, `runtime_files` and `save_files`
counters. The predicates are the copy engine's own, so preview and
materialization cannot drift. Real evidence: GTA IV 763 → 21 planned (742
review-held), GTA V 78 → 77 (1 runtime DLL inside an ordinary root), SA 2,999
planned with 8 runtime files and 1,129 review-held. Unit test covers all four
classes. Tests 534 unit + 50 smoke; clippy 0; gate 397.

`plan-run --check-identical` reports what a repeat run would actually skip or
replace: destinations whose bytes already match are counted as
`identical_files` (the copy engine skips them) and differing existing files as
`existing_files` (backed up and replaced), using the same
`destination_is_identical` predicate as materialization. Without the flag the
counters stay zero so an unverified destination is never called identical.
Real evidence on the materialized GTA V stress profile: planned 1, identical
76, existing 1, runtime 1; cleanup restored the root to 51 files and the probe
journal/backup set were removed. A fixture-name collision between two unit
tests (same temp prefix) surfaced under parallel execution and was fixed by
making the new test's prefix distinct. Tests 535 unit + 50 smoke; clippy 0;
gate 397.

The loop brief was expanded (Steam/Workshop games management, Special K,
first-class online vs single-player profile isolation, diagnostics, foreign
list ownership, XVPE extraction boundaries, the conflict hierarchy, a
consolidation cadence and per-game completion gates) after the owner's review
of the package-manager/XVPE relationship. The new workstreams are recorded in
`docs/plans/expanded-scope-2.md`, with GTA/SR completion ordering unchanged and
safety rules made explicit: no anti-cheat or multiplayer bypass, fail closed
when an offline launch is not verified, and prefer authoritative external state
over duplicated records. No code change this tick; verification of Steam,
Special K and per-game offline-launch facts is the first work for their
respective slices, and the owner-gated items from `stress-test.md` remain
blocked. Tests 535 unit + 50 smoke; clippy 0; gate 397.

First-class online/single-player profile isolation landed (G2 first slice).
`profile-online <profile> <single-player|online|unspecified>` stores an
`online_policy` profile extra; both managed launch paths (CLI `prepare-run
--launch` and the UI launch action) call `online_launch_gate` before
materializing. A single-player profile on a game with online services gets the
adapter's verified offline arguments or a refusal; never a network block or
anti-cheat manipulation. Adapter facts: GTA V `-scofflineonly` (Rockstar
support documents offline mode and the command-line list), IV and Saints Row
have no verified switch (refuse), vanilla SA declares no online services.
Unspecified/online profiles behave as before, so existing stress fixtures are
unaffected. Unit tests cover policy round-trip (other extras preserved), the
refusal, verified arguments and the no-online-services case. Tests 539 unit +
50 smoke; clippy 0; gate 397.

Online-policy usability: the profile launch settings panel now shows the
declared policy with Single-player / Online / Clear buttons, and preflight
warns before a run — GTA V profiles state that managed launches add
`-scofflineonly` and a manual launch must add it too; IV/Saints Row profiles
state that managed launches are refused and manual launch must stay offline.
Verified on the real GTA V and GTA IV stress profiles by setting
single-player, reading the warnings, and clearing the policy again. Unit test
covers both warning shapes from adapter facts. Tests 540 unit + 50 smoke;
clippy 0; gate 397.

Steam integration began read-only (G1 first slice): `steam status [--json]`
reads each registered install's Steam library and `appmanifest_<appid>.acf`,
reporting app id, manifest name, StateFlags and the installed workshop item
count from `steamapps/workshop/content/<appid>`. Steam remains the owner of
this state; the manager stores none of it. Nested roots resolve through the
common folder (GTA IV), and non-Steam roots are reported honestly. Verified on
the real libraries: GTA IV 12210, SA 12120, SR2 9480, SR3 Remastered 978300,
all installed, zero workshop items. VDF/ACF parsing ignores nested blocks so
`UserConfig`/`InstalledDepots` keys cannot overwrite app fields. Tests 543
unit + 50 smoke; clippy 0; gate 397.

The mod-development loop gained a file-level drift view: `dev-link` records a
size+mtime fingerprint per file, and `dev-status` lists changed, added and
removed paths since linking (text caps each list; JSON carries all). Legacy
manifests without fingerprints (the adopted RoSA folder, older links) report no
file-level diff instead of inventing one, and deployment still compares content
bytes. Unit test covers a clean link, an edit, an addition and a deletion; the
real SA `dev-status` still reports the adopted RoSA folder with counts and no
false drift. Tests 544 unit + 50 smoke; clippy 0; gate 397.

Special K integration began read-only (G3 first slice): `sk status [--root
dir] [--json]` probes the Special K install, reads `Global/blacklist.ini`,
`Global/whitelist.ini` and `Profiles/`, and matches registered installs by
normalized game path plus Steam manifest/common-folder names. Real evidence:
Special K at `C:\Program Files\Special K` with 9 blacklist entries, 1
whitelist entry and 72 game profiles; GTA IV and Saints Row 2 are blacklisted,
GTA SA and SR3 Remastered have profiles, GTA IV has none (it never ran under
SK). No injection or SK config was changed. Tests 546 unit + 50 smoke;
clippy 0; gate 397.

Consolidation pass (cadence item): destination layout now has one owner.
`install_root_relative`/`install_root_destination` in the copy engine encode
the rule shared by `plan-run` and materialization — a folder root mirrors the
file's relative path, a single-file root keeps its name in the target folder —
and both `apply_copy_file`/`apply_single_file_with_journal` and `run_plan` call
it. The preview's duplicate `planned_destination` is gone, so the F88 class of
plan/materialize drift cannot reappear. The single-file flag is decided once
per root, avoiding a per-file stat in the hot copy loop. Real plans are
byte-identical after the change: GTA V 77 files / 26,416,611 bytes / 1 runtime,
SA 2,999 / 3,701,993,011 / 8 runtime / 1,129 review-held. Unit test pins both
layout shapes. Tests 547 unit + 50 smoke; clippy 0; gate 397.

Special K log diagnosis (G3 second slice): `sk logs [--root dir] [--json]`
lists each registered game's SK profile `logs/` inventory (name, bytes,
modification time) and the last non-empty `crash.log` lines, stripping the
UTF-8 BOM SK writes and refusing to read logs over 1 MiB (named only). Real SA
evidence: six logs including `SpecialK.log`, `crash.log`, `game_output.log`
and `modules.log`; the crash tail reports SK's own missing-debug-symbol
warning. Read-only; tests cover inventory and tail. Tests 548 unit + 50 smoke;
clippy 0; gate 397.

`dev-status --refresh` re-baselines local packages: counts, bytes and
fingerprints are rewritten from the current working folder, so a deploy is
followed by a meaningful diff again, and legacy manifests (such as the adopted
RoSA folder) upgrade to fingerprint-aware ones without touching the live files.
Verified on the real SA stress profile (refreshed 1 package, then "files:
unchanged since link" at 124 files). Unit tests cover both a legacy manifest
and a dev link after edits. Tests 548 unit + 50 smoke; clippy 0; gate 397.

Support bundles landed (G4 first slice): `support-bundle --output <folder>
[--json]` writes `state.json`, `doctor.json`, `environment.json` (manager
version, game root, adapter, online policy, Steam facts, Special K status when
installed, journal inventory), `logs.txt` (last 200 manager-log lines) and a
README, with no mod sources copied and no game state changed. Real SA evidence:
65 mods, 1 conflict, 8 preflight blockers, 13 warnings, doctor 0/0/6, 9
retained journals, Steam and Special K facts present. Unit test covers file
set and JSON parsing. Tests 549 unit + 50 smoke; clippy 0; gate 397.

Doctor now integrates the surrounding tools (G4 diagnostic slice): Steam
`StateFlags` without the installed bit is a warning, a Steam-library root
without a matching appmanifest is an info, and a Special K blacklist match is
an info naming the entries. Real evidence: GTA IV doctor reports "Special K
blacklists this game" for `common\Grand Theft Auto IV`; SA (fully installed,
not blacklisted) gains no new finding, and the SA doctor stays 0/0 with 6
infos. Unit test covers both findings and the clean cases. Tests 550 unit + 50
smoke; clippy 0; gate 397.

Steam workshop inventory landed (G1): `steam workshop <app-id|instance-id>
[--library dir] [--json]` parses the `WorkshopItemsInstalled` block of
`appworkshop_<appid>.acf` (id, size, update time, manifest), marks downloaded
content folders and totals bytes; a registered instance resolves its own app
id/library, while a numeric app id works with `--library`. Real evidence:
Civilization VI 80 items / 13.8 GB (all downloaded); GTA V 0 items. Nothing is
imported yet. Tests 552 unit + 50 smoke; clippy 0; gate 397.

The per-game completion gate from the project review is now measured:
`report gate [profile] [--json] [--output path]` reports inventory/review,
manual requirements, runtime/bootstrap roots, preflight, declared
dependencies, file conflicts, deploy/restore evidence and save policy with
`ok`/`attention`/`blocked`/`unknown` statuses, and names owner-only items
(sessions, fixtures, unsupported functionality) as `manual` rather than
inventing a verdict. Real SA stress-profile result: 65 enabled mods (6 awaiting
review), 44 manual steps, 6 bootstrap roots, 8 preflight blockers, 1 conflict,
no recorded run, snapshot saves → 2 ok, 4 attention, 1 blocked, 3 manual, 1
unknown. Unit test covers the measured statuses; the report handler moved to
part_01 to keep part_04 under the 1500-line gate. Tests 553 unit + 50 smoke;
clippy 0; gate 397.

Support bundles now embed the measured completion gate (`gate.json`), so one
read-only folder carries state, doctor findings, the gate checklist,
environment facts and the log tail. Gate summaries were refreshed for all five
stress fixtures (SA/IV 2 ok 4 attention 1 blocked; V 3/3/1; SR2 5/2/0; SR3
6/1/0, with 3 manual and 1 unknown each) and recorded in the new
`docs/plans/coverage.md`, which points at `stress-test.md` for the package
inventory and states that deploy/restore is `unknown` until a recorded run
exists. Verified by writing and reading a real bundle on SA. Tests 553 unit +
50 smoke; clippy 0; gate 397.

Consolidation pass: the mapping from Steam status rows to Special K's
profile-matching names has one owner (`steam_instance_names`) instead of three
copies in doctor, the support bundle and the `sk` command. No behavior change:
`sk status` still resolves SA/SR3 profiles and the IV/SR2 blacklist, doctor and
bundles are unchanged, and the full suite/gate are unaffected. Tests 553 unit +
50 smoke; clippy 0; gate 397.

Deploy/restore provenance landed: every successful materialization records a
`prepared` event and every successful rollback (cleanup-run, launch rollback or
failed-materialization rollback) records `rolled-back`, paired by a case-folded
journal identity in `state/deploy-history.jsonl` (capped at 500 lines). The
completion gate now uses that evidence: paired → ok, still materialized →
attention, none → unknown; support bundles include the history. Live SA
evidence: prepare-run + cleanup-run recorded both events and the gate flipped
deploy/restore to ok; the probe journal was removed and the install verified
intact. Gate snapshot updated in `coverage.md`. Tests 554 unit + 50 smoke;
clippy 0; gate 397.

Live deploy/restore verification completed for the four remaining stress
installs (GTA IV, GTA V, Saints Row 2, Saints Row 3): each was prepared with
`--force --no-save-backup`, its journal cleaned up, and the paired deploy
history recorded. All five gates now read deploy/restore `ok` with zero
`unknown`; GTA V's root returned to 51 files and every executable is present.
Probe journals and backup sets were removed. `coverage.md` refreshed: SA
3/4/1/3/0, IV 3/4/1/3/0, V 4/3/1/3/0, SR2 6/2/0/3/0, SR3 7/1/0/3/0
(ok/attention/blocked/manual/unknown). No code change; tests remain 554 unit +
50 smoke; clippy 0; gate 397.

Asset-family conflict reporting (G8 semantic slice): `conflicts --assets
[--json]` groups contested targets by the adapter's declared family, reusing
`GameAdapterId::asset_family` so the report has no game-specific branches. Real
SA result: 0 contested asset targets (its one conflict is the `alsoft.ini`
config), reported honestly; unit test covers `txd`/`dff` grouping and the
unknown-adapter case. Tests 555 unit + 50 smoke; clippy 0; gate 397.

Runtime installation plan landed: `bootstrap-plan [profile] [--json]` lists
every file a run refuses to copy — bootstrap roots, loader/proxy DLLs and the
game executable inside ordinary roots — with source, game-relative
destination, existence and byte-identity. Real evidence: SA 8 files (7 present,
4 identical, 1 missing at `modloader/…/d3d9.dll`; modloader.asi has two
providers), GTA IV 6 FusionFix/ENB DLLs all present with two of three d3d9
providers identical. Read-only; nothing was installed. Unit test covers
bootstrap-root files, identical and missing destinations. Tests 556 unit + 50
smoke; clippy 0; gate 397.

Consolidation pass: presentation left the CLI for the modules that own the
data. `render_steam_status`, `render_workshop_inventory`,
`render_special_k_status` and `render_special_k_logs` now format their
reports, and the `steam`/`sk` handlers only parse arguments, emit JSON or print
the rendered text. Real `sk status`, `sk logs` and `steam workshop` output is
byte-for-byte what it was; the CLI parts regained ~85 lines for future
commands. Tests 556 unit + 50 smoke; clippy 0; gate 397.

Runtime layer installation landed: `bootstrap-install <mod-id> [--dry-run]`
installs one mod's bootstrap roots under the run lock, backing up existing
destinations into `state/bootstrap-backups/<id>/` and recording each installed
file's SHA-256 in a manifest; `bootstrap-uninstall` restores backups or removes
created files and refuses when a destination changed or went missing. The game
executable/launcher names are always skipped, copies are staged atomically, and
a mid-install failure rolls completed files back. Unit tests cover new-file
install/uninstall, overwrite/restore, changed-after-install refusal and the
executable/identical cases. Real dry-runs: SA Silent's ASI Loader would
overwrite `vorbisFile.dll` (backup) with `vorbisHooked.dll` unchanged; IV
FusionFix 5.1.2 is already identical. No live runtime was installed. Tests 560
unit + 50 smoke; clippy 0; gate 397.

The completion gate's runtime item is now measured from `bootstrap-plan`
instead of counting roots: it reports files, present/identical/differing and
missing, with missing destinations as evidence. Real evidence: SA 8 files, 7
present (4 identical, 3 differing), 1 missing
(`modloader/100_1604209571_ethmods_graphics_preset/d3d9.dll`) → attention; GTA
IV 6 files, all present (4 identical, 2 differing) → ok. Gate summaries are
unchanged because the condition was already surfaced, but it now says exactly
what is missing and where. Tests 560 unit + 50 smoke; clippy 0; gate 397.

Doctor now reports missing runtime layers for the active profile: it measures
the bootstrap plan and raises `runtime-layer-missing` (warning) with each
missing destination and provider plus the `bootstrap-plan`/`bootstrap-install`
fix; an installed identical file clears it. Real evidence: SA doctor warns
about the missing `modloader/100_1604209571_ethmods_graphics_preset/d3d9.dll`
from `1604209571_ethmods_graphics_preset`; GTA IV (all six runtime files
present) stays clean. Unit test covers missing → installed. Tests 561 unit +
50 smoke; clippy 0; gate 397.

Runtime guidance now points at the measured commands: preflight's bootstrap
warning names `bootstrap-plan <profile>` and `bootstrap-install <mod-id>`
instead of only saying "install explicitly", and the support bundle's
environment includes the active profile's bootstrap plan (files, present,
identical, missing). Real SA evidence: preflight warnings for ModLoader and the
Essentials Pack carry the commands, and the bundle reports 8 runtime files with
1 missing. Tests 562 unit + 50 smoke; clippy 0; gate 397.

Consolidation pass: `bootstrap-plan` and `bootstrap-install` now share one
enumeration (`plan_bootstrap_files`), so they cannot disagree about which
runtime files exist, where they land, or which are installable; the install
command filters the same plan for game executables instead of re-walking roots.
Plan entries gain an `installable` flag. Real behavior unchanged: SA plan still
8 files / 1 missing and the Silent's ASI Loader dry run still reports one
overwrite plus one unchanged. Tests 562 unit + 50 smoke; clippy 0; gate 397.

Bootstrap installation provenance is now inspectable: `bootstrap-status
[--json]` lists every recorded install and whether each file is unchanged,
changed or missing; doctor raises `bootstrap-install-drift` (warning, with the
reinstall/uninstall remedy) when a recorded file no longer matches, and support
bundles include the install list. Unit tests cover unchanged → changed →
missing and the doctor finding. Real installs currently have none recorded, so
the status is an honest empty list. A flaky fixture cleanup in the bootstrap
plan test (Windows DirectoryNotEmpty while a hash entry finalized) was made
retry-tolerant. Tests 564 unit + 50 smoke; clippy 0; gate 397.

Failure-injection coverage added for the copy path: a profile run whose second
destination is read-only fails mid-copy, and the test proves the journal
recorded the attempted copy, the earlier overwritten file was restored byte for
byte, the read-only original is untouched, and no `.sa-tmp` staging file
remains. This exercises the failure→rollback path rather than only the happy
run. No product change; tests 565 unit + 50 smoke; clippy 0; gate 397.

Failure injection now covers the runtime installer too: a bootstrap install
whose second destination is read-only fails mid-install, and the install rolls
back the earlier overwritten file, removes its backup folder, leaves no
manifest and no `.sa-tmp` staging file; the read-only original is untouched.
The error path now deletes the partially used backup directory as part of that
rollback. Unit test uses a read-only destination to force the failure. Tests 566
unit + 50 smoke; clippy 0; gate 397.

Bootstrap installs now enforce explicit ownership: installing a second
provider whose files overlap a recorded install is refused with the owning mod
id, so two runtime packages cannot silently trade a loader DLL; the user
uninstalls the recorded provider first (the guard applies to dry runs too).
Unit test installs one provider, is refused for a second with the same
destination, then succeeds after uninstall. Tests 567 unit + 50 smoke; clippy 0;
gate 397.

`profiles` no longer lists obsolete header-only `.profile` files: the real SA
state had `default.profile`/`vanilla-plus.profile` beside their JSON profiles,
so both names appeared twice and two listed names could not be loaded by any
command. Listing now includes only `.json` profiles and reports the ignored
legacy count. Unit test covers shadowed and legacy-only headers. Tests 568 unit
+ 50 smoke; clippy 0; gate 397.

`games` with no `--roots` now scans the folders of every registered install as
well as the last-used one, so the listing matches what the manager actually
manages instead of only the most recent instance. Real evidence: with four
registered installs, `games --json` moved from 1 to 4 entries (GTA IV, SA, SR2,
SR3 Remastered). A pure `discovery_roots` helper de-duplicates shared common
folders case-insensitively; unit test covers the shared-folder case. Tests 569
unit + 50 smoke; clippy 0; gate 397.

Doctor no longer reports the same missing runtime file twice. Adapter findings
are appended before the runtime-layer and bootstrap checks run, and the
runtime-layer warning now skips a missing file whose name another finding's
title, detail or evidence already names; the warning's count and evidence are
built from the uncovered files only. Real evidence: GTA V's doctor shows the
adapter's missing `dinput8.dll` warning without the duplicate runtime warning,
while SA still raises the runtime warning for the ethmods `d3d9.dll` no other
finding names. Unit test seeds an adapter finding for the fixture's file and
asserts no runtime-layer finding is added. Tests 569 unit + 50 smoke; clippy 0;
gate 397.

MO2 modlist import now follows Mod Organizer 2's own parser instead of a
guess. Reading `modlist.txt` from MO2's `src/profile.cpp`: `-` is disabled,
`+` and `*` are enabled (the star marks a mod MO2 treats as foreign),
an unprefixed line is an enabled mod name, separators are ordinary entries
with no special syntax, and a UTF-8 BOM is not stripped by MO2 (community
copies carry one anyway). The shared `parse_import_entries` used by
`load-order --import-list --mo2` had skipped `*` lines and treated unprefixed
lines as carrying no activation marker, and a BOM defeated both the header
comment and the markers. It now strips the BOM and parses both cases as MO2
does, so activation is carried for foreign mods and the whole list imports;
the parser test uses a BOM, CRLF, a star entry and an unprefixed entry.
Tests 569 unit + 50 smoke; clippy 0; gate 397.

Foreign state no longer reads an MO2 modlist as an empty Fluffy `installed.ini`.
`foreign state`/`foreign diff` now refuse a file whose first content line is
MO2's `+`/`-`/`*` marker and name the command that does read it:
`load-order <profile> --import-list <path> --mo2 --apply-activation`. Real CLI
evidence: a synthetic `modlist.txt` exits with the usage error naming that
command, while the real Fluffy DMC5 `installed.ini` still lists its six mods
(433 files). The `installed.ini` parser also drops a UTF-8 BOM, which would
otherwise attach to the first `[Section]` header; both cases have unit tests.

The doctor runtime-file test's intermittent failure was its own cleanup:
Windows occasionally returns DirectoryNotEmpty from `remove_dir_all` while a
just-read fixture finalizes. It now retries like the other fixture cleanups
instead of asserting once. Ten consecutive unit-suite runs passed. Tests 571
unit + 50 smoke; clippy 0; gate 397.

Readme source inference now resolves a bare folder name relative to the readme
that says it. The real Proper Fixes package ships `Proper Fixes/` at its root
and same-named folders inside option variants; its root readme line 14
("Extract the folder \"Proper Fixes\" to your ModLoader folder") previously
auto-proposed an option variant because inference preferred the longest
candidate path. A written-out multi-segment path still wins by specificity, but
a bare or quoted name now prefers the folder beside the readme, and several
same-named folders with no readme-relative match yield `unknown source` rather
than a guess. Fresh `analyze` evidence: the line now resolves `Proper Fixes ->
modloader` at 97%, unchanged optionals behavior. The three regression tests
live in `part_04_tests_01.rs` to keep the include part under the 1500-line
trigger. Tests 574 unit + 50 smoke; clippy 0; gate 397.

Runtime-layer destinations now follow the Windows loader: `plan_bootstrap_files`
places every loader-proxy DLL or game executable at the game root (its basename)
even when its install root maps into `modloader/<mod>/`, and the plan's reason
says so. Real evidence: SA's Ethmods ENB preset previously reported its
`d3d9.dll` missing under `modloader/100_…/`, which the game can never load; the
plan now reads `d3d9.dll [missing] <- …\-Main\d3d9.dll`. IV FusionFix and GTA V
ScriptHookV entries are unchanged. Because bootstrap-plan, bootstrap-install,
bootstrap-status, doctor, the completion gate and support bundles all share the
planner, they agree on the corrected destination. The ENB package's non-proxy
files are still routed elsewhere; that classification review remains open and
is recorded as the next step. Tests 575 unit + 50 smoke; clippy 0; gate 397.

Readme-driven folder placement now survives quoting, lossy decoding and
line normalization. The real Ethmods ENB preset says `Copy the contents the
"-Main" in your GTA San Andreas`; the folder name was wrapped in quote/replacement
characters, the normalizer turned `-Main` into `main`, one-word candidates
matched as substrings (`Mod` inside `modloader`), and the game's display name
was not recognized as its install folder. Tokens now match after trimming edge
punctuation, candidate names are compared as words, one-word paths are whole
tokens only, and the detected install's display-name aliases name the game
root. A high-confidence sentence placing a loader-mirrored folder at the game
root collapses that folder's file-level candidates into one whole-folder root
(proxy DLLs stay runtime, F95). Real evidence: re-import with `--refresh-roots`
gave SA's ethmods one root `-Main -> . (asi)`, manual payloads 42 → 1, and
`plan-run` shows `-Main -> . (asi): 44 file(s), 4.7 MB`; `bootstrap-plan` still
puts `d3d9.dll` at the root. Profile entry and `review: auto` preserved. Code
moved to `part_03.rs` to keep `part_01.rs` under the 1500-line trigger. Tests
578 unit + 50 smoke; clippy 0; gate 397.

Readme source attribution now prefers the payload over the destination when
both are bare names in one line. Real Vehicle Sounds II's readme says `Put "GTA
VEHICLE SOUNDS" to "modloader" folder`; the package also ships a wrapper folder
literally named `to modloader`, so the beside-readme preference reported the
wrapper as the source. A longest-name rule was rejected because the SkyGfx
fixture's paragraph mentions `SkyGfx` and `skygfx.asi` and would lose its
one-folder root. Bare-name matches are now ranked by where the name first
appears in the normalized line; ties use the beside-readme rule. Real evidence:
`analyze` reports `to modloader/GTA VEHICLE SOUNDS`, SkyGfx still plans one
root, and Ethmods is unchanged. Recorded but not fixed: a recommendation line
in `proper_vehicles_retex` inherits its paragraph's copy verb and is recorded
as a duplicate 97% instruction with the wrong evidence line; requiring the
line itself to carry the verb (while keeping wrapped-line support) is next.
Tests 579 unit + 50 smoke; clippy 0; gate 397.

Readme URLs are no longer read as install destinations. `proper_vehicles_retex`
line 23 ("it is recommended to decrease this folder priority if you want to
install new vehicles") was recorded as a 97% copy from `ECG - VehicleTXD` to
`modloader`; the destination came from the next line's MixMods tutorial URL,
which paragraph context includes. `normalize_readme_line` now drops whole
`http://`/`https://`/`www.` tokens before instruction matching, so a link's
words cannot name a target; the raw line stays as evidence. Real evidence: the
line is now 47% with no source/target, while the actual install sentence still
resolves `Proper Vehicles Retex -> modloader` at 97%; Proper Fixes and Ethmods
are unchanged. This corrects F97's recorded guess (the verb was on the line;
the target came from the URL). Tests 581 unit + 50 smoke; clippy 0; gate 397.

Import gained a preview: `import <package> --dry-run` analyzes the package,
applies the same refusals and plan builder as a real import, prints the
operations/notes/warnings and writes nothing — no extraction, mod.json,
profile edit or state directory. Real import and preview share one
`prepare_import`, so adoption with `--refresh-roots` cannot differ from what
the preview showed. The first real dry run (Ethmods-shaped fixture against the
SA stress profile) also exposed a false conflicting-destination warning: two
kinds can name the same root (ASI vs direct-managed at the game root), so
confirmation now compares the destination root rather than the kind label; the
plan reports "readme instruction confirms package layout" and keeps the
readme notes. The stress profile file was byte-identical before and after the
dry run, and the unit test asserts no state directory is created. Tests 582
unit + 50 smoke; clippy 0; gate 397.

The import dry run enabled a corpus audit: all 48 SA packages with modloader
roots were previewed without writing. Two real misplacements surfaced and were
fixed. (1) SkyGfx Extended's ORIGINAL readme is one unbroken paragraph, and a
line about placing ASI/ini files borrowed the target `data` from a distant
colorcycle sentence, planning the whole folder into `data/` at 97%; source and
target inference now use the paragraph only for short installation blocks
(≤400 normalized characters), otherwise the line plus a wrapped continuation.
The preview now plans `SkyGfx -> modloader/100_sa_skygfx_extended` as the
author wrote, and the compact two-line CLEO fixture still fuses. (2) Mod
Loader's `.data/CHANGELOG.md` produced a 97% copy of the whole `modloader`
folder to `CLEO/` from a changelog sentence; changelog/release-notes/history
documents are now excluded from instruction parsing. The preview no longer
contains that operation. No roots were refreshed — the other 33 preview
differences are planner-version drift requiring per-package review; recorded
next steps include the Mod Loader's own ASI bootstrap placement and generic
usage prose. Tests 584 unit + 50 smoke; clippy 0; gate 397.

The ModLoader ASI is now runtime layer at the game root. `modloader.asi` had
matched the detector's "`.asi` path contains modloader" content rule before the
loader-proxy rule, so the Mod Loader package previewed `modloader.asi ->
modloader/100_…` — a loader the ASI loader cannot find before the loader tree
exists. The file is now in the runtime loader list, and the runtime-layer
detector runs first; nested mod ASIs are unaffected because only the exact
loader file name matches. Real evidence: the Mod Loader dry run reads
`modloader.asi -> <game root>, kind: bootstrap` plus `modloader/.data ->
modloader/100_…`; SA Essentials puts `modloader.asi`/`vorbisFile.dll`/
`vorbisHooked.dll` at the root. Detector and analysis tests cover the placement.
Tests 585 unit + 50 smoke; clippy 0; gate 397.

Loader usage prose no longer parses as install instructions. Mod Loader's
readmes (and their `.data` copies, both languages) say things like "To install
a mod in Mod Loader…", "The usage is simple…" and "an easy way to install and
uninstall your modifications"; each became a 97% copy from `modloader` to
`modloader`. `has_generic_install_guidance` now recognizes those usage forms
("install and uninstall", "instalar e desinstalar", "install a mod", "instalar
um mod", "usage is simple", "deseja instalar"). Real evidence: the Mod Loader
analysis now reports only the two real placement sentences (line 17 at 97%,
line 23 at 78%), and Proper Fixes/Ethmods are unchanged. Line 17's target label
is still `modloader` because the source folder's name trips the loader-word
target rule before "into your game directory"; the plan skips it as less
specific, so it is an insight label only, recorded as a refinement. Tests 586
unit + 50 smoke; clippy 0; gate 397.

Corrected F102's open question and fixed a real misplacement. Line 17's target
`modloader` ("extract modloader folder into your game directory") is right: the
folder keeps its name under the root, and `.` would flatten it; the attempted
target-precedence rule broke the CLEO fixture and was reverted, with the
loader-usage test now pinning the target. The audit then found HD CJ's
"Drag and drop "models,anim,data" folders into your GTA SA directory": one
sentence with three sources had been parsed as `models -> data`, a 224 MB
install into the wrong folder. A line naming several asset folders now records
a review-only instruction with no source/target (60%, "the sentence names 3
asset folders; map each folder explicitly"), and the plan falls back to the
package layout instead. Expanding such sentences into one root per folder is
recorded as the next step. Tests 587 unit + 50 smoke; clippy 0; gate 397.

Readme sentences that name several asset folders now expand into one root per
folder. HD CJ's "Drag and drop "models,anim,data" folders into your GTA SA
directory" produces three 97% instructions and a plan of `models -> models`,
`data -> data`, `anim -> anim` (224.2 MB, 48.8 KB, 2.2 MB) instead of the
`models -> data` misplacement. A loader word in the sentence applies to every
folder; a game-root phrase keeps each folder's own name; an unreadable
destination stays review-only. Each source resolves against the package's
candidate paths (beside the readme first, then shallowest), and if any named
folder is missing from the package the whole expansion is abandoned in favor
of the F103 review-only line, so a partial list never silently drops files.
Unlisted content (HD CJ's `text/american.gxt`, attached saves) stays manual.
The collector's line loop moved into `readme_document_instructions` to stay
under the nesting limit. Tests 588 unit + 50 smoke; clippy 0; gate 397.

Superseded readmes can no longer override the current install layout. Enterable
Hidden Interiors' `Readme (original).txt` named a folder ("GTA San Andreas")
that exists only in the old layout and told the reader to run `INSTALL -
EHI.bat`; both parsed at 97% and split the package to root + CLEO, while the
current readme says the folder belongs in ModLoader. A quoted folder name must
now exist in the package or the sentence is review-only (quoted names after a
destination preposition are destinations, not sources), and a run-a-batch/
script line is a manual step, never a copy. Real evidence: the package's
preview is one operation, `Enterable Hidden Interiors ->
modloader/100_enterable_hidden_interiors`, with one 97% instruction; the stale
sentences are 60% review-only or absent. Vehicle Sounds and SkyGfx parsing is
unchanged. Quoted-folder recognition covers English "folder"/"directory" only;
Portuguese `pasta` is recorded as a boundary. The stale test moved into
`part_04.rs` to keep the test parts under 1500 lines. Tests 590 unit + 50
smoke; clippy 0; gate 397.

`import --dry-run` now says whether its plan matches the stored mod.json. After
printing the plan it reads `state/mods/<id>/mod.json`, normalizes sources and
game-relative targets (case-folded, forward slashes), and prints `roots: match
the stored config`, `roots: new package`, or added/removed/changed entries.
Real evidence: Mod Loader reports a match; Enterable Hidden Interiors reports
`modloader/enterable hidden interiors => modloader/100_enterable_hidden_interiors`;
HD CJ reports the three added folder roots (models/data/anim) and the removed
whole-package root, exactly the F104 expansion. Unit tests cover the drift
categories and normalization; nothing is written and no roots were refreshed.
Tests 592 unit + 50 smoke; clippy 0; gate 397.

An "(old)" folder is now a selectable option, not default content. Combat
Improvement and Melee Overhaul ships its current payload plus `(old)` (old
functions) and the readme calls the old folder optional; the preview had
planned both into the same ModLoader folder. A folder named exactly a
superseded word (`Old`, `(old)`, `Older`, `Previous`, `Outdated`, `Legacy`) is
now an option group: skipped by default, included with `--all-options`.
Versioned reference trees (`Old Versions`), backups, and longer names like
`Old Town Textures` keep their existing meaning. Real evidence: the default
dry run lists `(old)` under "skipped selectable options" with only the current
folder + CLEO planned; `--all-options` adds `(old)` as operation 3 to the same
ModLoader folder. Tests 593 unit + 50 smoke; clippy 0; gate 397.

A translation folder is now a selectable option, not default content. Myths
Maker's `(translation)` container (with `(en - default)` and `(pt-br)` CLEO
text folders) was planned into `CLEO/cleo_text`, creating language subfolders
CLEO does not read and mixing both languages. A folder named exactly
Translation/Translations/Localization/Localisation/Tradução/Traduções/
Traducao/Traducoes/Languages/Lang is now an option group: skipped by default,
selectable. Real evidence: the default dry run lists `(translation)` under
"skipped selectable options" and plans only the `Myths Maker` folder;
`--all-options` includes the translation operation. Recorded next step:
per-language roots that flatten each language directly into `cleo_text`.
Tests 594 unit + 50 smoke; clippy 0; gate 397.

Translation containers now split into per-language roots. A container with two
or more language folders becomes one option per language, and selecting a
language copies its files flat into `CLEO/cleo_text` instead of nesting a
language folder; the container leaves the option list. Single-child containers
keep the F108 behavior. Real evidence: Myths Maker's default dry run lists only
`(translation)/(en - default)` and `(translation)/(pt-br)` as options;
`--all-options` plans each to `CLEO/cleo_text` with one file and the note
"language folder of (translation)". A workspace test covers the split, the
default skip, and the flat selected destination. Helpers moved to part_03.rs
(part_04.rs is exactly 1500); misplaced import tests moved back inside their
test module. Tests 595 unit + 50 smoke; clippy 0; gate 397.

A readme's explicitly quoted base folder now outranks the shared-payload
alternative heuristic. ESRGAN Original Peds Vary's base pack and its
`(alt - bmydj v2)` variant share one file name, so both were marked
alternatives and the default plan installed only the 2-file `(chars)` pack —
not the 149-file base the readme instructs. When a package has exactly one
high-confidence Copy source and the sentence quotes that folder, the source is
removed from the option groups; prose choice lists (which quote nothing) keep
their alternatives (the existing prose-option test still passes). Real
evidence: the default dry run now plans the base pack (149 files) plus chars,
with the alt still a skipped option. Recorded next step: overlays selected
beside a base still lose their shared file because operations run in source
order; sorting overlays after their base is a future slice. Helpers moved to
part_03.rs; part_04.rs stays at 1500. Tests 595 unit + 50 smoke; clippy 0;
gate 397.

Selected overlays now copy after the pack they overlay. ESRGAN's
`(alt - bmydj v2)` sorts before `Original Peds Vary`, so with both selected the
base overwrote the alt's shared `bmydj.txd`; candidates in one target that
share destination-relative files and ship fewer files are now ordered after
the larger pack. Real evidence: the `--all-options` dry run plans the base,
chars, then the alt last. True alternatives with equal file counts keep their
existing order. A workspace test covers Base(3 files) vs Alt(2 files) sharing
one name. Tests 596 unit + 50 smoke; clippy 0; gate 397.

Option selection is now ancestry-aware: naming a container selects its subtree.
Improved Streaming's English tree (including its ASI) never installed under
`--all-options` because includes matched option paths exactly and the candidate
source was a child of `EN`; only the Portuguese tree installed because its path
was itself an option. The include check used for manifest roots, readme
operations, split operations and plan operations now accepts an include that is
the source or a parent of it. Real evidence: default still plans nothing (the
package is a language choice), while `--all-options` now plans the seven
English operations including `EN/Improved Streaming` plus the Portuguese trees.
A workspace test covers an EN/PT package, default-empty, and EN-only selection.
Tests 597 unit + 50 smoke; clippy 0; gate 397.

Selectively refreshed two stale stress configs after dry-run previews showed
only the old literal target (`modloader/<Name> modloader`) differed from the
planner. Enterable Hidden Interiors now targets
`modloader/100_enterable_hidden_interiors`; the fresh analysis classifies it as
an `img-pack`, so the shape change reset its review to `needs-review` (gate now
lists 7 awaiting review, correctly). ESRGAN Original Peds Vary now targets
`modloader/100_esrgan_original_peds_vary`, refreshed with an explicit exclusion
of `Original Peds Vary (chars)` to keep the profile's base-only intent. Both
dry runs now report `roots: match the stored config`; the profile keeps 65
entries with both mods enabled, reviews, and notes; plan-run shows 150 files
for the peds base and 0 for the review-blocked interiors package. No bulk
refresh was performed.

Two more stale stress roots were refreshed from pure-rename previews. Myths
Maker and Myths Maker Animals Pack changed only their ModLoader sandbox from
`modloader/<name>` to `modloader/100_<id>`, so `--refresh-roots` was safe:
dry runs now match, plan-run shows 254 and 396 files, both reviews remain auto,
the profile keeps 65 entries and load orders 18/19, and the SA gate summary is
unchanged. `ped_run_fix` was deliberately left alone: its package path is the
live adopted `modloader/Ped Run Fix` folder, and the previewed rename would
create a second sandbox instead of moving the live one. Other remaining drift
is content changes (added/removed roots), which require per-package review; no
bulk refresh was performed.

A confirmed author folder root now absorbs its own finer split. Combat
Improvement's readme says to extract the folder to ModLoader, but the plan kept
`…/CLEO -> CLEO/` beside the folder root; the "confirms package layout" path
only dropped same-source alternatives. The confirmed operation now drops
contained operations with a different destination and recomputes its file
count/bytes from the whole folder. Real evidence: the preview is one root with
7 files (was 6 + CLEO 1), refreshed, and the dry run now matches. The refresh's
fresh shape (`img-pack`) reset review to needs-review, so the SA gate lists 8
awaiting-review packages — the review policy, recorded. A workspace test covers
a folder with a CLEO subfolder collapsing to one root. Tests 598 unit + 50
smoke; clippy 0; gate 397.

A dry run no longer invites refreshing an adopted live folder. SkyGfx and Ped
Run Fix are packages whose path is a live folder inside the game; their previews
suggested a multi-root split, and following the refresh advice would have copied
the live folder into the library and duplicated it beside a new sandbox (plus
ASI/ini files at the root). When the previewed package path is inside the game
root, the dry run now prints a caution instead of the stored-root diff; archives
and library packages behave as before. Real evidence: both live previews show
the caution, while Myths Maker still reports a match. A unit test covers both
separator styles and an outside archive. Tests 599 unit + 50 smoke; clippy 0;
gate 397.

A dry run no longer suggests a refresh that would delete stored option roots
without saying so. PedSkills' EN/PT layout made the default preview skip the
stored English root; the drift report now prints "a refresh without the right
selection would remove the roots above" and the deepest include that keeps it
(`--include "EN"`). The ancestry-aware include check was also refined so a
language selection does not pull in nested settings variants: with `--include
EN`, PedSkills plans only `EN/PedSkills` (no `EN/(settings)/…`). The package was
refreshed with that include; stored source is `EN/PedSkills`, review stays auto,
the profile keeps 65 entries and load order 23, and the same dry run reports a
match. Tests 601 unit + 50 smoke; clippy 0; gate 397.

A language wrapper's files no longer block the author's named folder root. Real
Skybox's readme says to extract `Real Skybox` to ModLoader, but the detector
rooted its assets at the wrapper `EN` and its ASI at the game root, and the
readme was skipped as "less specific" because the wrapper operation is a parent
of the named folder. An overlapping operation now counts as part of the folder
when all its candidate files lie inside it; the folder root then absorbs all
overlapping operations and carries the full file count. Real evidence: with
`--include EN` the plan is one root `EN/Real Skybox -> modloader/100_real_skybox`
(5 files, 32.3 MB) with the readme evidence; refreshed, review auto, profile
65 entries/load 28, dry run matches. A workspace test covers the wrapper
layout. Tests 602 unit + 50 smoke; clippy 0; gate 397.

The dry-run drift report distinguishes a missing option selection from a real
plan change. Água com Repetição Perfeita's old whole-package root had no
selection that would keep it; the report now says "the removals are a plan
change, not a missing option; review them before refreshing" when no option
covers a removed root, and only prints `--include` suggestions when one does.
After review the package was refreshed: its stored root is now the single
`particle.txd` the readme names, under `modloader/100_agua_com_repeticao_perfeita_auto`,
review auto, profile 65 entries/load 2, dry run matches. The suggestion test
covers the no-option case. Tests 602 unit + 50 smoke; clippy 0; gate 397.

Refreshed three more stale stress plans. SA Wind Farm was a pure rename
(`modloader/wind farm` → `modloader/100_sa_wind_farm_mod`); its fresh shape is
`img-pack`, so the legacy none shape reset review to needs-review and the gate
now lists 9 awaiting-review packages. Praia Realista and Ragdoll Bullet Physics
are EN/PT language-choice packages; the default preview suggested
`--include "EN"`, and with that include each showed a single language folder
whose only drift was the target rename. Both were refreshed with EN, keep
`review: auto`, keep their profile entries (loads 25 and 27), and their dry
runs now match. Coverage updated to 9 awaiting review; remaining archive drifts
are content changes still under review.

Urbanize's "Extract the "CLEO" and "modloader" folders to your GTA SA folder"
is now read as two whole loader roots. Multi-folder expansion includes quoted
loader folders; a game-root phrase outranks a loader word that names a source;
confirmed folder roots absorb same-target splits (only deeper routes stay
split); and the author-source override covers every quoted, non-"or",
non-optional instructed source and removes descendant option groups. Real
evidence: the plan is `CLEO -> <game>/CLEO` (215 files, 7.9 MB) plus
`modloader -> modloader/100_sa_urbanize_12-25_final_1` (18 files, 6.1 MB) with
readme evidence, instead of `modloader -> CLEO` and flattened subfolders. The
package was not refreshed: the stored `(settings)/2- Medium (default)`
selection now classifies as a root-level ASI config, which needs a separate
config-follows-plugin review. Tests 604 unit + 50 smoke; clippy 0; gate 397.

Settings variants now mirror their loader tree. Urbanize's
`(settings)/2- Medium (default)/CLEO/Urbanize/Urbanize.ini` was treated as a
plugin config at the game root; it now copies the variant's `CLEO` folder to
`CLEO`, preserving `Urbanize/Urbanize.ini`, and the finished plan orders the
smaller same-target operation last so the chosen settings win over the base
tree. Real evidence: Urbanize (with its stored selection) plans CLEO (215
files), modloader (18), then the variant (1, last); refreshed, review auto,
shape modloader-archive-root, profile 65 entries/load 36, dry run matches.
Helpers moved to part_02/part_03 and import.rs trimmed to 1499 lines to stay
under the file-size trigger. Tests 605 unit + 50 smoke; clippy 0; gate 397.

Refreshed Real Vehicle Sounds II to include the executable replacement its
readme names. The stored plan only had the ModLoader sound pack; the new plan
adds `to SA folder/gta_sa.exe -> .`, so the shipped executable appears in the
runtime plan rather than vanishing. Review stays needs-review (shape
installer-payload), profile 65 entries/load 750, dry run matches. Runs still
never copy the exe; bootstrap-plan now lists 9 runtime files (8 present, 4
identical/4 differing, 1 missing d3d9.dll) and the gate agrees. Coverage
updated to 9 runtime files; installing the exe is owner-gated.

A parenthesized quality variant is now a selectable option. Santa Maria Pier
Extended's six-file "(low textures)" folder was installed over the main 57-file
pack at the same target, replacing high-res files by default; it is now marked
optional (fully parenthesized name plus a variant key) and appears under
"skipped selectable options". Refreshed for the target rename: review auto,
option recorded, profile 65 entries/load 33, dry run matches. A test covers
Main + "(low textures)" sharing a file name. The audit attributes the other
remaining plan differences to F121's author-folder collapse (Essentials,
Mod Loader, Proper Fixes, Silent's ASI Loader), the intentional ESRGAN chars
exclusion, F116 live-folder cautions, and language-selection prompts. Tests 606
unit + 50 smoke; clippy 0; gate 397.

Consolidated the readme quote scanners. Three functions had each grown their own
character scan over quoted spans — one returning all spans, one the spans
presented as sources (skipping a name after "to"), one the spans presented as
folders (requiring "folder"/"directory") — with two copies of the quote set and
the destination-preposition rule. They now share `quoted_span_ranges` and
`span_text` in part_02.rs, with `is_quote_character` and
`is_after_destination_preposition` beside them; the wrappers keep their exact
semantics. The move also rebalances the analysis parts (part_03 1371 lines,
part_04 1417, part_02 1154) under the 1500-line trigger. No behavior change:
all 606 unit + 50 smoke tests pass, clippy 0, gate 397, and real dry runs for
Real Skybox, PedSkills (with their includes) and Urbanize (with its settings
selection) still report `roots: match the stored config`.

Menyoo's cumulative install line kept its ASI but dropped the unquoted
`menyooStuff` folder, so the GTA V dry run reported the stored folder root as
removed. Multi-source expansion now also reads unquoted names from the package
tree (a named root file, or the folder an entry lives in), resolving against
every package folder rather than only detector candidates; a folder named only
as a file's prefix is still not a separate source. The Menyoo preview plans
both roots and matches the stored config. Regression test in detect_tests_01.
Tests 607 unit + 50 smoke; clippy 0; gate 397.

A readme that sends a folder into a game archive (`transfer files from anims
folder … pc/anim/anim.img`) was read as a copy to a literal path under the
archive, and the older stored root pointed at a nonexistent `anim` folder. Path
literals now come from the author's line (extensions survive, `//` spacers
tightened), an archive destination becomes a review-only instruction instead of
a loose copy, and archive-destination manual payloads claim whole named folders
(Rivers of Blood's three WADs, refreshed; roots empty, review auto, profile
kept). Tests 608 unit + 50 smoke; clippy 0; gate 397.

Stepwise OpenIV readmes now keep their step context: "Navigate to \common\data"
sets the destination for the next "into the folder" line (SupremacyArms'
Weapon Specs now installs to `common/data`, not a fuzzy `models`), and "Open
resident.rpf located in \pc\audio\Sfx" sets the archive for the next "into the
archive" line, whose named folder becomes OpenIV manual payloads. Archive
claims require a transfer verb, extensionless files are claimed by folder only,
and files a refined readme root drops are surfaced by the preview and kept as
manual steps. SupremacyArms refreshed (needs-review, profile kept, 1 root,
5 manual steps); tests 610 unit + 50 smoke; clippy 0; gate 397.

Refreshed the GTA V runtime/ASI mods after auditing them: AddonSpawner's
`AddonSpawner` folder now targets its own name instead of flattening to the
root, ExtendedCameraSettings gains its plugin-following config root, and
ScriptHookV no longer loses `dinput8.dll` when the readme refines the coarse
`bin` root — a refinement now rescues runtime-layer files as bootstrap roots,
so `bootstrap-plan` lists the loader again. NativeTrainer.asi stays a manual
step (optional sample; noted as a limitation). Tests 611 unit + 50 smoke;
clippy 0; gate 397.

Ran a stored-plan sweep over both GTA profiles (33 V, 37 IV). Four path-reading
rules came out of the audit: `>` separates readme paths; `folder called "X"`
names the destination folder; literal folder targets auto-apply while archive
destinations stay review-only naming the archive; and a quoted file is the
source when the matched folder is a destination segment (affinity breaks
TBoGT/TLAD name ties). A readme naming an `.oiv` is now a manual tool step, not
a folder copy. Refreshed Enzo, mvisiongt, map/radar and Realistic Handling &
Physics; sweeps now show 33/33 (V) and 36/37 (IV) match. `bullet_penetration`
is left untouched: its two editions are installed together because readme
edition wording is not yet an option; recorded for a general rule. Tests 613
unit + 50 smoke; clippy 0; gate 397.

Swept SR3 (2/2 match), SR2 (2/4) and SA (24/66). The SA sweep caught a safety
regression from literal path auto-apply: readme copies of `models/`, `data/`,
`anim/` were going over the vanilla trees. A readme copy of a game asset folder
now routes through the ModLoader adapter (`modloader/<package>/<folder>`); the
multi-folder test asserts that tree. SA's remaining differences are the known
prefix/language/live-folder classes; SR2's two drifts are recorded for audit.
A delegated analysis explained `bullet_penetration`: the subset-overlay rule
drops `Minimal Edition` (strict subset of `Main Files`) although the readme
presents it as an alternative; a marker-gated subset exemption is recorded as
the next unit, with counterexamples. Tests 613 unit + 50 smoke; clippy 0;
gate 397.

Fixed the editions bug the earlier analysis pinned: a strict-subset sibling is
an alternative, not an overlay, when its name marks an edition/version/variant
(Minimal Edition beside Main Files); Bonus/Patch/Upscaled subsets stay
overlays. Bullet Penetration now plans only Main Files, with Minimal Edition a
skipped selectable option, and was refreshed (review auto, profile kept,
options ["Minimal Edition"]). Re-sweeps show GTA V 33/33 and GTA IV 37/37
match. Tests 613 unit + 50 smoke; clippy 0; gate 397.

Conditional install lines are optional sources, not dependencies: the parser
requires a condition phrase, an install verb and a source resolved from that
line. ScriptHookV's NativeTrainer.asi is now `optional` (not a phantom
requirement), and Gentlemen of the Row's shaders fix no longer auto-copies
(3/4 SR2 plans match). Deferred, with audit evidence recorded: a first-class
conditional-copy action (condition + destination, default-off selectable), and
the full-mod-pack envelope/payload-root fix (depth-1 truncation plus ancestor
absorption). Tests 614 unit + 50 smoke; clippy 0; gate 397.

The full-mod-pack's source drift is fixed: the target-only readme fallback now
uses the common ancestor of the matched payload files instead of truncating
each to its top folder, so the envelope no longer absorbs the explicit
`GameFiles` root. SR2 plans now match 4/4; re-sweeps show GTA V 33/33, GTA IV
37/37, SA unchanged 24/66. A fixture covers the envelope/payload shape. The
conditional-copy action (condition + destination, default-off selectable) stays
deferred. Tests 615 unit + 50 smoke; clippy 0; gate 397.

Conditional copies are now first-class and default-off: the instruction keeps
source and destination (`ReadmeAction::ConditionalCopy`), the report lists
`conditional_sources`, the plan refuses them unless the profile includes the
source explicitly, and a selected one installs as an optional root. ScriptHookV
and Gentlemen of the Row verify both directions; all profile sweeps are
unchanged (V 33/33, IV 37/37, SR2 4/4, SA 24/66). Tests 615 unit + 50 smoke;
clippy 0; gate 397.

Consolidation pass: `path_is_under_folder` existed twice with different
case/normalization behavior (analysis and build). It now lives once in
`reporting::names` with normalized, case-insensitive semantics and both parts
use it; analysis part_02 drops to 1494 lines and build part_01 to 1444. No
behavior change: 615 unit + 50 smoke tests pass, clippy 0, gate 397, and the
profile sweeps are unchanged (V 33/33, IV 37/37, SR2 4/4, SA 24/66).

SA audit: HD CJ refreshed to the new ModLoader routing (models/data/anim under
`modloader/100_<id>/`; review and profile kept; dry run matches), taking SA to
25/66. Recorded an open question instead of guessing: Atmosphere Interface
Pack's `Enhance ParticleTXD.ini` sits beside CLEO scripts but has no detector
candidate and no install readme, so its destination (exe root vs script dir)
is left unrefreshed for a readme-backed rule.

Option selections now persist: plans write `included_options` into the mod
config, and a later dry run or re-import reuses that selection when no
`--include`/`--all-options` is given. The three language-selected SA mods
(PedSkills, Praia Realista, Improved Streaming) were refreshed with
`--include en` and now reproduce without flags; SA reaches 28/66, other
profiles unchanged (V 33/33, IV 37/37, SR2 4/4). Tests 617 unit + 50 smoke;
clippy 0; gate 397.

Applied the persisted option selection to the remaining SA option mods:
Ragdoll Bullet Physics and Real Skybox refreshed with `--include en`, SA
Urbanize with its medium-settings option. All three reproduce flaglessly,
reviews/profiles preserved; SA reaches 31/66. Remaining SA differences are the
recorded container/source-shape, live-folder, ini-destination and singleton
classes.

Readme source matching now compares compact names, so `"WheelDetach"` resolves
the package folder `Wheel Detach` (and its hyphen/space variants). Wheel Detach
was refreshed to `modloader/100_wheel_detach`; review and profiles kept; SA
reaches 32/66. No other profile changed (V 33/33, IV 37/37, SR2 4/4). Tests
618 unit + 50 smoke; clippy 0; gate 397.

Deletion guidance in a readme ("delete the originals in \"X/cleo/Myths\" and
install these") is no longer read as a copy destination; such sentences stay
below the auto threshold with a "deletion guidance" reason. Myths Maker Animals
keeps its ModLoader root and matches its stored plan without a refresh; SA
reaches 33/66, other profiles unchanged.

A readme sentence that resolves to the whole package no longer replaces the
specific roots the package layout resolved: when it overlaps them it is skipped
with a warning. Silent's ASI Loader now keeps its two DLL roots and `scripts`
root and matches the stored plan without refresh; SA reaches 34/66. Other
profiles unchanged. Tests 620 unit + 50 smoke; clippy 0; gate 397.

SA audit: refreshed Player Move Head, Proper Fixes (for RoSA Evolved) and SA
Soundize to the canonical `modloader/100_<id>` targets (reviews/profiles kept,
dry runs match). Recorded that four imports (Spiderfix, VehDeform1, EarShotMod,
LivelyTrailers) were imported from deleted `F:\build\...` staging folders and
cannot be re-verified; their library sources remain deployed. SA now matches
37/62 verifiable plans, with 4 library-only origins.

Refreshed HD Carl Johnson (its CJ HD folder now routes through ModLoader rather
than over the vanilla tree; needs-review kept) and ESRGAN Original Peds Vary
(the package now ships the mission-character `(chars)` folder named by its
readme; both roots load). SA matches 39/62 verifiable plans.

A copy of a loader container no longer nests a second ModLoader level: SA
sources whose payload sits under their own `modloader/<name>/` tree, or under a
folder named as a loader container with one named child, collapse to the named
folder. Prop Vehicles, Missing Lampposts and Real Vehicle Sounds match their
stored plans without refresh; an exact `modloader` source still installs the
whole tree. SA reaches 42/66 (42/62 verifiable); other profiles unchanged.

SA audit: NextGen Weapon Sounds refreshed to its collapsed loader root
(`To GTA Root Folder/modloader/EarShotMod/EarShot`, review auto, profiles kept).
Two plans deferred with evidence: HD Ten Green Bottles (nested HD/SD variant
siblings are not yet option groups, so the parent would install both) and
Immersive Weapons Pack (fresh plan empty, 324 files manual; refresh would
uninstall). SA matches 43/62 verifiable plans.

Choice wording in a readme now keeps the option groups inside an author-named
payload folder: HD Ten Green Bottles installs neither version by default (its
stored plan was empty) and `--include` on one version installs only that folder
into the loader root. The optional-payload build step plans selected option
subtrees instead of skipping the whole payload. SA reaches 44/66 (44/62
verifiable); other profiles unchanged. Tests 622 unit + 50 smoke; clippy 0;
gate 397.

Recorded the Immersive Weapons Pack root cause: deep Dual-Wield choice folders
inside its loader payload make `is_optional_source` treat the whole payload as
optional, so the fresh plan has no operations (324 files manual). The design is
an option-aware decomposition (install non-option subtrees plus selected option
folders), distinguished from a readme that presents the versions as the whole
choice. The mod is left unrefreshed.

Payloads that contain option folders are decomposed: non-option subtrees and
direct files install, selected option folders are included, and payload-variant
options (HD/SD) keep the whole-choice behaviour. Immersive Weapons Pack
refreshed (root ASI/mp3 plus nine loader subtrees, Dual-Wield options excluded;
review auto, profiles kept). SA reaches 45/66 (45/62 verifiable); other
profiles unchanged. Tests 623 unit + 50 smoke; clippy 0; gate 397.

Refreshed Proper Fixes so the whole `Proper Fixes` folder installs (the stored
plan had only two subfolders); review needs-review and the profile are kept.
RoSA Evolved is deferred: its story-mode and `(For SAMP)` multiplayer trees
would install together, and platform-mode markers (SAMP/MTA) are not yet
recognized as an install-mode choice; recorded rather than guessed.

SA-MP and Multi Theft Auto folders are install-mode choices alongside FiveM and
multiplayer, so a parenthesized `(For SAMP)` platform tree is a selectable
option rather than a second install. RoSA Project Evolved was refreshed to the
story-mode plan (review auto, profiles kept, dry run matches). SA reaches
47/66 (47/62 verifiable); other profiles unchanged. Tests 624 unit + 50 smoke;
clippy 0; gate 397.

SA Essentials refreshed (same destinations, simpler whole-folder roots; review
auto, profiles kept). The Atmosphere Interface ini destination is now known:
the script strings read `cleo\Enhance ParticleTXD.ini`, so it belongs in CLEO;
both stored and fresh plans are wrong. The general rule is recorded but
implementation is deferred behind the analysis-part 1500-line split. SA matches
48/62 verifiable plans.

The option-aware build changed SA Urbanize's selected settings root one level
deeper (`(settings)/2- Medium/CLEO/Urbanize`); the manager's own CLEO
diagnostics say scripts in a subfolder are not read, so the shallower shape is
correct. Urbanize was refreshed with its settings selection (review auto,
profiles kept, dry run matches), giving 48/62 verifiable plans.

Atmosphere Interface's CLEO config is now CLEO content: a config whose stem
belongs to a CLEO script in the same folder joins that script's candidate and
adopts the folder's destination strategy instead of adding a second root. The
mod was refreshed (review kept, profiles preserved, dry run reports three CLEO
files and matching roots). Tests 625 unit + 50 smoke; clippy 0; gate 397; SA
matches 48/62 verifiable plans.

The Mod Loader distribution is a runtime layer, not a mod: a package whose
`modloader` tree is purely `.data`/`.profiles` beside `modloader.asi` installs
that tree into the game's own `modloader/` as a bootstrap operation (normal
runs never copy it; `bootstrap-plan` and `bootstrap-install` own it). A bundle
that adds its own `modloader/<mod>` content stays sandboxed. Mod Loader
refreshed, dry run matches, and `bootstrap-plan` shows the `.data` destinations.
SA Urbanize was also refreshed after its scripts' strings showed the settings
file belongs at `CLEO/Urbanize/Urbanize.ini`, not the flattened root the stored
plan produced. Sweep: 48/65 entries reproduce (11 live folders, 1 difference,
5 unpreviewable). Tests 626 unit + 51 smoke; clippy 0; gate 397.

A readme sentence's destination is no longer read as a source: `Put "REAL
WEAPON SOUNDS" to your "modloader" folder` now yields only the quoted source
instruction, and the loader-container collapse compares the source's own name
rather than an ancestor `modloader` segment, so the mod's `REAL WEAPON SOUNDS`
tree survives inside its sandbox. Real Weapon Sounds matches its stored roots
without a refresh. Sweep: 49/65 entries reproduce (11 live folders, 5
unpreviewable). Tests 626 unit + 52 smoke; clippy 0; gate 397. The live-folder
roots-only refresh is designed but not implemented (recorded in
stress-test.md under the live-folder proposal).

A live folder that already backs an imported mod can no longer be re-imported
into the library: the import is refused with the mod id and in-place guidance,
so the live content and its stored roots are never duplicated. The preview now
names the stored mod, checks each enabled root's source inside the live folder,
and never suggests a refresh. The drift comparison moved to
`workspace/live_package.rs`. Tests 626 unit + 53 smoke; clippy 0; gate 397.
The roots-only refresh remains proposed, blocked on preserving the identity
root when a fresh analysis would relocate it.

The completion gate now names the remedy for a missing runtime file:
`bootstrap-install <mod-id>` on the evidence line for an installable bootstrap
root, while the game executable keeps a plain line. Verified on the SA gate's
missing `d3d9.dll` (ethmods preset). Tests 626 unit + 53 smoke; clippy 0;
gate 397.

The gate's counts are now actionable: the inventory names the review-pending
packages and the requirements line names who carries the most manual steps and
with which tools, largest first. Verified on the SA profile (five review ids,
SA DirectX 20 steps, HD CJ 6, SA Essentials 4). Tests unchanged; clippy 0;
gate 397.

Preflight now warns when an enabled mod installs nothing: no deployable root
and no manual step. With option folders it names the first choices and the
re-import command, so the four SA no-op mods (ENB Asi/Wrapper, Loadscreens
2K/4K, Mobile Font resolutions, MixSets languages) and one SR2 mod are visible
instead of silently absent; V/IV/SR3 have none. Re-swept after the readme
changes: V 33/33, IV 36/36 stress entries (its 37th mod is save data, kept out
of the profile), SR2 4/4, SR3 original 2/2, SA 49/65. Tests 627 unit + 53
smoke; clippy 0; gate 397.

A read-only load-order audit is recorded with two verified defects (cycle
diagnostics absorb downstream nodes and can mark violated edges applied;
Bethesda `plugins.txt` unprefixed lines cannot be deactivated) and ranked next
steps covering MO2 disabled/separator fidelity, LOOT default-group coverage,
composable LOOT edges, and profile-scoped user rules for GTA/SR. The remaining
items are not implemented yet.

The first audit item is implemented: cycle diagnostics now name only nodes
that can reach themselves (blocked dependants are separate), `applied` is
recomputed from the emitted order and excludes edges touching a cycle, and the
constraint report adds `blocked-by-cycle`. A synthetic two-mod cycle is refused
with exactly those ids; the SA profile still solves cleanly. Tests 629 unit +
53 smoke; clippy 0; gate 397.

Bethesda plugin lists now carry activation: `--bethesda` selects the format,
an unprefixed `plugins.txt` line disables the matching mod, and the export
writes disabled plugins unprefixed (starred ones enabled). `--mo2 --bethesda`
is refused. The external-list reader/writer moved to
`workspace/external_order.rs`, keeping the solver under the line cap. Tests 630
unit + 54 smoke; clippy 0; gate 396.

MO2 list fidelity is now real: disabled entries keep their slots instead of
dropping to the bottom, `_separator` rows import as profile separators anchored
above the mod listed above them, and the MO2 export writes them back at their
display slots. A round trip reproduces `+high / -middle / +Graphics_separator /
+low` exactly. Tests 633 unit + 55 smoke; clippy 0; gate 397.

LOOT group rules now reach every plugin: unlisted mods join the `default` group,
`groups:` rules naming a group defined only elsewhere are reported as
`unmatched_groups` (JSON and text), and a UTF-8 BOM no longer hides the first
section. Verified by a `default after base` edge to an unlisted plugin, an
unknown `ui` group report, and a BOM-prefixed document. Tests 636 unit + 55
smoke; clippy 0; gate 397.

LOOT imports are composable: `--import-loot` is repeatable, and masterlist and
userlist documents are merged LOOT-style (rule lists union, later group wins)
before one solve. A masterlist `high after middle` plus userlist
`low after high` produce `middle, high, low`. Persisting imported edges so a
later solve keeps them remains proposed. Tests 637 unit + 56 smoke; clippy 0;
gate 397.

Profiles now store their own ordering rules: `load-order --rule <before>
<after>` adds a profile-scoped before/after constraint the solver consumes as a
`user` source, and `--clear-rules` removes them. Rules survive later solves,
resolve names through the same matcher as other sources, and report an
unmatched target as `missing-mod`. Verified by a `--rule high low` solve, a
rewritten numeric order solved again with the rule intact, and a clear that
returns to the numeric order. Conflict-derived edges remain proposed. Tests 639
unit + 57 smoke; clippy 0; gate 397.

`conflict-prefer` now stores its choice as a profile rule (`winner` before
`loser`) in addition to moving the loser, so a later solve cannot split the
pair. Verified by preferring `a` over `b`, reversing the numeric order, and
still solving to `a, b`. Tests 639 unit + 58 smoke; clippy 0; gate 397.

Catalog `priority_above` rules are now adapter-scoped: the bundled SA rule
carries `"adapter": "gta-sa"`, a user rule without a scope applies to any
detected game, and the planner builds edges from the rules that apply. A user
catalog scoped to `gta-iv` orders two GTA IV mods via `load-order --config`,
while the SA profile still applies its catalog constraints. Tests 640 unit +
59 smoke; clippy 0; gate 397.

Applying a LOOT import now stores its derived edges on the profile as rules
with `source: loot` and the file list as evidence, deduplicated and without
overwriting a user rule for the same pair. A later solve with no LOOT file
keeps the imported order; a second identical import adds nothing. Tests 641
unit + 60 smoke; clippy 0; gate 397.

LOOT anchors are resolved: a masterlist's `after: &base [a, b]` followed by
`after: *base` (or `[x, *base]`) now yields the intended ordering list, and a
scalar anchor such as `group: &g UI` resolves for its aliases. Mapping anchors
on ignored message objects are left untouched, as is the `common:` section.
Tests 642 unit + 60 smoke; clippy 0; gate 397. `req` as a declared requirement
is the one remaining load-order audit item.

Preflight now warns when an enabled mod's origin package path is missing, and
recognizes a double-encoded path when the real file exists, naming the file and
suggesting `mod repair-package <id>`. That command rewrites only `package`
after verification. The Anima archive's config was repaired in place (`AnimaÃ§Ã£o`
→ `Animação`), its dry run now matches, and SA reaches 50/65 (11 live folders,
4 genuinely missing origins: earshotmod, livelytrailers, spreadfix,
vehdeform1). Tests 645 unit + 61 smoke; clippy 0; gate 397.

Legacy Windows text now decodes as Windows-1252 (round-tripping on patch)
instead of UTF-8 replacement characters, and 7-Zip listings force `-sccUTF-8`
(with a leading-BOM strip). This fixed a corrupted RoSA install-root path
(`licen�a` → `licença`) and exposed a Unicode-styled readme that had been
hidden, so NextGen Weapon Sounds now keeps the author's `EarShot` folder
instead of collapsing it. Both mods were refreshed; doctor's missing-source
warning is gone. Sweep: SA 50/65 (11 live, 4 missing origins), V 33/33, IV
36/36, SR2 4/4, SR3 2/2. Tests 646 unit + 61 smoke; clippy 0; gate 397.

A missing LOOT `req` target now reports `missing-requirement` instead of the
generic `missing-mod`, so an uninstalled requirement is distinguishable from an
ordinary ordering miss. LOOT requirements stay advisory ordering (not imported
dependencies, which would duplicate LOOT-owned state without a merge policy).
The load-order audit is closed. Tests 646 unit + 61 smoke; clippy 0; gate 397.

Preset comparison and mixing are case-insensitive for sections and keys (INI
semantics) while keeping each file's spelling: FusionFix's
`DefaultCameraAngleInTLAD` / `...TLaD` now reads as one override, and a mix
selector in either case patches the base file's own key. Tests 647 unit + 61
smoke; clippy 0; gate 397.

Phase-readiness snapshot recorded: plan reproduction is SA 50/65, V 33/33, IV
36/36, SR2 4/4, SR3 2/2; gates measure 0 blocked for SR2/SR3 and review-state
blockers only for SA/V/IV, with runtime-layer installs named and manual steps
counted. Composition was exercised on real data (compose `*fonts.txd`, save and
replay the plan, re-import the result). Remaining work is owner-gated: review
approvals, bootstrap installs, live-folder policy, missing origins, the real SA
profile/journals, and gameplay validation. No corpus changes invented inside
the phases.

Randomized invariant tests now cover the pure layers: random acyclic load-order
graphs always satisfy their edges and solve deterministically; random preset
mixes never add/remove or alter untouched lines and are idempotent; random
non-NUL byte sequences round-trip through their detected encoding. Tests 650
unit + 61 smoke; clippy 0; gate 397.

Preset mixing is no longer quadratic: an all-`set-key` batch is indexed once by
section/key, so a 20,000-line/10,000-patch mix drops from 67 seconds to about
0.05 s CPU with byte-identical output. A 5,000-node load-order graph solves in
about 1.4 s under a 15-second guard. Tests 652 unit + 61 smoke; clippy 0;
gate 397.

Patch application now has failure-injection coverage with exact-text
assertions: duplicate keys (all replaced, patch counted once), a missing final
newline (not invented), a malformed section header (ordinary text), a patch for
an absent section (section appended, existing content untouched), and a mixed
batch where replacement runs before a key patch. Tests 653 unit + 61 smoke;
clippy 0; gate 397.

The coverage inventory (`docs/plans/coverage.md`) was refreshed to the current
measured gates: SA 3/4/1/3 with 43 runtime files and 9 owner-gated journals, V
3/4/1/3, IV 4/3/1/3, SR2 6/2/0/3, SR3 7/1/0/3, plus plan reproduction counts
and the F165 owner-gated list.

Patch application now preserves Windows line endings: a CRLF config stays CRLF
(with or without a final newline) instead of being silently converted to LF.
Verified on the real FusionFix ini (all 35 CRLF endings and value spacing
kept). Tests 654 unit + 61 smoke; clippy 0; gate 397.

Legacy-encoded presets now work end to end: `preset diff`, `inspect`, `mix`,
`mix-plan` and `export-patches`, plus the profile-level mix/diff paths, read
through `read_preset_document` (UTF-8, UTF-16 BOMs, Windows-1252 fallback) and
the mix writers keep the base document's code page via `encode_text` and the
new `write_bytes_atomic`. A cp1252 fixture (`Animacção`, bytes `0xE7 0xE3`)
diffs, mixes and round-trips byte-for-byte with its CRLF endings. Tests 656
unit + 62 smoke; clippy 0; gate 397.

Legacy-encoded configs now appear in the composition list: a capped decode
(`read_text_any_encoding_capped`) is the single encoding-aware read behind both
preset documents and `configs`. On the real SA profile the list grew 123 → 128,
recovering Atmosphere's `Enhance ParticleTXD.ini` (42 settings), the ethmods
`enbeffectprepass.fx.ini` (2), Ladders (100) and `FirstPerson.cfg` (1) — all
previously skipped as non-UTF-8. Tests 657 unit + 62 smoke; clippy 0; gate 397.

Writing a mixed or patched config back in its base code page no longer turns an
unrepresentable character into `?`: `encode_text_strict` refuses with the
character named, and the preset commands and the run's patch writer use it
(UTF-8/UTF-16 unchanged). A refused mix writes nothing. Tests 658 unit + 63
smoke; clippy 0; gate 397.

An undecided file conflict (winner patterns naming different mods) is now named
in `conflicts --diff`: a separate `undecided` list in text and JSON, with the
disagreeing claims, instead of being counted as a binary quiet copy. Preflight's
conflict sample says "(winner undecided)" rather than leaving the winner blank.
The conflict-diff smoke tests moved to `tests/smoke_conflicts.rs` to stay under
the 1500-line trigger. Tests 658 unit + 64 smoke; clippy 0; gate 397.

A shared target a run never copies (the game executable, a loader proxy, save
data) is now labelled `protected` instead of reading as an ordinary overwrite:
`conflicts` marks it, `--by-mod` and its pairs skip it, `--diff` reports a
protected count, and preflight separates "overwritten" from "never copied".
Verified on the real SA profile, whose sole conflict is `gta_sa.exe` and now
yields no ordering advice. Tests 658 unit + 65 smoke; clippy 0; gate 397.

`explain` now reports the `protected` kind for a target a run never copies, in
text and JSON, so the diagnostic preflight points at explains why the SA
executable conflict cannot be resolved by load order. Tests 658 unit + 65
smoke; clippy 0; gate 397.

The completion gate's conflict item counts only copyable targets: SA's sole
`gta_sa.exe` conflict is named as protected and the item reads ok, moving the
real SA gate to 4 ok / 3 attention / 1 blocked. Tests 659 unit + 65 smoke;
clippy 0; gate 397.

`conflicts --diff --lines N` caps the text evidence per target (JSON stays
complete); on the real GTA IV report `--lines 20` cuts 3158 lines / 1.1 MB to
932 lines / 310 KB with truncation notices. Tests 659 unit + 65 smoke;
clippy 0; gate 397.

Documentation-only shared targets (readmes, licences, `.md`/`.nfo`/`.pdf`
documents) are now labelled and counted apart from functional conflicts: they
are skipped by `--by-mod`/pairs, counted in `--diff`, omitted from preflight's
overwrite warning, counted apart by the gate, and labelled by `explain` and the
Conflicts tab. Generic `.txt` stays functional (GTA IV/V `commandline.txt`).
GTA V now shows 1 functional conflict + 1 documentation-only; SA/IV/SR2
unchanged. Tests 659 unit + 65 smoke; clippy 0; gate 397.

Preset difference and mixing ignore a trailing inline `//` comment (FusionFix
style): comment-only changes are neither reported nor mixed. On the real
FusionFix ini differences drop 81 → 75 and a dry-run mix-profile drops 9 → 3
operations, the three remaining being real value changes. Tests 660 unit + 65
smoke; clippy 0; gate 397.

Section headers with trailing comments (`[LIGHT1] // sirens`, the ENB style)
are parsed by one shared helper that takes the text between the brackets, so
settings stay in their own section. The real iCEnhancer High/Medium mix drops
from 20 operations changing 21 lines (cross-section value leaks) to 5
operations changing exactly the 5 quality settings, with CRLF preserved. Tests
662 unit + 65 smoke; clippy 0; gate 397.

Profile patches now match keys and sections case-insensitively (INI identity,
matching preset mixing since F164) while preserving the file's spelling; the
indexed and sequential paths agree, and a missing key lands in an existing
section whatever its case. Tests 663 unit + 65 smoke; clippy 0; gate 397.

Conflict line diffs now share the comment-aware value identity with preset
mixing: inline `//` comments and separator spacing don't count as overrides.
On the real GTA IV FusionFix report total overrides drop 463 → 453 and four
comment-only entries disappear, leaving the real value changes. Tests 664 unit
+ 65 smoke; clippy 0; gate 397.

Compatibility-rule tokens accept `=name` for an exact mod id (bare tokens stay
family substrings), so the catalog now relates `proper_fixes` and
`proper_fixes_for_rosa_evolved`: the new warning reports that both install the
same `Proper Fixes` tree and the lower-priority copy is shadowed. Verified on
the real SA profile (compat lists it; preflight warnings 32 → 33). Tests 665
unit + 65 smoke; clippy 0; gate 397.

Conflict line diffs pair and compare sections and keys case-insensitively (INI
identity, as preset mixing already did), while the label keeps the winner's
spelling. On the real GTA IV report the `DefaultCameraAngleInTLaD`/`...TLaD`
pair is one override and the equal-value `PedDeathAnimFixFromTBoGT` variant
disappears. Tests 666 unit + 65 smoke; clippy 0; gate 397.

Preflight's file-conflict warning no longer claims every shared file is
overwritten: 34 of the real IV profile's 165 shared targets are byte-identical,
so it now says the later-loaded copy lands and points at `conflicts --diff` for
identity and line differences. Tests 666 unit + 65 smoke; clippy 0; gate 397.

Generic conditional readme advice ("If any mod causes conflict…", "If you find
any bugs…") is no longer stored as a named conflict, so preflight cannot accuse
an unrelated mod that shares a word with the sentence. The marker helpers live
in `parsing/readme_markers.rs` and preflight also skips entries already stored
by older imports. Real SA preflight: 4 false readme warnings → 0; IV's genuine
ones remain; analyzing the real Proper Fixes source shows only its real
do-not-install conflict. Tests 666 unit + 66 smoke; clippy 0; gate 397.

Conflict pairing no longer pairs a key that repeats in its source document:
timecyc rows share their first token, and pairing the first of each side
invented overrides between unrelated rows. `LineAt` records the ambiguity and
only unique-on-both-side keys pair; on the real IV report every remaining
timecyc override is on a key unique in its winner file. Tests 667 unit + 66
smoke; clippy 0; gate 397.

Doctor now names library folders with no import manifest and no mod config, so
an aborted import is visible instead of silently occupying the library. On the
real GTA V root it reports the empty folder left by the failed encrypted
import; kept libraries with `import.json` and the other game roots report
nothing. It only reports; the owner decides whether to remove it. Tests 668 unit
+ 66 smoke; clippy 0; gate 397.

A UTF-8 BOM no longer corrupts the first inspected line: conflict diffs and
readme/build-id text strip the mark while the raw decoder keeps it so a patch
writer re-encodes the file byte-identically. Five real configs in the corpus
carry a BOM. Tests 669 unit + 67 smoke; clippy 0; gate 397.

Doctor's provider hint chooses the install path by file kind: a runtime loader
names `bootstrap-install <mod-id>` (a run never copies it), while ordinary
content keeps enable-and-prepare-run. Real GTA V doctor now names the exact
bootstrap-install command for dinput8.dll. Tests 670 unit + 67 smoke; clippy 0;
gate 397.

`conflicts --by-mod` now describes landing, not winning: "wins = this mod's copy
lands" and pairs "land over … for N shared file(s)", pointing at
`conflicts --diff` for byte-identical copies (real SR2 pair: 2 of 3 files are
identical; IV has 34 of 165). The UI row and hover text match. Tests 670 unit +
67 smoke; clippy 0; gate 397.

The support bundle's state report splits conflicts into functional, protected
and documentation-only counts instead of one total, matching `conflicts`; the
markdown summary says "File conflicts: N (P protected, D documentation-only)".
Real SA bundle: 1/1/0. Tests 670 unit + 67 smoke; clippy 0; gate 397.

The completion gate's conflict item now includes shared external-tool targets:
undecided `.oiv` targets hold it at attention and are counted in the detail. On
the real GTA V profile it reads "120 shared external-tool target(s), 120
undecided" beside the file-conflict counts; IV/SA text is unchanged. Tests 670
unit + 67 smoke; clippy 0; gate 397.

A wrap exported by the manager now imports back: the reader validates and maps
root kinds through one parser that accepts the exporter's `direct-managed` and
`scripts` spellings. Real SR3 Female Nude round-trips with its six roots and two
option groups; a smoke test covers both kinds. Tests 670 unit + 68 smoke;
clippy 0; gate 397.

The `.wrap` manifest is treated as metadata, not content: it is read before
classification, stripped from an imported source, and skipped by export if an
old import left one behind. The real SR3 round-trip now imports with no manual
wrap.json step and exports again. Tests 670 unit + 68 smoke; clippy 0; gate 397.

Doctor's provider hint checks the active profile: an enabled mod is told to run
prepare-run, not to enable itself, while disabled content and runtime loaders
keep their own instructions. Real GTA V doctor now says ScriptHookV.dll is
already enabled in stress-test. Tests 670 unit + 68 smoke; clippy 0; gate 397.

`profile-patches --preview` counts changes per section for config targets
(matching the conflict diff) instead of deduping identical line text. The real
iCEnhancer High→Medium patch set previews 5 adds/5 removes for its 5 operations;
a scratch run applied exactly those lines with CRLF intact and cleanup restored
byte-identically. Tests 670 unit + 69 smoke; clippy 0; gate 397.

ENB shader parameters whose names contain spaces (`Bloom - Size=0.25`,
`CC: Gamma=0.85`) are settings now: the real ethmods enblighting.fx.ini shows
146 settings instead of 116 and the ethmods/SA_DirectX bloom diff reports 9
spaced-key differences. Corpus-wide, 7052 such lines across 175 config files.
Tests 671 unit + 69 smoke; clippy 0; gate 397.

Inline `;` and `#` annotations no longer count as value changes: the comparable
value ends at a whitespace-preceded `//`, `;`, or `# ` marker, while a colour
like `#FF00FF` stays data. Stripping 30 `#` notes from Atmosphere's
Enhance ParticleTXD.ini and 7 `;` notes from RagDoll_physics.ini now yields
"no differences". Tests 672 unit + 69 smoke; clippy 0; gate 397.

Unit tests remove fixture trees through one `test_support::remove_fixture_tree`
helper that retries briefly for the Windows DirectoryNotEmpty race that
intermittently failed `copy_journal` and `bootstrap_install` cleanup; the
existing inline retry and both modules' duplicated helpers are gone. Gate
stays 397. Tests 672 unit + 69 smoke; clippy 0.

`configs` no longer lists folder metadata: the eight real `desktop.ini` files in
the SA profile are skipped, taking the list from 128 to 120 while IV/V are
unchanged. Tests 672 unit + 69 smoke; clippy 0; gate 397.

Preset mixing dedupes a repeated overlay key to its last (effective)
occurrence before comparing: mixing the real ethmods enblighting.fx.ini
(`Clouds - Coverage` twice) into a base already at the effective value now
applies nothing instead of patching the shadowed value. Tests 673 unit + 69
smoke; clippy 0; gate 397.

Tab-separated key/value configs parse now: the real GTA IV visualSettings.dat
lists 199 settings (was 0), two ENB copies diff 23 settings and mix 23, and the
real stream.ini files join the configs list. `.dat` game tables stay out of the
inventory. Tests 674 unit + 69 smoke; clippy 0; gate 397.

Decimal spelling no longer counts as a change: `10`/`10.00`, `0.1`/`0.10` are
one value. The real IV visualsettings diff-profile drops 4 → 2 differences, the
ENB visualSettings diff 23 → 19 lines, and that target's conflict overrides
123 → 121. `1.10` equals `1.1` numerically (documented limitation). Tests 675
unit + 69 smoke; clippy 0; gate 397.

Token-table rows compare by their fields: field spacing, header trailing prose
and re-indented XML attribute lines are not overrides. Real IV conflict
overrides drop 3692 → 3647 lines (`handling.dat` 392 → 384,
`visualsettings.dat` 249 → 239, `WeaponInfo.xml` 189 → 166) with the same 21
targets. Non-config text keeps whole-line identity (no config `//`-comment or
decimal semantics). Tests 677 unit + 69 smoke; clippy 0; gate 397.

Platform dependency ids now come from the declaring metadata's ecosystem
(`fabric`/`forge`/`neoforge`) instead of a hardcoded Minecraft-wide list in the
generic evaluator, so a Forge document requiring `fabricloader` is missing, not
platform. Coverage: table test plus a cross-ecosystem requirement test. Tests
679 unit + 69 smoke; clippy 0; gate 397.

Declared dependency versions are checked: `version_satisfies` understands
Fabric predicates and Maven ranges, an enabled provider whose declared version
fails becomes `version-mismatch`, preflight blocks it naming both versions, and
the gate counts it. Unknown shapes never claim a mismatch; real profiles declare
no package dependencies. Declared preflight findings moved to
`workspace/declared_preflight.rs` (preflight 1508 → 1444 lines). Tests 686 unit
+ 69 smoke; clippy 0; gate 397.

Bootstrap installs are crash-recoverable: the manifest is written before the
first mutation with expected hashes, an interrupted install is restorable with
`bootstrap-uninstall` (applied files restored/removed, untouched ones left
alone, and a half-finished uninstall finished by a rerun), an in-process undo
failure keeps the record, and doctor names the remedy. Doctor's summary now
also counts environment/runtime/bootstrap findings appended after the adapter
report (real SA: 0 → 1 warning). Tests 689 unit + 69 smoke; clippy 0; gate 397.

Save restores and bootstrap backup/restore now write through the shared atomic
copy helper (sibling staging, fsync, atomic replace), so a crash cannot truncate
a live save or leave a partial backup. Renaming the staging counter dropped a
pre-existing abbreviation finding: gate 397 → 395. Tests 690 unit + 69 smoke;
clippy 0; gate 395.

Trash batches are crash-safe too: the manifest is written before the first
move, an interrupted batch is listed and never emptied, restore resumes where
it stopped, and doctor reports `trash-batch-incomplete` with the restore
command. Tests 692 unit + 69 smoke; clippy 0; gate 395.

The completion gate's deploy evidence is now scoped to its own profile, and its
last-run result comes from that journal's outcome instead of the install-wide
doctor pass. A fixture proves another profile's deploy no longer validates this
one; real profiles are unchanged. Tests 693 unit + 69 smoke; clippy 0;
gate 395.

Deploy evidence is revision-bound: prepared events record the profile manifest
hash, the gate shows `ok (current profile revision)` when it still matches,
`attention` naming both revisions after a profile edit, and leaves legacy
records without a hash as ok. Real profiles predate the field. Tests 693 unit +
69 smoke; clippy 0; gate 395.

`deps --satisfy` no longer enables a disabled provider whose declared version
cannot satisfy the requirement: the check now applies to imported providers
too, preflight warns instead of suggesting `--satisfy`, the report lists them
under `refused`, and the gate treats an idle mismatch as attention. Real
profiles declare no dependencies. Tests 695 unit + 69 smoke; clippy 0;
gate 395.

Save restores are now auditable: a `restore-started` event names the
pre-restore safety snapshot before any copy, the completion event follows, and
`restore_history` is shown by `saves history` and `report state` (legacy
kindless records read as `restored`). Real SA has no restores log. Tests 696
unit + 69 smoke; clippy 0; gate 395.

Declared-dependency provider selection is deterministic: the library is read in
mod-id order, so when two mods declare the same id the first enabled match (or
first imported match) wins, for the report and `deps --satisfy` alike. Real
profiles declare nothing. Tests 697 unit + 69 smoke; clippy 0; gate 395.

`explain --diff --lines N` now caps text evidence like `conflicts --diff`
(JSON complete); the real IV timecyc explanation drops 1102 → 88 lines at
`--lines 5`. Tests 697 unit + 69 smoke; clippy 0; gate 395.

Asset credit lines ("Model from: Forza 4, … Need for Speed Rivals") are no
longer read as dependency requirements (the `need` marker fired on the game
title); `planning/readme_credit.rs` holds the rule and the live Enzo mod was
re-analysed with review and membership preserved. Tests 699 unit + 69 smoke;
clippy 0; gate 395.

Requirement prose is filtered further (module now `planning/readme_prose.rs`):
usage advice ("you will need to press"), dangling "you need.", support prose,
soft may/might and first-person notes no longer become dependency insights. The
real ExtendedCameraSettings and AddonSpawner mods were re-analysed (review auto,
membership preserved); ScriptHookV keeps its ASI Loader requirement. Tests 701
unit + 69 smoke; clippy 0; gate 395.

Readme paths naming only the game root resolve to `.`, and a game-name alias
now anchors the path so an overlay word in the sentence ("Copy update folder
to X:\Grand Theft Auto V\") is not mistaken for the destination. The real
Pagani mod was re-analysed (`[Add-On]/update -> ./update`); review and
membership preserved, roots unchanged. Tests 701 unit + 69 smoke; clippy 0;
gate 395.

Requirement insights now name files and drop state-word noise: CityLights
reports `gameconfig.xml`, Sparky `scripthook`/`OpenIV` (both re-analysed,
review preserved); extraction moved into `planning/readme_prose.rs`. Tests 702
unit + 69 smoke; clippy 0; gate 395.

An instruction that names no package source but points at a download link (on
its line or a bare-link continuation) is now a `Requires` URL rather than a
source-less copy or archive step. The real Ford GT mod was re-analysed: its
dependency insight carries the gta5-mods link, review preserved, and its gate
manual-step count dropped 5 → 4. Tests 705 unit + 69 smoke; clippy 0;
gate 395.

Readme root vocabulary now comes from the adapter (`root_aliases`, adding
`gta 5`/`gta 4`) plus the display name, and a named folder inferred at the
root keeps its name (`mods -> ./mods`) unless the line says "contents of". V
Remastered's `GTA 5 directory` instruction now resolves and its live config
adopted `V Remastered 2.0b/mods -> mods` via `--refresh-roots` (review and
membership preserved). Tests 706 unit + 69 smoke; clippy 0; gate 395.

A spaced dash now ends a readme path like other prose connectors; the real
Mercedes readme's OpenIV steps resolve to named archive steps
(`update/update.rpf`, `…/mpluxe/dlc.rpf`) instead of an unexplained copy. Tests
707 unit + 69 smoke; clippy 0; gate 395.

Review notes now name the most specific confidence reason (archive step,
"target not found", …), and auto-proposed instructions stay concise; the
Mercedes notes were refreshed with the archive reasons, review preserved. Tests
708 unit + 69 smoke; clippy 0; gate 395.

A requirement for the user's own unmodified game ("clean copy of GTA San
Andreas") now targets `clean game install`; the refreshed SA Enterable mod
stores it, review preserved. Other stale unknown-target notes were re-checked:
IV/enbseries cases are already filtered; Mobile Font's `DOWNLOAD` target is a
recorded limitation. Tests 709 unit + 69 smoke; clippy 0; gate 395.

Variant redirects ("download the other") and soft "may want to" asides are now
advice, requirement targets skip imperative verbs, and advice lines cannot
become copy steps — Mobile Font's false requirement and "uninstall it" copy
disappeared, leaving its real extraction instruction (`review: auto` kept).
Tests 709 unit + 69 smoke; clippy 0; gate 395.

Completion gates re-measured on all five installs: SA 65/11 review/46 steps/1
protected conflict, IV 36/21/292/165, V 33/9/**184** (was 187)/1+1 doc/120
external, SR2 4/6/3, SR3 2/3/0; summaries unchanged (4/3/1, 4/3/1, 3/4/1,
6/2/0, 7/1/0). Coverage table updated.

Changelogs are no longer parsed as installation guidance (`is_change_log_name`),
`installed` is not an install verb, install-guide titles and co-op observations
are advice. The SR2 Gentlemen package dropped from a dozen instructions to its
real tools root plus one installer-prose warning; review (`approved`) and
membership preserved. Tests 711 unit + 69 smoke; clippy 0; gate 395.

OIV file pickers, package installers, "extract to your desktop" game-file
edits, install-option descriptions, reversed uninstalls and interactive
installer menus are generic guidance, not copies: CityLights dropped 5 → 0 copy
warnings and SR2 now keeps only its real tools root. Both were refreshed with
roots matching and reviews preserved. Tests 712 unit + 69 smoke; clippy 0;
gate 395.

A requirement for an artifact without an extension now takes the noun before
"file" (CityLights: `gameconfig file`, was unknown). Legacy notes from before
`generated_notes` survive a plain re-import by design; `--refresh-roots` adopts
the fresh analysis set when roots match, which cleaned Mobile Font, CityLights
and SR2 Gentlemen with reviews and membership preserved. Tests 712 unit + 69
smoke; clippy 0; gate 395.

Legacy analysis notes (`readme …` prefix, no `generated_notes` snapshot) are
dropped on plain re-import while hand notes survive; RER 1.2 refreshed in place
and wrote its snapshot. Requirement targets now name `AsiLoader` and
`Scripthook` spellings (INTER preset: `ASI Loader`, was unknown). Tests 714
unit + 69 smoke; clippy 0; gate 395.

An SA plan sweep caught two deviations: "Copy everything from the folder X"
flattening (fixed in the named-folder rule, plan matches again) and Silent's
ASI Loader `scripts/global.ini` targeting the game root (corrected root
adopted with `--refresh-roots`). Re-sweep: 50/50 verifiable SA plans match.
Tests 715 unit + 69 smoke; clippy 0; gate 395.

The IV sweep caught three deviations: unquoted `.oiv` names now count as
installer steps (Rivers of Blood), a game-named source folder is dropped as its
contents and "folders from" flattens (Trilogy HD), and "drag into the archive"
after an open-archive step is archive review-only while "to fix it, install X"
is advice (SupremacyArms). All profiles now match: SA 50/50 verifiable, IV
36/36, V 33/33, SR2 4/4, SR3 2/2. Tests 717 unit + 69 smoke; clippy 0;
gate 395.

The completion gate's pending-review evidence now names each package's shape,
root count and manual-step count, plus a "… N more" line past five, so approval
decisions carry the deployment facts (real V: img-pack, 1 root/0 steps, etc.).
Tests 717 unit + 69 smoke; clippy 0; gate 395.

Real `mod info` output exposed double-encoded text: 226 mojibake sequences in
48 source files — em dashes, ellipses, arrows and status glyphs in analysis
notes, gate evidence, help text and the TUI — are recovered to their intended
characters; the one intentional mojibake example in `package_repair.rs` is
left alone. Tests 717 unit + 69 smoke; clippy 0; gate 395.

Conflict labels now follow the adapter's real merge semantics: only GTA SA's
ModLoader sandbox merges std.data resources; loose-placement adapters report
`vehicles.ide`/`handling.cfg` as overrides. Real IV `conflicts` lost its false
`[mergeable]` label (0 mergeable targets) and `explain vehicles.ide` says
`mergeable=false`; the rule has an adapter-level test. Tests 718 unit + 69
smoke; clippy 0; gate 395.

Gate evidence lists now count what they omit: a capped list ends with
`… N more …` and the command that shows the rest (`preflight`, `deps`,
`conflicts`, `bootstrap-plan`). Real SA shows 13 blockers with 8 counted; IV
shows 165 conflicts with 160 counted. Tests 719 unit + 69 smoke; clippy 0;
gate 395.

The deploy rung no longer presents a pruned run journal as an openable path:
when the recorded journal is gone it says so in the detail and marks the
evidence `(since pruned; the deploy history still records it)`, resolving a
relative path under the game root. Real SA and IV gates both hit this case.
Tests 719 unit + 69 smoke; clippy 0; gate 395.

The gate conflict rung now names undecided external-tool targets with their
providers and the load-order-suggested writer (first five, then a count), and
says to use `step-choice` or `step-suggest <profile> --apply`. Real V: 120
undecided targets are now visible (vehiclemodelsets.meta,
weaponanimations.meta, weapons.meta, handling.meta, vehicles.meta; 115 more).
Tests 720 unit + 69 smoke; clippy 0; gate 395.

Packages that install nothing are now named: one content scan returns both
conflict and shadowed-mod data; preflight warns `X currently installs no
copyable file: all N of its target(s) … (Y wins N)`, the gate conflict rung
counts and names them, and `conflicts --by-mod` prints the section (JSON
`shadowed`). Real IV: the two fully shadowed FusionFix variants (148 and 117
targets); the third, which owns unshared files, is correctly left alone.
Tests 722 unit + 69 smoke; clippy 0; gate 395.

The requirements rung now counts the packages it leaves out: SA reads its top
five carriers plus `… 8 more package(s) with manual steps; mod info <id>
shows each package's steps` (46 steps across 13 packages). Tests 722 unit +
69 smoke; clippy 0; gate 395.

Option-only packages can now be configured without re-importing: `option
<mod-id> <option> on|off` re-analyses the library source, rebuilds the roots
and preserves enabled/review/order. The real enbseries round trip records
`AsiVersion -> .` and clears it again; a smoke fixture covers the cycle.
Tests 722 unit + 70 smoke; clippy 0; gate 395.

Preflight no longer counts a manual step inside an unselected option folder as
deployable content, so option-only packages keep their `installs nothing`
warning even when the fresh plan records option-folder steps (HD Ten Green
Bottles). That warning now names `option <mod-id> <option> on` first, then the
re-import alternative. SA re-measures 48 manual steps across 14 packages.
Tests 722 unit + 70 smoke; clippy 0; gate 395.

`mod info` now names the option command and the current selection:
`option groups (choose one with option <id> <option> on, or --include at
import)` followed by `selected: …` or `selected: none` (real mobile font
round trip, asserted by the smoke suite). Tests 722 unit + 70 smoke; clippy 0;
gate 395.

Composition's unmatched reasons are accurate: a target the `--from` mod does
not provide says `(not provided by <mod>)` instead of implying the mod was
expected to carry it. A real IV texture-family composition was also run end to
end (six files, provenance manifest, README; probe removed). Tests 722 unit +
70 smoke; clippy 0; gate 395.

The gate's conflict rung now surfaces copy/step collisions — files one mod
copies and another's external step overwrites (V 3, IV 4) — naming the target,
the copier and the step writer in the evidence. Tests 723 unit + 70 smoke;
clippy 0; gate 395.

Option variants that overlay a ModLoader tree are now routed beside it: the
real MixSets settings ini plans into `modloader/100_…/` with the plugin
instead of the game root (`overlay of EN/MixSets`), while non-ModLoader
destinations and equal-size alternatives are left alone. Tests 724 unit + 70
smoke; clippy 0; gate 395.

The completion gate now carries an online-policy rung: SA is ok (no online
services), IV/EFLC and V are attention with an undeclared policy and the
`profile-online` remedy; declared single-player uses a verified offline launch
or is refused, and declared online is ok. Launch behaviour is unchanged —
undeclared policies are surfaced, not silently allowed. Tests 725 unit + 70 smoke; clippy 0; gate 395.

`load-order --import-list --dry-run` previews a foreign MO2/Bethesda list
without writing the profile or its separators (real IV: 36 matched, 0
unmatched, surrounding export unchanged). The real MO2 round trip is
byte-identical; the LOOT round trip is empty because the ordering catalog is
SA-scoped. Tests 726 unit + 70 smoke; clippy 0; gate 395.

`profile-show` now prints the online policy (`online : unspecified|
single-player|online`), so the field the gate asks the owner to declare is
visible where the profile is inspected. Real IV reads `online : unspecified`.
Tests 726 unit + 71 smoke; clippy 0; gate 395.

Packages that carry their payload in a nested archive now import from the
extracted source: the real `gta_iv_sprint_in_interiors` re-imported with its
three `pc`/`TBoGT/pc`/`TLAD/pc` roots instead of none (review and membership
preserved; only its standalone "FORGOT THIS ONE" IDE stays manual). A synthetic
nested-zip smoke test covers it. Tests 726 unit + 72 smoke; clippy 0; gate 395.

The option-only install warning now counts the choices it omits (`… 11 more`
for CityLights' 14 option groups) instead of stopping silently at three. A
full five-profile sweep confirmed every remaining empty package is a genuine
option choice (4 SA, 1 IV, 5 V add-on/replace cars and configs, 1 SR2) rather
than a routing failure. Tests 726 unit + 72 smoke; clippy 0; gate 395.

Manual steps now follow the selected options: steps inside unselected option
folders are dropped from configs, and the import summary uses the same
filtered list (`final_manual_payloads`). Real re-imports: Gentlemen of the Row
44 → 2 steps with `approved` preserved, V 184 → 106, IV 293 → 291, SR2 6 → 5;
SA 48 → 53 reflects newly recorded non-option steps. Selecting a parent option
still includes nested variant groups, recorded as a proposed limitation.
Tests 726 unit + 72 smoke; clippy 0; gate 395.

Manual-step filtering now understands nested alternatives: selecting a parent
option brings its payload steps but not the steps of unchosen sibling variant
groups below it (NaturalVision: 2 base → 4 after selecting Optional Add-Ons,
not 6). Plan-level parent selection is unchanged; the language tests still
install their payload and leave nested settings unchosen. Tests 726 unit + 72
smoke; clippy 0; gate 395.

Steam workshop discovery follows the install's own library: `--install
G:/.../GTA V` now reads `G:/SteamLibrary` instead of the first registered F:
library (real GTA V manifest is empty: 0 items). Candidates are tried in
order — explicit `--library`, the install-derived library, registered
libraries — and the one holding the app's ACF wins. Tests 726 unit + 73 smoke;
clippy 0; gate 395.

`steam libraries` reads the client's `libraryfolders.vdf` and scans every
library's `steamapps/common`, naming supported installs and whether they are
registered (real machine: 5 libraries, 6 installs). GTA V and SR3 were then
registered from `G:/SteamLibrary`, so `steam status` reports all six with app
ids and libraries. Tests 727 unit + 73 smoke; clippy 0; gate 395.

Quality-variant detection now groups resolution and quality spellings that
mean the same choice: HD Ten Green Bottles re-imported with four options
(Mobile HD/SD, PC HD/Low res) instead of eight manual steps for the PC pair,
and SA manual steps fall 53 → 45. Tests 728 unit + 73 smoke; clippy 0;
gate 395.

Stored configs were re-imported where an option-gated step survived from
before the filters: 18 packages, 201 stale steps removed, with reviews, roots
and membership preserved. Manual-step totals now read SA 13, IV 190, V 33,
SR2 5, SR3 3; a repeat scan finds zero stale steps. Tests 728 unit + 73 smoke;
clippy 0; gate 395.

Unique ENB/ReShade engine files now route to the game root as DirectManaged
content instead of manual steps (Simple ENB: 12 roots, 0 steps; IV manual
steps 190 → 178). Duplicated engine files in variant packs stay manual until
their option sets are selected. Tests 729 unit + 74 smoke; clippy 0; gate 395.

ReShade shader distributions now route their root `Shaders`/`Textures` folders
under `reshade-shaders/` instead of manual steps (real ReShade GI: 2 roots, 0
steps; V manual steps 33 → 31). The rule applies to every game because the
layout is ReShade's. Tests 729 unit + 74 smoke; clippy 0; gate 395.

Conditional readme components are now options, not manual obligations:
ScriptHookV's NativeTrainer.asi appears in `available_options`, its two DLL
roots keep their bootstrap/direct kinds, and selecting the option adds the ASI
root (clearing removes it). V manual steps 31 → 30. Tests 730 unit + 75 smoke;
clippy 0; gate 395.

Screenshots and debug symbols are no longer manual steps: preview image
extensions and `.pdb` are treated as package artifacts. HD CJ 6 → 3 steps, SA
Essentials 3 → 2, SA total 13 → 9. HD CJ's unmentioned `text/american.gxt`
remains manual (readme refinement drops the coarse root; keeping unmentioned
game directories is proposed). Tests 731 unit + 75 smoke; clippy 0; gate 395.

A readme folder root that is partly covered by more specific roots now
installs its remaining files at the sentence's target: NextGen's `alsoft.ini`
lands at the game root beside the modloader subtree, with no manual step. SA
manual steps 9 → 8. Tests 731 unit + 76 smoke; clippy 0; gate 395.

C++ sources, build projects and helper scripts are package artifacts, not
manual steps: enbseries' `enbhelper` folder no longer appears, and SA manual
steps fall 8 → 7. SA DirectX's tool folder keeps its `enb.exe` step. Tests
731 unit + 76 smoke; clippy 0; gate 395.

A readme that names only some game folders no longer leaves the others as
manual steps inside a ModLoader sandbox: HD CJ re-imported with
models/data/anim/text roots and only its two save steps, and SA manual steps
fall 7 → 6. Loose-placement trees keep their manual/OpenIV steps because they
may be archive content. Tests 731 unit + 77 smoke; clippy 0; gate 395.

Profile bundles now carry load-order separators: export includes them when
present and import restores them under the imported name. The real IV bundle
round trip reproduced 36 mods, order, activation and kept existing configs
without duplicates. Tests 731 unit + 77 smoke; clippy 0; gate 395.

The coverage snapshot was refreshed from all five gates and now records the
current manual-step totals (SA 6, IV 178, V 30, SR2 5, SR3 3), the SA
`alsoft.ini` conflict exposed by the F261 rescue, and the IV shadowed/copy-step
counts. Tests 731 unit + 77 smoke; clippy 0; gate 395.

The save-protection rung now verifies the adapter's resolved save root instead
of only reading the policy: SR3 has no resolved save root and is now attention
(`set --save-root`); SA/IV/V/SR2 remain ok with their roots shown as evidence.
Tests 732 unit + 77 smoke; clippy 0; gate 395.

A 120-mod / 840-file content-index fixture now pins large-library behavior:
every unique target is indexed once, a 120-provider shared target keeps the last
mod as winner, and the case adds about a second to the suite. Tests 733 unit +
77 smoke; clippy 0; gate 395.

Doctor now warns when a supported game's save folder cannot be resolved
(`saves.unresolved`, with the `save_root`/`--save-root` remedy), matching the
gate's new save-root verification; real SR3 shows the warning, the other games
keep their save-folder info lines. Tests 733 unit + 77 smoke; clippy 0;
gate 395.

Doctor now also reports a mismatched active ModLoader profile when the active
name is another manager-owned (`SAMM_*`) profile, even if the intended profile
was never materialized; real SA names `SAMM_save-july-2026` against
`SAMM_stress-test`. Tests 734 unit + 77 smoke; clippy 0; gate 395.

A readme that says "Extract files from folder X to your game folder" now
flattens X's contents into the destination instead of keeping a `X` subfolder;
the plan also drops per-file operations a folder operation already places at
the same path. Real ENB 0.430 now plans one root (`WrapperVersion -> .`) with
`WrapperVersion` selected on the SA stress profile, and the newly visible
`enbseries.ini`/`enblocal.ini`/`enbseries/enbhelper.dll` conflicts are exposed
at section/key/line granularity against the ethmods preset. Tests 737 unit +
78 smoke; clippy 0; gate 395.

Selected option roots are no longer treated as inert: preflight and doctor count
every enabled root (a run deploys them), so Mobile Font's `1080p +` selection
stops reporting "installs nothing". Selecting a second variant that writes the
same destination file (Loadscreens 2K vs 4K) is refused with both option names
and the shared file, while deliberate config overlays (MixSets settings ini)
remain selectable. All previously empty SA option packages now install
content. Tests 741 unit + 79 smoke; clippy 0; gate 395.

Compatibility blockers are now actionable: each names the enabled mod ids the
rule matched and the command that clears it (`profile-ignore` for a declared
file ignore, `profile-disable` for a two-mod conflict). Real SA prepare-run
shows both remaining blockers with ids and remedies. The two real profiles are
otherwise ready except owner review approvals and runtime bootstrap choices.
Tests 742 unit + 79 smoke; clippy 0; gate 395.

`game` is adapter-aware: SA keeps its Mod Loader/CLEO checklist, while GTA IV
reports its real executable and `plugins/`/`scripts/` inventory instead of
claiming every SA loader is missing. This removes a false readiness signal from
the IV profile review. Tests 742 unit + 80 smoke; clippy 0; gate 395.

`bootstrap-plan` now distinguishes a game executable from a loader proxy: the
two SA packages shipping `gta_sa.exe` say plainly that applying one replaces the
game binary and that `bootstrap-install` never does it. This makes the most
consequential owner decision visible before a real run. Tests 742 unit + 80
smoke; clippy 0; gate 395.

`review-queue [profile] [--json]` gives the owner one read-only view of the
review workload: id, shape, every root/target the approval deploys, manual-step
count, runtime-layer annotations and the exact approve command. Real SA lists
11 packages, IV 21; no state is changed by the command. Tests 743 unit + 80
smoke; clippy 0; gate 395.

Plan coverage is now placement-based: a folder operation drops any narrower
operation whose files it places at exactly the same destination, and operation
totals come from the package entries rather than the component candidate that
created them. Real `console.clothing` plans one `update` root with 10 files
instead of three roots and a 1-file count. ENB's collapsed plan is unchanged.
Tests 743 unit + 80 smoke; clippy 0; gate 395.

Fully shadowed packages are marked in the review queue. `review-queue` reads
the profile conflict report and, when every copyable target a package provides
is won by another enabled mod, prints `[fully shadowed by <winner>: approving
installs nothing]` in the entry header (`shadowed_by` in `--json`). Real IV
marks the two FusionFix packages that lose to `gtaiv.eflc.fusionfix-v5.1.2`;
the SA queue has no fully shadowed package. Tests 744 unit + 80 smoke; clippy
0; gate 395.

### 2026-12-07 — save-management review and update/rollback plan complete

Save management (review model B): save sets are independent of mod profiles
(content-addressed object store, per-root revisions, labels/tags, branching,
import of external checkpoints); profiles carry an optional default binding;
environment/VFS/native launches can run managed sessions. First use prompts
inherit-live vs start-empty on the environment path and auto-inherits once on
the VFS CLI path. Managed sessions journal before touching saves, snapshot the
pre-session live set, refuse external changes without consent, restore the
pre-session set by default, mirror in-game deletions into the active revision
while history keeps them, refuse a launcher that is not the game executable,
and coordinate multiple roots. Per-root locks under
`%APPDATA%\sa-mod-manager\save-root-locks\` block overlapping save directories
across different game roots; recovery releases them. Crash/failed-launch/
deletion/external-change/shared-binding/branching/restore-failure regressions
are covered. Native Play is shared by default; selecting a set in the Saves
picker runs the next native launch inside a managed session.

VFS provider (`F:\repos\samm-vfs-usvfs`, ABI 4, GPL-3.0-or-later): explicit
path + SHA-256 pin, x64/x86 USVFS, real mount/launch/32-bit child, ModLoader
independently proved to scan a virtual-only `modloader\100_probe_mod` (its log,
itself redirected, shows the scan/install lines; no physical folder exists).
The create-target overwrite root moved outside the game root because an in-root
source is itself virtualized and redirected writes recursed. Write isolation
for existing files is not provided by USVFS: capability is reported false,
launch requires explicit consent, mounted sources are drift-verified, and the
COW environment remains the isolation path.

Update/rollback plan: all phases are implemented (Nexus/GitHub/page/manual
providers with Credential Manager key and bounded 429/`X-RL-*` retry/backoff,
conditional GET, source detection/confirm, update cache plus `update/index.json`,
review plans with dependencies and per-item confidence/size/compatibility,
version history with identity-bearing keys, per-mod and batch rollback with the
pre-update profile bundle restored, GC/retention, compatibility metadata/
heuristics/badges and overrides, conflict/overwrite badges and details, and
environment redeploy that refuses over unmanaged drift). The review-plan items
stopped at stop-on-error, UI check settings, per-download progress, automatic
all-mod re-evaluation on game-version change and persisted per-profile-revision
badge caching are implemented, with a failed dependency skipping its dependent
and `update all` honored via config + `--stop-on-error`/`--continue-on-error`.
Steam `LastUpdated` is captured and treated as an update signal; batches record
the profile revision and rebuilt environment root.

Tests 834 unit + 80 smoke; clippy 11 pre-existing warnings (deprecated
`fetch_update`, `chunks_exact`, `sort_by`). The whole session's changes are
uncommitted in the working tree at HEAD `2844595`; commit them on `dev` before
treating this entry as landed. Remaining are constraints: VFS existing-file
write isolation (provider limitation), mission-attempt inference/runtime
checkpoints/replay/semantic editing/emulator states (long-term; representation
prepared), and the USVFS licensing review (external).

### 2026-12-07 — December 7 review P0/P1 hardening (after `90f0f27`)

Locks: `save.lock` and per-root locks record session, pid and creation time; a
lock whose journal does not exist yet is stale only when its owner is dead past
a grace period, closing the prepare-stage race. Root locks record their save
root, refuse ancestor/child overlaps across sessions, and nested roots are
refused within one session.

Recovery: managed launches record the game pid on all three backends
(environment/VFS/native) and recovery refuses while that process is alive. End
and recovery persist `captured`/`restoring` states; a partial restore is
finished from the pre-session snapshot without being captured as new progress,
and a failed materialize is not captured either. Pre-session save snapshots are
hash-verified before live saves are touched. Session captures use the revision
actually launched as their parent, not whatever became active meanwhile.

Environments: hardlinked base files are documented and reported as *not* a
write barrier (`write_isolated` in status, UI and docs); `--copy` builds a fully
copied, truly isolated root; copied base files carry SHA-256 and verify by hash;
verification lists unexpected files under the environment root.

Updates: plans bind the reviewed artifact (URL, name, SHA-256, size) and
applying uses the plan, never the current cache, so a newer check cannot
substitute a release; batches are journaled with all pending items before any
mutation and rewritten after each result. Online policy: an online profile with
enabled mods requires `--acknowledge`/the UI checkbox, and the gate now applies
to environment and VFS launches as well as native.

Tests 845 unit + 80 smoke; clippy 11 pre-existing warnings. Interruption
coverage now includes an interrupted update batch (applied items roll back,
pending ones are untouched), the durable pending outline visible before
mutation, recovery from a finished capture without recapture, and recovery from
a failed materialize without inventing progress.

Update apply and batch rollback now acquire the manager run lock (the same
lock deployments and imports use), refusing a second writer; a test holds the
lock and asserts both are refused. Development folders can also be linked from the UI: enter the game-relative
target and pick the folder; the existing dev-link flow registers it in the
selected profile.

Mod development environment: the Health tab now lists in-place/dev packages
with file drift and Refresh baseline / Unlink actions (unlink is confirmed and
removes the package from every profile, trashing its record/config rather than
the source folder).

Mod development environment: dev links now have a lifecycle exit.
`dev-unlink <id> [--profile <name>]` removes the package from one profile
(keeping the package and config usable elsewhere) or from every profile and
moves the local package record plus mod config to the manager trash. The
developer's source folder is never touched. Tested for both scopes.

Profile bundles now carry each mod's imported source-tree identity
(`source_tree_sha256`, archive hash, file/byte counts). Import compares that
identity with the local library's `import.json` and reports
`content_mismatches` (CLI warning, UI status), so a bundle says when the local
packages are not the environment it reproduces; older bundles without identity
stay unchecked. Tested for match and mismatch.

Session progress summaries now include semantic GTA SA money and mission
transitions when the launched/captured revisions have metadata, in the session
end output, launch status and persisted history. Tested with two valid saves.

Managed sessions record the launched game's exit code (`game_exit_code`) on
native, environment and VFS backends; `saves session list` and the Health
history show it alongside the save diff. Together they are checkable gameplay
evidence per session. Tested.

Managed-session end now reports a `save_diff` (added/changed/removed/unchanged
files) between the launched revision and the captured progress, in the CLI,
JSON environment-launch output and the UI launch status. The diff is persisted
as `result_diff` on the session journal, computed for normal end and for both
recovery paths, so session history (CLI list and Health) shows past progress.
Tested by writing a save during a session, asserting one changed file and the
stored summary.

Save-session capture is now idempotent across a crash: the session journals a
`pending_capture_id` before the revision is written, and recovery adopts that
revision only when the live saves match it; changed saves become a new
revision. Tested at both the save-set layer (same id adopted until content
changes) and the recovery layer (no duplicate revision, pre-session set
restored).

Update-batch rollback is now resumable: the batch records `rollback-running`
before the first restore and each item's result is written as it completes, so
an interrupted rollback resumes with only the still-`applied` items; a completed
rollback re-run is a no-op (tested by starting from `rollback-running` with one
item already restored).

Native deployment rollback now has the same table-driven interruption matrix:
every durable journal prefix is replayed against a transaction that overwrites
one file and creates another, including the window where a copy completed
before its `copy=` line was written. Each case must restore the overwritten
file and remove the created one.

Interruption testing is now table-driven across every durable save-session
state (`prepared`, `materialized`, `captured`, `restoring`, `restore-failed`):
each is recovered from disk and must restore the pre-session set, capture only
`materialized` progress, leave no active session, and never recapture a partial
restore. Update batches also record a `results:` summary separating applied,
version-record failures, download failures, import failures and each skip kind.

The completion gate now has an independent `corpus` item: every enabled mod's
extracted source must exist and match its `import.json` (files/bytes; a hash
mismatch with the tree check), reporting missing sources as blocked and drift
as attention without relying on preflight.

A false "game updated" warning was fixed: a field added to the version record
(`steam_last_updated`, `exe_fingerprint`, `buildid`) is no longer treated as an
update, only a change between two present values is.

Live validation (read-only, 2026-12-07, live SA install): `preflight` across
all profiles — default, graphics-art/hd/overhaul, save-july-2026, vanilla-feel,
vanilla-fixes and vanilla-plus have 0 blockers; `stress-fixture` (a test
fixture) has 7. `doctor` reports 12 findings: a pending materialized run to
clean up, an active managed ModLoader profile, unmanaged folders matching
`improved_streaming`/`real_skybox`/`sa_urbanize` (adopt candidates), two absent
optional dependencies, and one missing in-place package source. No game was
launched in this pass; gameplay validation remains the open evidence gap.

The completion gate's online rung now records enabled-mod count, whether the
online mod risk is acknowledged, and whether a built environment is
write-isolated; online with mods and no acknowledgement is `attention`, matching
the launch refusal.

The read-only sweep was extended to every discovered install: the live default
profiles for GTA IV/EFLC, GTA V Legacy, Saints Row 2 and Saints Row 3 Remastered
all preflight with 0 blockers and 0 warnings (doctor findings 11/10/11/5); each
install's stress fixture is deliberately blocked and is not a play profile.
Coverage.md records both tables.

The shared recoverable transaction state machine is designed in
`docs/plans/transaction-engine.md`: shared lifecycle and invariants, the
existing per-system journals and durable states, a proposed `transaction`
module (typed journal, process-aware lock set, staged recovery), an incremental
conversion order starting with the lock set and update batches, and the
interruption test matrix. It changes no on-disk schema.

Step 1 is implemented: `crates/sa-mod-manager-engine/src/workspace/transaction.rs` now owns the durable lock
record, legacy-aware parsing, process-alive check, journal-aware staleness and
resource-overlap detection, with save sessions as the first consumer passing a
journal-state lookup. Behavior and lock formats are unchanged; the lock tests
moved with the code.

Step 2 is implemented: `transaction::Journal<T>` reads and writes a typed
journal atomically with a lifecycle label, and both the save-session and
update-batch journals now use it (formats and error texts preserved). Step 3
is done for save sessions: the typed `SessionState` vocabulary drives parse,
on-disk spelling, `is_finalized`, recovery matching and every state change via
`transition()`, which refuses to leave the terminal `finalized` state (tested).
Update batches carry a typed `BatchState` with the same terminal-transition
check for `rolled-back`. The recovery matrix moves to the shared module when
the vocabulary does. Bootstrap installs now use the shared `Journal` and a
typed `BootstrapState` (`installing`/`installed`, with the on-disk
`in_progress` field preserved for older manifests); only the native
line-oriented deployment journal remains outside the shared I/O.

Environment isolation gained a cheap true-isolation mode:
`environment build/rebuild --clone` clones large base assets with
FSCTL_DUPLICATE_EXTENTS_TO_FILE where the volume supports it (independent
extents, blocks shared until written) and copies where it does not, so no
hardlink remains and `write_isolated` is true. Stats distinguish cloned files;
the test builds, writes through the environment, and asserts the base file is
unchanged. (This machine's NTFS volumes rejected the ioctl, exercising the
copy fallback; the clone path is used on volumes that support it.)

The update pipeline has an explicit provider registry for the package-lifecycle
boundary: `update providers [--json]` reports manual/GitHub/Nexus/page with
direct-download, credential and conditional-GET capabilities, and the checker
skips an unknown provider kind with a reason instead of falling through.

Version pruning also trashes snapshot directories with no index entry after
the one-day transient window (shared `snapshot_age` helpers, also used by
save-set GC), leaving fresh directories for a live capture. Tested with an
aged orphan.

Version pruning is interruption-safe: it reconciles index entries whose
directory is gone before enforcing retention, and persists the index after each
removal, so history cannot promise a rollback target that was already moved to
trash. Tested by moving a version directory and pruning.

Version snapshots now carry their own tree digest (computed from the per-file
hashes at capture through a shared `tree_digest`), and rollback rehashes the
materialized snapshot before replacing the live source. A damaged snapshot is
refused with live files untouched (tested).

Library provenance is one report: `report provenance [--json] [--output path]`
lists each imported mod's package, shape/review, profiles, release version,
update source (kind/URL/confirmation/evidence), update policy, source-tree and
archive hashes, import file/byte counts, captured-version count and latest key.
Validated read-only against the live SA library.

Save revisions now carry semantic metadata from a checksum-valid GTA SA save at
capture/import time (slot, name, money, mission count); `saves set show` and the
Health revision list display it. Invalid saves add nothing. Tested with the
synthetic valid save.

The inspector is also reachable from Health's **Inspect save file…** button,
reporting slot/name/money/missions/checksum in the status line.

The IMG inspector is also reachable from Health's **Inspect IMG archive…**
button, reporting entry count, data size and out-of-bounds count.

Read-only asset inspection (first slice): `asset inspect <img> [--limit N]
[--filter TEXT] [--json]` parses a GTA SA `VER2` IMG directory — entry count,
sector offsets/streaming sizes, byte sizes and out-of-bounds entries — with a
name filter. Validated against the real 896 MB `gta3.img` (16,316 entries,
consistent total/offset bounds, `infernus.dff`/`.txd` found); a synthetic IMG
covers the parser. Editing archives remains manual.

Semantic save inspection (first slice): `saves inspect <file> [--json]` reads a
GTA SA save read-only — 0x31800 size check, additive checksum, slot, version,
name, money (block 15), mission count and on-mission variable address (block 1)
— with confidence notes. Validated against the real `GTASAsf2.b` on this
machine (checksum ok, v1.00 version dword, name “Ryder”, money and mission
fields plausible); a synthetic fixture covers the parser. Writing stays out of
scope.

Experiment digests remain compatible with records written before linked
artifacts existed: the artifact list enters the canonical form only when
non-empty, and comparisons name “linked save artifacts differ” when they do.

The experiment record's save-set section now includes the active revision's
semantic GTA SA save state (slot/name/money/missions); it is informational and
derived from the revision content, so the identity digest keeps using the
revision id/hashes rather than the parsed fields.

Game Research Harness artifact: `experiment [profile] [--output path] [--json]`
(also available as **Export experiment record** / **Verify experiment record**
in the Health tab)
writes one portable record tying together profile manifest identity, deployment
mode, environment built/stale/isolation/recipe/game version, the bound save set
with its active revision and capture provider (so runtime/emulator/input-lab
imports are named), each mod's imported source hash, the manager version, and a
SHA-256 digest over the identity-bearing subset only (timestamps, machine
paths and manager version excluded), so the same environment on another machine
compares equal. `experiment compare <a> <b>` compares two saved records without
reading a current environment (cross-machine/archive), naming the same
differences and exiting nonzero on mismatch; the JSON API exposes it too.
Tested for identical and changed records. `experiment verify <record>` re-collects the current environment
and reports a match or named differences (profile/environment/save provenance/
mod hashes), exiting nonzero on a mismatch. Verify also rehashes the active
revision's linked artifacts (file SHA-256 or directory tree digest), reporting a
changed/missing recording even though the digest covers the link-time hash.
Tested for identity collection, export, machine-independent digest,
source-change sensitivity, verify matching/mismatching and an edited recording.

Multi-game support has a conformance test: every adapter must answer the policy
surface (id/display, placement guidance, a save location source, snapshot/scan
kind, bootstrap kind, runtime logs, variant folder tokens), catching an
adapter that silently drops a strategy.

The library now has a narrow JSON embedding API (`sa_mod_manager::api`):
experiment record/verify, save-set revision index, save diff, and environment
status/verify. External tools get a stable text boundary without exposing
internal types; tested for parseable output.

The package now exposes a library: `src/lib.rs` holds the engine/CLI/UI modules
and `pub fn run()`, while `src/main.rs` is a two-line binary wrapper. Integration
tests and future hosts can use the library entry point. All tests and the CLI
smoke suite pass unchanged.

CI now builds, tests and lints the whole workspace (`--workspace`), so the
extracted `xvpe-*` crate tests run in CI rather than only locally.

The warning backlog is cleared: atomic `fetch_update` calls use `try_update`,
UTF-16 decoding uses `as_chunks`, and the three descending sorts use
`Reverse` keys. `cargo clippy --all-targets` is now zero-warning.

Internal architecture is now guarded: `tests/architecture.rs` fails if engine
modules (workspace/planning/parsing/model) import the UI or CLI, or if an
extracted crate depends on the application. Documented in
`docs/architecture.md`.

P2 extraction: the manager's four shared primitives are project-local crates:
`sa-mod-manager-content-identity` (`crates/sa-mod-manager-content-identity`,
serde + sha2; owns `TreeFile`, `PackageTreeManifest`, file/bytes SHA-256 and
`tree_digest`), `sa-mod-manager-file-system` (std only: staged, fsynced atomic
writes/copies with the Windows `MoveFileExW` write-through replace),
`sa-mod-manager-record-log` (typed whole-record journal with a caller-supplied
size cap; `transaction::Journal` maps its errors) and
`sa-mod-manager-subprocess-execution` (a `Tool` builder with piped/optional-null
stderr and `CREATE_NO_WINDOW`; every 7-Zip invocation uses it). They were
previously named `xvpe-*`, but canonical XVPE on `F:\repos\xvpe` defines
same-named crates as different contracts (tagged derivation, file-system trait
and backends, record-log strategy, subprocess trait and backends). Keeping the
identical names implied an interface the manager did not implement, so the
local crates are now explicitly project-local. Adopting canonical contracts is
a later migration with a real backend, not a rename; see the XVPE boundary in
`docs/architecture.md`.

P2 content storage has a shared `ContentStore` (`crates/sa-mod-manager-engine/src/workspace/content_store.rs`):
one verified file per SHA-256, idempotent, with the same on-disk object names
as before. Save sets are its first consumer (object capture, materialize
lookup, GC enumeration). The deployment backup store now writes through the
same store (bare-hex names preserved; verification added) and update version
history snapshots each file through it, hardlinking the stored object into the
version directory. Version history no longer hardlinks the *live* source into
a capture, and rollback materializes independent copies, so an in-place write
to the live library cannot rewrite captured history (regression test).

Save history now distinguishes capture providers: revisions record a
`capture_provider` (default `save-file`; `runtime`, `emulator`, `input-lab` or
`xvpe` for imported snapshots) and a provider-specific `capture_format`.
`saves set import --provider/--format` sets them, so future runtime and emulator
artifacts share the set/revision/object-store history while remaining
distinguishable from file captures. No storage or restore semantics changed.

The save-set diff is also in the Health UI: each set's **Revisions** button
lists revisions with From/To radio selections and **Diff selected** shows the
added/removed/changed paths. State is cleared when sessions refresh.

Linked artifacts can be unlinked in the UI with a per-artifact `× provider`
button, and `saves set show` prints each revision's artifacts and hashes.

Health can also import a runtime/emulator/input-lab/xvpe snapshot directory as
a new active revision using the provider/format fields above the revision list.

The Health revision list can also link an artifact: enter provider/format in
the row header, press **Link…** on a revision, and pick the file. The list
refreshes to show the provider name.

Linked artifacts can be detached with `saves set unlink` (artifact untouched),
and the Health revision list plus `experiment` output name the linked providers.
Tested for removal and a missing-link error.

Re-linking the same provider/format/path after the artifact is re-recorded
updates the stored hash in place instead of returning a stale link or adding a
duplicate.

Save revisions can link external experiment artifacts (Input Lab recordings,
machine state, transcripts): `saves set link <set> <rev> --provider <kind>
--artifact <path>` records provider, format, canonical path and SHA-256 without
copying. Duplicate links are idempotent; unknown providers are refused. The
experiment record includes the active revision's linked artifact hashes (paths
excluded from the digest), and doctor warns when a linked path is gone. Tested.

Save-set diffs now include semantic progress: when both revisions carry GTA SA
save metadata, the CLI and Health diff show money and mission-count changes
alongside added/removed/changed files. Tested with two valid synthetic saves.

Save history has a manifest diff: `saves set diff <set> <rev-a> [rev-b]`
reports added, removed and changed paths per root (paired by label when both
sides are labelled, else by position), comparing against the active revision by
default. It reads no save files or objects and works for imported snapshots;
self-diff is all-unchanged (tested).

Binding a save set now refuses when its active revision is machine state
(emulator/XVPE/input-lab), since that revision cannot become a play set; this
catches the mistake before the next launch. Tested with an emulator-state
revision made active.

Save materialization now preflights every object against its manifest hash
before deleting or writing anything in the target root; a corrupt or missing
object refuses the restore and leaves the live saves (including files the
restore would otherwise prune) untouched (tested by corrupting a stored
object).

P3 experiment contracts: `crates/sa-mod-manager-engine/src/workspace/capture_bridge.rs` declares what each
provider's artifact represents — file state, transient state, guest machine
state, and whether the manager can restore it — so a runtime checkpoint or
emulator save state cannot be mistaken for a plain, restorable save. Unknown
provider names are refused at import instead of stored as free text, and
materials/restores of a revision whose provider does not represent file state
are refused before the save root is touched (tested with an emulator state).
`saves set providers [--json]` lists the contracts. Tests 859 unit + 80 smoke;
clippy 11 pre-existing warnings.

December 7 review follow-up summary: every P0 and P1 source finding is
addressed in code and tests — COW contract and opt-in isolation, game-process
identity in recovery, process-aware locks, immutable update plans, batches
journaled before mutation, durable restore stages, label-paired roots,
environment drift inventory and hashes, online acknowledgement applied to all
backends, corpus completeness, and interruption matrices. The transaction
engine is extracted through locks, typed journals, and save-session/update-batch
state transitions. What remains needs the owner or a larger design: real
gameplay validation/representative plays, live housekeeping (pending
materialized run, adopt candidates, missing in-place source), the
bootstrap/native journal conversion, content/history/provenance consolidation,
XVPE extraction, and the USVFS licensing review.

User-facing claims were aligned with the real contract: the deployment-mode
label, Play-tab section header, build/launch hover text and the environments
docs no longer say a hardlink-based environment leaves the base untouched; they
state that writable formats are copied, large assets are hardlinked by default
(shared storage, not a write barrier), and `--copy` gives a full barrier.

Environments now bind the installed game-version record they were built
against; a later change flips `game_version_changed` and `stale` (only when
both the built and current values exist, matching the mod-update rule), and the
version is part of the recipe digest. Tested by rewriting the version record
after a build.

Environment builds now recover from their own interruption: the manifest is
written before staging is renamed into place, so a crash in that window leaves
a manifest with no root; a retry discards it instead of refusing forever, and
stale staging folders older than an hour are removed (staging names include the
process id). Tested by planting an orphan manifest and building.

Support bundles now also include `provenance.json`, and the JSON API exposes
`api::provenance`.

Support bundles include `experiment.json` (best-effort) alongside state,
doctor, gate and environment, so a diagnosis carries the reproducibility
digest. Test and README updated.

`update gc` now prunes downloaded update archives older than 90 days (they are
re-fetchable from the plan's bound URL/hash) and reports the count. Tested with
an aged and a fresh download.

`saves set gc` also collects revision directories with no index entry (an
interrupted capture) once their newest file is older than a day, leaving fresh
directories for a live writer; the report includes the orphan count. Tested
with an aged orphan and an indexed revision.

`gc` now sweeps atomic-write debris: `*.staging-*` files under the manager
state older than the transient window are collected (fresh ones are left for a
live writer), without following directory links. Tested with aged and fresh
staging files.

Doctor also flags a profile bound to a set whose active revision is machine
state (`saves.bound-machine-state`), catching bindings made before the binding
rule existed or a set whose active revision changed after binding. Tested
against emulator and save-file active revisions.

Doctor also scans save-set histories: a revision file with neither an object in
the shared store nor a legacy `roots/` copy is reported as unrestorable
(`saves.objects-missing`), with re-capture advice. Tested with a synthetic
index and a legacy-copy exemption.

Doctor also reports version-history entries whose snapshot directory is gone
(rollback would fail) and suggests `update gc`, complementing the prune-time
reconciliation. Tested with a synthetic damaged index.

Doctor now diagnoses environment-mode profiles: it reports a missing
environment, a stale one (profile or game version changed), a hardlink-based
build (not a write barrier) and a missing recipe digest, each with the rebuild
action. Tested with a synthetic stale/hardlinked manifest.

The completion gate is also in the Health tab: Measure gate runs
`collect_completion_gate` for the selected profile and lists each rung with
status and detail (attention/blocked highlighted), noting when the measured
profile is no longer selected.

The completion gate gained an `environment` rung. Native/VFS profiles pass,
saying no environment is required; environment profiles report built state,
write isolation, recipe digest, game version and staleness, and are attention
when the environment is missing, stale, hardlink-based or lacks a recipe.
Tested with a pure decision test and the gate fixture.

Isolated builds now preflight free space: with a real block-clone probe on the
destination volume, a build that will copy reserves the base install's size
(plus 256 MiB) and refuses up front with a `--hardlink` hint; clone-capable
volumes only need the reserve. `disk_space_shortfall` is tested, including
saturating arithmetic.

A failed environment build now drops its partial staging tree immediately via
an RAII guard (disarmed only after the successful rename), so a disk-full copy
does not leave a large half-built directory; tested at the guard level.

Environment builds report progress: `CowBuildProgress` (phase, files
done/total) is passed through an optional callback, the UI shows it with a
progress bar while the worker copies/clones, and a test asserts base, overlay
and finalizing phases with done==total. This matters now that the default
build copies instead of hardlinking.

Environment builds are now isolated by default: `CowBuildOptions::default()` is
clone-preferred with copy fallback and no hardlinks, and `build_environment`
uses it, so the UI's Build/Play path and the CLI default produce a true write
barrier. `--hardlink` (CLI) restores the old shared-storage mode; `--copy`
forces pure copies. The default-build test now asserts zero linked base files,
and README/docs/UI state the new default.

Environment verification now reports the recipe digest and game version it
verified, and `environment verify --recipe <digest>` fails on a mismatch, so a
recorded recipe can be asserted on another machine or in CI.

Reproducibility: the environment manifest now carries a `recipe_sha256`, a
stable digest over the profile hash, base layout (path/size) and each overlay
file's SHA-256 and owning mod. It deliberately excludes build mode,
timestamps and machine paths, so a hardlinked and a fully copied build of the
same inputs share a recipe; `environment build`/`status` print it. A test
builds the same profile in link and copy modes and asserts the digest matches,
and reordered entries hash identically.

Environment verification gained an opt-in strong identity for hardlinked base
files: `environment build/rebuild --hash-links` hashes them at build time, so
verification detects an in-place write through the shared inode (a test writes
through the environment and expects `changed`); copied files were already
hashed, and unexpected files are inventoried. `docs/plans/coverage.md` has a 2026-12-07 live GTA SA
snapshot measured with `report gate` and `preflight` (0 blockers on every real
profile; plan-reproduction numbers remain the 2026-12-03 fixture sweep). Tests
849 unit + 80 smoke.

2026-12-08 second reliability/evidence pass (after the external December 8
review):

- Update rollback now persists each item's rollback identity and authorized
  archive SHA-256 before mutation, restores every mutated/failed status, retries
  failed restores, and derives its terminal state from what was actually
  restored. A local archive must match the planned digest; a plan without one is
  skipped rather than authorized by URL.
- Save sessions record the game PID plus creation time, refuse to end while that
  process is alive, fail closed on unknown ownership, write lock records
  atomically, serialize root acquisition, and use the same identity check during
  recovery. Online readiness is evidence-based (`verified-clean`,
  `authorized-offline`, `risk-acknowledged`, `unknown`).
- GC retention is deterministic with a transaction-id tie-break; environment
  verification blocks unexpected executable content.
- Project-local shared primitives are renamed `sa-mod-manager-{content-identity,
  file-system,record-log,subprocess-execution}` because canonical XVPE defines
  different contracts under the old names.
- Derived semantic editing: checksum-valid GTA SA saves can change name/money
  into a new verified file; VER2 IMG entries can be extracted and added/replaced
  into a derived archive with untouched-entry byte verification. Sources are
  never written.
- Experiment evidence: linked artifacts are validated (canonical InputTrace
  TOML/JSON shape, emulator state identity); specifications are separate from
  observed records, sessions and labelled attempts.
- Typed package operations bind an update plan digest through proposal,
  authorization, execution and an independent re-read for verification.
- Package discovery browses the imported library with source, membership,
  compatibility and last-update state.
- The game runtime bridge protocol is implemented manager-side (heartbeat,
  PID+creation time, manager-owned staging, response path/hash checks); the
  per-game hook remains separate work.

Follow-up additions: typed operations now also cover library import
(`operation propose-import`, `import --operation`) with a package content
identity and analyzed-plan digest, and `operation list` exposes recorded
operations to humans and AI. PCSX2 is a concrete emulator target: `.p2s` states
are validated as ZIP containers with the PCSX2 version marker and can be
imported as single-file machine-state revisions. `asset verify` reports every
VER2 structural problem, and the live `gta3.img` (16,316 entries) verifies.
Doctor fixture cleanup retries Windows scanner races so a passing check is not
reported as a failed test at teardown.

### 2026-12-26 — game support lives in packages (extensibility review)

The program knows what a game is and not which games exist. A test for each
promise is listed in `docs/architecture.md`.

- The code is a stack of crates, and the compiler keeps the direction:
  `foundation`, `packages`, `engine`, `desktop`, then the two programs. The
  engine cannot reach the window or the command line.
- No game is built in. Without a package the program reports that game support
  is missing; a refused package, an operation no plugin has and another contract
  version each have their own message. An environment is no longer built for a
  folder no package knows.
- Codecs come from plugins only. An id that is malformed, declared twice or
  claimed by two packages is refused when the packages are loaded.
- One archive operation, `archive_format`, serves deployment and the `asset`
  commands, for every game whose package has it. The San Andreas one is gone.
  A new entry or a removal is planned by the plugin, written by the program and
  compared with the original byte for byte.
- Every capability file refuses a field nothing reads, `infrastructure.toml`
  included.
- Saints Row: The Third and its Remastered share `saints-row-3-saves`: how saves
  are named and laid out, the checklist and the map. The saves of the Remastered
  had no layout once the game folder was known, because all of that lay in the
  original game's package.

- No loader or tool is named in the program either: ModLoader, CLEO, ASI, OpenIV,
  ENB and ReShade are package data and modules. The format of OpenIV's packages
  moved from the engine into a module of `openiv-payloads`
  (`tool-package.toml`), and the files of ENB and ReShade into the package
  `graphics-overlays`.
- What content is and where it goes are separate. Shared rules name a kind of
  content and `[routes]` of each game says which of its folders takes it, so GTA
  IV, GTA V and the Saints Row games no longer have San Andreas destinations.
- Names that changed keep working where they were published: package fields and
  ids, settings, `modloader prune`, `oiv inspect|export`, `--no-modloader-profile`
  and what modules are asked. `published_names.rs` holds them all.

What is left is Phase 6 of `xvpe-migration-plan.md`, a repository for each game: it
waits for Phase 5 and for repositories that only the owner can create. Archives
that Grand Theft Auto IV and V and the Saints Row games ship are mostly encrypted
or packed as one block; their packages refuse those.

### 2026-12-28 — save editor: changes that change nothing, and slow reviews

Found by running every preset, every category of the checklists and values at the
edges on copies of real saves of San Andreas, GTA IV, GTA V and Saints Row 2.

- An edit, a preset or `--set` that asks for what the save says already is refused
  and writes nothing. It used to write the same file again, with a backup and an
  edit to take back.
- `saves preset --list <save>` says for San Andreas too how much each preset still
  changes, and a complete collection is no error any more.
- The health preset of San Andreas fills the bar this save has. It wrote 200, and
  the longest bar is 176.
- One change that cannot be made is found on the decoded bytes. The save was packed
  once for each guess before, which takes a second each time in GTA V.
- A value the save can hold but the game never gives is told with the limits of
  `save-editor.toml`. Limits are told by the name of the value.
- "Take all" of the comparison takes a list of named values of any length.

Known and left: taking back San Andreas territories leaves the gang strength of the
zones as the mark set it, and taking back the stunt jumps of GTA IV and GTA V leaves
them found. The checklist and the percentage are as before in both cases.

### 2026-12-28 — the map of Saints Row: The Third has everything on it

- The map of the Remastered shows all 471 places of 14 categories, in 5 districts with their
  neighborhoods. It was a picture without a mark. `map`, `map --regions` and `map --route --by air` work for
  it, and what a new save brought can be shown on the map. The places are read from the zone files of the
  installed game and are not in the package ([saints-row-3-city.md](../formats/saints-row-3-city.md)).
- Its 154 blocks have the color of the gang that holds them. A block belongs to the player when the
  shop, activity, gang operation or crib in it is done.
- A package can say `ids = "records"` where a codec knows things by the numbers of the save, and `won_by`
  and `districts` where ground is won by what is done on it (`docs/package-authors.md`).
- Its stunt jumps and barnstormings can be marked in the save. Marked in the older of two real saves, the one
  jump and the one barnstorming between them give the same bytes that the game wrote. A marked save has not
  been loaded in the game yet.
- The first page of the save editor has 95 values of it by name and with their units: money, respect, shots,
  kills, vehicles, distances, stunts and activities. It had none. The money can be changed, there or with the
  preset `money`. The statistics can only be read, since the game keeps them for the whole account as well.
- Five items said to be off Loren Square are named after Sierra Point, where they are.
- A city that is all the player's keeps the colors of its map; only the outline of the ground is drawn.
- `map --route --from` refuses a place that is not on the map, and says how far the map goes.
- `progress` says advice that all open items of a category share once, above them.
- Figures of the save editor that can only be read have their thousands apart and two decimals at most.

Not checked: the original game, whose archives are packed with zlib and are refused, and a save with a part of
the city taken. In the three saves at hand all of the blocks are taken, or none. The save has no place of the
player, so a route needs `--from`. The game's roads are not read, so there are only ways through the air.

### 2026-12-28 — Saints Row: The Third says when and how

- The checklist and the map say of each of the 36 targets how to draw them out, of each of the 30 wanted
  vehicles where it is and who guards it, and of each of the 26 survivals who attacks. All of it is from the
  tables of the game, which its messages confirm.
- In a new game it no longer says that survivals, targets, vehicles and challenges can be done now. The mission
  that opens each is named, and which set of targets is open is read from the save.
- Jake is in Salander and not in Camano Place, Ulysses in Salander and not in Henry Steel Mills, as the phone of
  the game says of both, and Randall's hood is called Port Pryor.
- 28 of the vehicles and 34 of the targets are on the map: at the point where the game puts them, or in the
  middle of the hood they drive around in or are drawn out in.
- Every category of the checklist has a symbol of its own.

### 2026-12-28 — Saints Row 2 says where the vehicles for the chop shops are

- Each of the 40 names the district it drives about in, its cash and its respect. They had one sentence for
  all, and the map marks only the shop. The table of the game and its descriptions agree on all 40.

### 2026-12-28 — Saints Row: The Third says what each mission brings

- Every mission that pays has its cash and respect, and what it unlocks: homies, cribs, weapons, vehicles and
  outfits, with both sides of a choice.
- The Saints HQ and the homies Space Brutina, Aisha Brutella and Johnny Tag name the mission they come with.
- Two stores of Loren Square are bought in the mission "Takeover the City", and no longer said to be for sale at
  their icon. The one of them that was called "Friendly Fire MMP03" is a Friendly Fire.

### 2026-12-28 — what is said of an item finds it

- The search of the checklist, that of the map (`map --search` as well) and the one over everything look through
  what the package says of an open item: where it is, when, who calls, what it needs and what it brings, in every
  game. The row shows the words that were found. The risk is left out, since it is the same for a whole part of
  the map, and so are the price and the steps.

### 2026-12-28 — Saints Row: The Third says what everything pays

- All 56 activities have their cash and respect. Pierce, Angel, Kinzie and Zimos come with one of them, which the
  checklist now names; it said "with a mission of the story", and that they can be had in a new game.
- So have the 36 targets, the 30 vehicles with the lists they belong to, and the 41 challenges. Each of the 64
  stores says what it earns in an hour and how much cheaper it gets.
- What is left to pay for each weapon, the six upgrades of the strongholds and the two hideouts that are for
  sale have their prices. The preset `money` raises the money to $6,000,000, since all of it costs $5,648,650.
- The Reaper Drone counts as fully upgraded with its two upgrades. The checklist waited for a third.
- Ten of the 22 weapons say after which mission Friendly Fire sells them, or which mission gives them.

### 2026-12-28 — Saints Row 2 says what Gentlemen of the Row gives

- 20 missions and 15 activities name what the mod gives in place of the stock reward or beside it, from the tables
  of the mod. 26 entries said only that the rewards can differ.
- The tricks say what several of them bring together, and the muggings what 30, 50 and 60 of them do. CDs and races
  name what the mod gives.
- Mr. Wong comes with "One Man's Junk..." and takes the place of Legal Lee in the mod. The checklist said that Legal
  Lee comes with "Airborne Assault".

### 2026-12-28 — a renamed copy of a save is a save

- The save editor, the checklist and the map know a copy by the name within its own: `SGTA50000.bak`, which GTA V
  writes beside its saves, `slot1.b (2)` or `before the heist SGTA412`. Only the whole name was compared, so a save
  of GTA IV or V under any other name was none. The size and the content are checked as before.
- A file that is no save of a known game is refused with what to do about it, in the same words in the window and in
  the commands. The commands spoke of package save layouts and of save codec editing.

### 2026-12-28 — San Andreas says what everything brings

- More than 220 items of the checklist name what they bring: money, respect, the vehicles that are parked on the map from then
  on, and what an asset earns a day. 11 entries did. The races say that the last of all 25 pays $1,000,000.
- The export lists name their ten cars each, where they said "the cars on the board there".
- It is read from the game's mission script; how, and what was left out, stands in `docs/formats/gta-sa-progress.md`.
- Marking Kickstart in a save also parks its Dune. The game does that with the first win only, which it knows by the
  same flag, so the car was lost for good.
- A gang district says what it earns: about $95 a day, and $190 once the other two cities are open. The hours, days,
  skills and prices of the whole package were compared with the script; only the lung capacity for Amphibious Assault
  was vague.

### 2026-12-28 — GTA IV says what its missions pay

- 107 story missions of GTA IV and its two episodes name their money, where the checklist gave it for three. It is read
  from the table in the mission scripts; how, stands in `docs/formats/gta-iv-save.md`, "What a mission pays".
- The nine assassinations and the three triathlons name theirs as well.
- Amounts are written with the sign of the money, as in the other packages.

### 2026-12-28 — the snapshots, horseshoes and oysters say what they pay

- Each brings $100, and the last of a kind $100,000 more, which the checklist of San Andreas did not say. A horseshoe
  also adds to the luck. It is from the reversed source of the game, and was not checked in play.

### 2026-12-28 — Saints Row: The Third says what its survivals pay

- Each of the 26 names its cash and respect, from the easiest fight to the hardest, added up from the waves in the table
  of the game. The table and the save are joined by the objects of the city.

### 2026-12-28 — the map shows where the vehicles of a mission wait

- A mission, race, school or stadium event of San Andreas that brings vehicles shows small dots where they stand, once
  it is pointed at or selected: 63 vehicles, read from the car generators of the game's script. `map --marker` counts
  them.
- `[[places]]` of `world-map.toml` can belong to certain items: the codec names `category/item` with each place. One
  place is no longer counted in the plural.
- Their number in the card is a link that brings all of them into view, beside the card where they fit and on the whole
  map where they do not. The way to the next stop of a route now does the same: one end of a long one was out of view.
- A handful of such places are larger and lie on the other marks. The 569 houses for the burglary stay under them.

### 2026-12-28 — the card of a mission says what it opens in turn

- On the map, a mission of the story names the missions it leads to, each a link to its own card, and what else it opens:
  who gives missions from then on, and the things to do by their kind, the largest first. What can no longer be done
  after it stands there as a warning. It is what the story card of the checklist knew, and the next missions besides.
- A mission that waits for several others is named by the last of them on the way through the story.

### 2026-12-28 — the Steam page tells what each session brought

- A session names what the saves say was done in it, with its length, the achievements and the mods, and opens to all
  of it: also the way to its places on the map and to what changed since. It is the row that the Overview has.
- The page has two columns in a window of half a screen too. The chart of the months fills its width, gives the hours of
  the longest one and always names the last.
- A game without achievements says so, and offers no pages about them.
- "Nearest to done" leaves out what waits for the story, and what the story takes back again. The
  checklist says "better later" of such a category, where it said "all now".

### 2026-12-28 — the settings of a profile are cards

- The drawer "Profile" below the list of mods has a card each for the name, all mods at once, how it starts, comparing,
  and copying, passing on and deleting. A field shows what is kept, and "Save" stands beside it only when it was
  changed. Before, the start options stood in grey behind an empty field, and saving that took them away.
- "All off" and "All on" remember which mods were on until the manager closes, and one click brings that back.
- "Shared files" looks by itself, beside the window, and names the mods by their titles: who wins over whom, with a
  button that turns it round, and a chip for each mod that has a file which no order can decide.
- "Folders" is a card for each mod that says where its files go, and opens to leave a folder out or send it elsewhere.

### 2026-12-28 — what is better done later is not named next

- "Next up" and the tag on the map named an assassination of GTA V whose own note says to wait until the ending, because
  it was nearer than the main mission. A risk with an `until` that is still to come now puts an item behind everything
  else that the game's 100% needs, and where only such items are left they stand under "Better later".

### 2026-12-28 — a long name leaves the figure at the end of its row readable

- In "Next up" of Saints Row 2, "Septic Avenger (Suburbs Expansion), level 1" ran over the distance. A name with
  something behind its brackets gives way in the middle now, so the level stays, and any other ends where the room does.

### 2026-12-28 — Saints Row: The Third says what exploring pays

- Collectibles, stunt jumps, barnstorming and the explored hoods name their cash and respect, from three tables of the
  game. The gang operations are the one kind left whose pay no table was found for.

### 2026-12-28 — the save editor of San Andreas has the reward vehicles as switches

- "Vehicles parked for you" lists 28 of them, single ones and sets, by name, with what brings each: Hydras, Hunters, Rhinos, and the cars and
  boats of the schools and the stadiums. Each is a car generator of the save, which the game's own script switches the
  same way. The save after 8-Track was won in play shows it for two of them.

### 2026-12-28 — typed backup settings stay

- "Snapshot now" and a restore read the backup settings again and took away what was typed and not saved yet. It stays
  now until it is saved or another profile is opened, and the button to save it is there only while something changed.
- The Saves page has its settings below the saves, and the Play page has the three cards about the game folder beside
  each other, so that no column ends in a gap.

### 2026-12-28 — the map keeps quiet about what would be lost

- What the story takes back again is drawn like what comes later and is called "better later", on its card and in the
  list. In San Andreas the 29 open gang territories hid the next mission and everything else in Los Santos.
- A closed area in several parts has its words once, on the largest part, and the sign alone on the others.

### 2026-12-28 — long lists have a heading for what their names share

- From 20 rows on, "Binco: Green Hoody" stands as "Green Hoody" below "Binco 50", and four columns fit where three did.
  It needs no word in a package: names with the same beginning before a colon are enough. What begins like no other
  stands above the headings, and missions that go back and forth between people keep the order of the story.

### 2026-12-28 — the save editor says "None" where there is nothing to count

- The ammunition of a weapon that nobody carries was shown as -1 in GTA V, with a note that explained it. A package
  can name such a number now (`none` beside `min` and `max` in `save-editor.toml`), and the editor, the comparison,
  `saves values` and `saves diff` say "None".

### 2026-12-28 — the saves of a history are read side by side

- The curve, "What changed" and the sessions waited for each save of the history in turn: 3.5 seconds for the 49 of
  Saints Row 2. Up to eight are read at once now, one of the same content once, in the window and by
  `progress --history`. The titles and places on the Saves page are read the same way.
- `each_of` moved from the map code to the foundation (`at_once.rs`), so that there is one such helper.

### 2026-12-28 — routes over a whole map are shorter

- The order of the stops is found by looking only at the places near each stop, so there is time for many more tries.
  GTA V: 236 km and 4 h 16 min in place of 251 km and 4 h 25 min for 390 stops; Saints Row 2: 92 in place of 95 km for
  325. The routes of San Andreas and GTA IV with 51 and 99 stops were as good as they get, and stay within 100 m.
- With one kind at a time GTA V takes 9 h 8 min in place of 9 h 25 min.

### 2026-12-28 — the rewards of Saints Row: The Third agree with what a save was given

- The prototype tank and the STAG N-Forcer are no longer promised: the missions that name them are done in both late
  saves, and neither was given. The gimps, and the gangs and cars that come with three of the cribs, are named.

### 2026-12-28 — a long route is planned beside the window

- With the better order a route through 390 places takes about 0.4 seconds, and the window stood still for it. More than
  60 places are planned on a thread of their own now, also when the way to travel is changed; "Planning..." stands where
  the button was. A save that comes meanwhile gets a route of its own.

### 2026-12-28 — an opened list says where to go for what is missing

- What everything missing in a list shares stands once below its name: "Where: Vipluxuryringtones.com, in any internet
  café" for the ringtones of GTA IV, the reward for all 200 pigeons. The command `progress` did so
  already, the window did not.
- The heading of a shop within a list says where the shop is: "Binco 50, Ganton, Las Venturas and San Fierro".
- A line that has no place on the map and no price says how the thing is got: "Combine, two full lists of the chop shops".
- The clothes, tattoos and music of Saints Row 2 name the districts of their stores.
- "of 1272" and "All 1522" were the last counts without a comma.

### 2026-12-28 — the map shows the shops, and the checklist leads to them

- San Andreas has 523 things to buy, and none of them had a place. The 78 shops are on the map now: square marks with
  the sign of what they sell and a bar for how much of it is done, hollow while the story keeps them closed.
- A click opens a card with what is still to get there, each price, what all of it costs and whether the money is
  enough, the other shops of that name with their distance, and the way to the checklist.
- The list "Places" beside the map has the 19 names. A click shows all shops of one name and opens the nearest.
- "Where to get these" beside the heading of a shop in the checklist opens the map there, and so does a click on a
  piece of clothing. The search on the map finds shops by what they sell: "savanna" finds Loco Low Co.
- `[[places]]` has `listed_under` and `named` for it (package contract 1.7). Doors and lists of goods come from the
  installed game; the proof is in `docs/formats/gta-sa-progress.md`.

### 2026-12-28 — the last rewards of Saints Row 2 say what unlocks them

- Every ten CDs give one, and 5, 7, 12, 16, 21, 23 and 30 of the 45 territories, from `items_3d.xtbl` and `Hood_Awards`
  in `gameplay_constants.xtbl`. Zombie Carlos comes after "Red Asphalt". They no longer stand under "Can be done now".
- The news helicopter is Mr. Wong with Gentlemen of the Row, not Legal Lee.

### 2026-12-28 — the small things that GTA V counts say how they are done

- "Miscellaneous" and "Friend activities" add 1.25% for each entry, and most were only a name. Each says now how it is
  done, and that 25 stunt jumps, 25 flights under bridges and 8 knife flights are enough.

### 2026-12-28 — the card of a mission names nothing twice

- "Also opens" leaves out what the card says already: the mission itself on another list (its medal, its aims, playing
  it together), the missions under "Leads to", and what the reward names. "Caida Libre" had eight entries and has two.

### 2026-12-29 — the garages of San Andreas can be filled

- The save editor lists what stands in the garages of the houses, with its colors, for every garage that the game keeps
  open. A place takes any of 160 vehicles, and the hangar at Verdant Meadows aircraft as well.
- A new model takes the flags of its handling along and leaves the parts and the paint of the one before. In an empty
  place it stands beside the others, and a full garage refuses it.
- A menu with more than 24 names has a search field.
- Not tried in the game yet: how it takes a vehicle that the editor put there.

### 2026-12-29 — the map shows what no checklist has: things to do, every door and the pickups that come back

- Owner: "make sure to include areas not usually included on game maps, for example the pool minigame [...] the arcade
  game, strip clubs, places you can dance or do low ride [...] also all interior entrances and exits", and "for games
  like SA where there are places with pickups that always swap, show those too".
- San Andreas: 14 kinds of things to do (arcade machines with the game that each plays, pool, dance floors, strip clubs,
  the lowrider meet, casinos, betting, basketball, weights, cranes, flights, trains, food), 220 doors with the name of
  what they lead into, their hours and what opens only on a date or in a mission, and 374 pickups.
- GTA IV and its two stories: 217, 217 and 216 weapons, first aid packs and body armours. Saints Row 2: the three pimp
  canes in the Ultor base. Saints Row: The Third has none in its city.
- GTA V keeps its places in compiled scripts, so they go into the user's own `map.toml`, which can have `[[places]]` now.
- `[[places]]` needs neither `items` nor `position`, and has `symbol` and `only_with`; a codec gives
  each place a name and a note (package contract 1.8). The list "Places" has an eye for each heading, and the search
  finds a single place by its name or note: "duality" finds the arcade machines that play it.
- `map --places [--search] [--region] [--json]` lists them.

### 2026-12-29 — the rewards for the tricks of Saints Row 2 ask for what the game asks for

- The flags of `diversion_unlockables.xtbl` are read: `max_` is all stars of a trick and `min_` one of them. A save that
  has the rifle with two stars in some of its tricks says so. The hat, the jacket, the falls and the Bandit name their tricks.
- Carlos of Gentlemen of the Row waits for "Corporate Meltdown" only. A save with "Visiting Hours" done does not have him.
- The third set of gang cars came between 29 and 31 territories in the saves of an evening, as the table says (30).

### 2026-12-29 — the history has what is saved while the game runs

- With a save set, the saves of a session that did not end yet are read from the folder of the game, those that the set
  does not have. "Your sessions", the chart over the saves and `progress --history` show an evening while it is played,
  and one that was cut off before the next launch keeps it.

### 2026-12-29 — what is sold stands under its shop, and Health speaks plainly

- A long list of things to buy has a heading for each shop, also where the names do not begin with it: "TransFender 19".
  Beside it stands the nearest one as a link to the map: "Nearest in Temple, 1.6 km".
- On the map the places without anything of the checklist, such as doors and weapons that lie about, are smaller,
  have a dark edge, and come and get their names later than the shops. A door that leads to a shop is told by the shop.
- Health, "Save sets": what the open profile plays on, each set with its states, what came since a state, and the games
  that were played on sets, in words and no longer as records. "Trash" calls a removal by what was removed, and "State
  backups" says before which change a copy was made.
- The picture tool has `cards=` for cards that fold away.
- A test that starts a game no longer opens a terminal window, which took the screen from a real game.

### 2026-12-29 — a vehicle in a garage of San Andreas can be made proof against damage

- Each vehicle in a garage says what it is proof against, and takes one of five kinds of damage or all of them.
- The codec of the save knows fields of some bits, as the layouts do. The byte of a stored vehicle has two of them now
  (`proof` and `part_flags`), where it was one number.
- Not tried in the game yet.

### 2026-12-29 — the stores of Saints Row 2 say what they sell

- 14 chains with 30 stores are places of their own on the map of Stilwater: what is left in each of the clothes, tattoos
  and music, 1,262 things with those of Gentlemen of the Row, with prices and the way to the nearest. It is data only: the
  codec of the stores names each, and the checklist names the chain of each thing.
- A square mark steps aside for the round one of an item at the same place, such as the store that can be bought.

### 2026-12-29 — comparing two saves leaves out what is about nothing

- A value that one save does not have and that is 0 or "no" in the other is no difference: the four empty places in the
  garage of a house bought since, or the ammunition of a slot that is not there.

### 2026-12-29 — the save editor of GTA IV gives weapons

- "Weapons" has a row for each slot in use, with the weapons of that slot to choose from, and "A weapon in every slot"
  fills the empty ones with the most rounds. In the main game only: the episodes have weapons of their own.
- `edit = { one_of = [0, 7, 9] }` in a layout: only these numbers, in place of `min` and `max`.
- Not tried in the game yet.

### 2026-12-29 — every save that is shown has a name

- The Save button names a save by what the game calls it, how far it is and when it was written, also one that its menu
  does not list: an older save of the save set and a file from another folder. Saints Row 2 gives its saves names of
  thirty digits, and those stood there.

### 2026-12-29 — Next up knows the nearest shop

- "To buy nearby" stands below the nearest things of each kind: the nearest shop with something of the checklist that can
  be bought now, how many things that are and what they cost: "On the Rag, 26 to buy, $3,495, 240 m". A click opens it on
  the map. It is left out while the list is narrowed to a region, to one character or to what the game counts.

### 2026-12-29 — a long save name keeps its percentage

- Where the name of a save does not fit on the Save button or in its menu, the name of the mission gives way, and how far
  the save is stays, as does the sign of the menu. The button is wider in a wide window.

### 2026-12-29 — what a choice in Saints Row: The Third takes away

- The game pays what a mission unlocks once, also when it is played again. So Josh and Nyte Blayde are told as missed
  once Josh was handed to Cyrus, and so is the prototype that was given up in "My Name Is Cyrus Temple"; before those
  missions the checklist says what they decide.
- The other end of the Syndicate tower stays open, because the mission played again brings its achievement. It is ticked
  then, though its bonus does not come, and the note says so.

### 2026-12-29 — a route through the shops

- "Plan a shopping route" stands beside "Shops" in the list of places on the map, and "Route through the shops" over a
  category that is sold in shops: Clothes, Tattoos, Food. The route leads from shop to shop with something left that can
  be bought now, of each name to the nearest one, and says at every stop how many things that are and what they cost, and
  over the list what all of it costs beside the money of the save. It can be reordered, shortened and followed like every
  other route, also in the small window beside the game.
- "To buy nearby" in Next up prefers the shop where the money is enough for the most among those about equally near, and
  shows a second one where there is room.
- "What changed" passes over a save from which nothing differs: whoever saves twice in a row sees what was done before
  that, and not "Nothing on the checklist changed".
- On the map of the Overview a spot with several things of one name writes that name once.
- Telemetry tells a run that crashed as such in "Recent activity" too where only Windows recorded the crash; the chart
  did so already.
- "Turn on for all Steam games" passes over a game that has launch options of its own and names it, where it stopped and
  changed nothing. An entry of the manager with an older path of its programs is written anew without being asked twice.

### 2026-12-29 — Saints Row 2 as the game that is played has it

- With Gentlemen of the Row the rewards go by what that mod gives: "Silenced Pistol, mug 60 people" in place of
  "Paintball Mask, or the Silenced Pistol with Gentlemen of the Row". What missions, activity levels, races, tricks and
  finds bring has the same: "Level 6: Luz as a homie". A save of the stock game reads what the stock game gives.
- Carlos was offered as something to do since "Visiting Hours", though that mod gives him with "Corporate Meltdown". Mr.
  Wong, Jane Valderama and the notoriety that falls faster follow that mod as well.
- For packages: `[[wording]]` in `progress.toml` and `story.toml` has other names and texts for some of the saves, and
  `only_for` in an `[[available]]` table other conditions. The contract is 1.9.

### 2026-12-29 — shares are percentages in the save editor

- Damage, sprint, notoriety and the discounts of Saints Row 2 are shown and typed as percentages: "15%" and not "0.15".
  The save keeps its number. A package asks for it with `percent` in `save-editor.toml`, in contract 1.9.

### 2026-12-29 — Health in plain words

- "Is this profile finished?" stands where "Completion gate" was. It answers its questions when it is opened, beside the
  window and not while the window waits, and lists what is in the way first, then what to look at, and what is in order
  last. The two questions about the manager itself stay with `report gate`.
- "Older versions of mods" was "Update retention": see what would go, move the rest to the trash. How many stay for each
  mod is remembered. "Folders of your own mods" was "Development links".

### 2026-12-29 — a route for the time that somebody has

- A route through all that is left had 240 stops in Saints Row 2 and 390 in GTA V. Over the list of its stops stands how
  long it may take now: 15 or 30 minutes, 1 or 2 hours, or all of it. With a time it leads through as many places around
  the player as they get done in it, and keeps the others for later. How many that are goes by the last ten hours of
  playing: how long one thing of the checklist took, with the way to it. Two minutes are reckoned where that is not known.
- Once its last stop is done, "Another 30 min" plans the next stretch from where the player is then.
- The choice stands on the card "Your route" of the checklist and of the small window too, and holds until another one
  is made.

### 2026-12-29 — what is to be done stands before what is only there

- Doors, weapons, health and other places with nothing of the checklist are small coloured squares until the map is near
  enough for their signs, and grow into them. Under the pointer, and while the list "Places" is open, they show their
  signs from afar as well. None lies on the dot of the player any more.

### 2026-12-29 — yes and no in the save editor

- What a save has as true or false is told as "Yes" or "No" everywhere, as in the list of changes and in `saves values`.
  "Never gets tired: true" stood beside "Free resprays: No".

### 2026-12-29 — a search takes words in any order

- The checklist, the map, its places and `map --search` find a thing when each word is somewhere in what is said of it:
  "ganton tag" finds the tags in Ganton, and found nothing before. Each word is marked where it stands, and a number is
  found where one begins: "tag 3" finds "Tag 36" and not "Tag 13". `search_words.rs` has the one rule for all of them.

### 2026-12-29 — from the save editor to the checklist

- What the search of the save editor finds on the checklist stands above its values, with a click that opens the
  checklist of the same save there. "Nothing on this page is called that" was all it said of missions, stores and
  upgrades, which are marked on the checklist.

### 2026-12-29 — the world in three dimensions

- The map of San Andreas, GTA IV, Saints Row 2 and Saints Row: The Third Remastered can be left for the world itself: the
  buildings, bridges and hills that the installed game has, with the markers, the names and the planned route in it. The
  button with the block at the lower right does it, or T. Dragging goes on, the right button turns and leans, the wheel
  comes closer, and the compass turns north up again.
- `sa-mod-manager-world-flight` draws it on the graphics card and knows no game. The shapes and textures come from the
  codecs that paint the satellite view, and stay on the PC.
- Gang territory, closed areas and what nobody has explored are painted into one picture that the graphics card lays over
  the ground, so they follow hills and roofs. Barriers, the player's own pins and the menu of the right button are there as
  on the flat map. Marks far away are smaller, and what is done lies below the names.
- The rest of what the map can do is there as well: the small map, with the ground that the camera sees, the shades of
  what is done in each district, the land of another game, the notices of closed areas, what a time of playing brought,
  and a click on a name or, with Ctrl, on the ground. The map stays until the world can be seen. The ring that a group
  of marks opens, shops, useful places, the further places of an item and where a jump ends are there too, and what the
  pointer is on in the list has its ring, or an arrow at the edge that points the right way however the view is turned.
- A graphics card without room for a part of the world leaves it out, as a PC without memory does, and the note at the
  top says that parts are missing. Pressing T twice reads the world again.
- "Save as a picture" writes the world from where the camera stands, in 4K, 8K or 16K. It is drawn in parts, so it needs
  little memory, and a test compares them with the picture of the window where there is a graphics card.

### 2026-12-29 — a search does without apostrophes

- "fishers lagoon" finds "Fisher's Lagoon" on the checklist, the map and in the save editor, as the search of the whole
  window did already. In Saints Row 2 one name in eight has such a sign. The search of the save editor goes by the same
  rule as the others now.

### 2026-12-29 — money and large numbers in the save editor

- The comparison of two saves, the list of changes, `saves values`, `saves diff` and the search write money as the
  checklist does, "$162,574.75" and not "162574.75 $", and set the thousands of other numbers apart.

### 2026-12-29 — a save goes by its progress and time everywhere

- The comparison names the other save as the Save menu does, "48% · 29 Dec 2026, 00:31". The bar of the marks that wait
  says "3 items to mark in this save", and the chart of the history and "since which save" go by the time. The name of the
  file stood there, which is thirty digits in Saints Row 2; one that says something stays.
- What a part of the story adds is written like the rest, "+0.8%" and not "+0.80%".

### 2026-12-29 — what somebody new to the window stumbled over

- The Overview stands at the top of the bar at the left, above the groups, and the percentage beside "Completion" is
  there on every page from the start.
- The Saves page has the earlier saves of a profile in the column at the right, where only "Snapshots" stood, mostly
  empty. Two saves of one minute are told apart by their seconds.
- A list by numbers under "To do" leaves out the districts where all is done; the figures over a city count them.
- The bar of a route takes one line unless there is room for all of its choices, and is closed with a cross: the bin
  seemed to be for the stop. The stops say how long all of it takes, and how much of that is driving.
- A filter that is off no longer looks as if it could not be switched on. "286 left, worth 78.61%" says why the count
  and the percentage of a game differ.

### 2026-12-29 — many steps of one thing are one piece in the history

- "What changed" and `progress --history` say "Taxi, level 6–10" for five steps, "Ganton (tag 83, 84)" for two tags, and
  what stands before a colon once: "Trailer Park Hitman: Shannon, Roje". An evening that ended in "and 17 more" fits on
  its line, and the number of what is left out still counts each item.

### 2026-12-29 — a file that is no whole save says why

- The pages and commands tell an empty file, one that was cut off and a larger one under the name of a save apart, by
  their sizes. "It was cut off, or it is no save of that game" stood for all three, with the id of the package.
- The 3D view asks Windows for the free memory before it reads a world, which takes up to 3 GB, and keeps 1 GB free while
  it reads. On a PC that was short of memory the whole program ended; now the view says how much is missing.

### 2026-12-29 — a second look with fresh eyes

- A mission of the story road has one line for what it opens, and "+3" for the rest, which a click shows. One mission
  took the room of three.
- The card "Your route" says how far each stop is from the one before, as the list beside the map does; it added them up.
  A route for some minutes that was planned before the saves told the pace is planned once more when they do.
- "Next up" says that what matters most stands first, where the first thing is not the nearest.
- "Soon missed" was "Ending", "Any giver" was "From anyone", and files that mods share are conflicts in the bar at the
  foot as well. What cannot be ticked off among things that can has a pale box, and no point.
- Where several things of one name lie at one place, the card of the map names them by their categories.

### 2026-12-29 — a new game offers what can be reached

- A new game of Saints Row: The Third was told that 815 things can be done, though it is in the bank of the first
  mission. What the files of the game give no condition waits for "I'm Free – Free Falling" now, with which the first
  missions, each of which starts the next one, end in the city. 13 rules of Saints Row 2 and 2 of GTA V had the same gap.

### 2026-12-29 — no pace from a leap, and what can be done now first

- The hours to 100% and the time that a route takes leave out a session with more than 20 points of the percentage in an
  hour: such a save goes on from somebody else's. "About 3 h to 100% at your pace" stood beside a game at 0%.
- Where a package does not say what the 100% needs, as that of Saints Row: The Third, "Something to do now" stands before
  "Nothing to do yet".
- The README names the search in any order and the whole checklist and map of Saints Row: The Third.

### 2026-12-29 — a view for the second screen while the game runs

- Going along with the player in three dimensions, the camera stands behind them and turns with them. Turning it by hand
  ends that, leaning it or coming closer does not, and the needle switches between north and the player.
- A sign with an arrow says where the planned way turns next and how far it is until there, on the flat map, in three
  dimensions and in the small window beside the game. `next_turn` tells a turn from a kink by the direction of the road
  18 m before and after it, and from the player's own direction at the beginning of the way. It was tried with posed
  places in San Andreas; nobody has driven with it yet.

### 2026-12-29 — what a card does not know comes first

- Where the game keeps a kind of thing in a file beside its saves and that file is missing, the card says "not known
  here", and its list the rest: "Not known here, as there is no sr3DEF_PROFILE beside this save." The card began with the
  name of the file and was cut off before it said what that means.

### 2026-12-29 — the save editor fits into a small window

- The tools for undoing, copying and applying stand in a row of their own where they do not fit beside the tabs, on which
  they lay.
- On a narrow page the groups of values stand below each other, so that the names can be read: "Samurai Sword", not
  "Samu…".
- The columns of a comparison follow the width of the page, and the name of the group goes first. "Take" was outside of a
  small window.

### 2026-12-29 — the bar of a route fits onto a narrow map

- Where the buttons leave no room between them, the name of the next stop stands on a line of its own under them. "Skip"
  lay over "Stop 1 of 51", and no name was to be seen.
- The note on what a route leaves out stands under the card of the stop, not behind the small map, and waits until the card
  is closed where there is no room.
- In a low window the notes on the map make room for the stops of a route.

### 2026-12-29 — the window moves calmly, and the chart of the runs tells the days apart

- What jumped now goes: the mark of the open page glides along the sidebar, a page and an opened list fade in, buttons and
  cards change their colour in a short time, arrows flip over, and rings and bars grow to their new length when another save
  is shown. `views/motion.rs` holds the three movements; a slow first picture does not swallow them.
- Where Windows is set to show no animations, nothing of the window moves. The movements of the map with a time of their own
  follow that as well.
- The bars of the runs stand together by day, and two strokes across the line stand for four days or more without a run.
  What a run brought on the checklist stands over its bar wherever there is room, also where the bars are narrow.
- Advice on the Health page has a light bulb and no tick, which looked as if it were done. "Clear old runs…" and "Remove
  unused … profiles…" say what they do.

### 2026-12-29 — a small icon is not covered by its number

- "×2" on a small icon of the map lay over nearly all of it. It is smaller there and stands beside the corner, and how many
  shops stand together is told from the zoom on at which they have their names.
- The filters of the checklist leave out "Soon missed" and "Missed" while there is none of it in the save, so that they
  take one line less on a narrow page. A search does not make a button come or go.
- "Next up" keeps clear of the button for a route, which has only its icon where there is no room for the word.

### 2026-12-29 — the modules of the packages run as machine code

- The sandbox runs a module with wasmtime and its one-pass compiler Winch, no longer with the interpreter wasmi. What a
  module may do is the same: it reads files of the folder that is opened for it, and has a limit on its memory and its work.
  Compiling the largest module, 1.3 MB, took 41 ms. The optimizing compiler took 246 ms for hardly faster worlds, and
  would have needed a cache of machine code on the disk.
- The limit on the work of most operations is 10 billion instead of 5: the new engine counts it differently, and the most
  that a shipped module was seen to take is 2.2 billion.
- A file that a module reads in parts stays open until it has answered. Reading a world opened an archive some ten
  thousand times.
- The 3D view reads with up to 12 threads instead of 6. Measured with a development build while other work ran on the same
  PC, from the beginning of reading to the first view and to the end: San Andreas 2.7 and 19 s before, 1.2 and 9.5 s now;
  Saints Row 2 48 and 87 s before, 7 and 11 s now. The figures of a release build on a quiet PC are still to be taken.

### 2026-12-29 — a dark picture makes the first card dark

- On a light page the first card of the Overview takes the dark colours when the picture of the game is mostly dark. Its
  black edge lay in the light card like a smear. A bright picture leaves the card light.
- In a window of medium width the search of the checklist gives way, so that "By category" stands beside it and not alone
  on a third line.

### 2026-12-29 — a warning stands at the change that brought it, by its name

- What a save keeps once and the package reads by two names, such as a reward and the flag that it was given, belongs to
  the change under both. With several changes at once the warnings about rewards of Saints Row 2 all stood at the first
  one, so that leaving it out moved them to the next.
- The question before saving, the messages of the editor and the history of edits name homies and weapons as the page
  does: "Vehicle delivery" and "SKR-9 Threat", not "Homie 1" and "Weapon 3".
- `saves patch` and the refusal to write name a value as the editor does, with its address behind it.
- A value that another change takes out of the save, such as the rounds of a pistol that is replaced, is told so. It said
  that the field "did not survive the round trip".

### 2026-12-29 — a comparison offers only what the save can take

- Where the other save has none of something, as the rounds of a weapon that nobody carries there, the comparison says so
  and does not offer it: it comes along with the weapon. "Take 84 values" took 60 and told 24 addresses in red.
- The other way round, rounds are taken along with the weapons. They were refused as a special value, and each weapon got
  the few that the program gives.
- What a save does not take is told by its name, not by its address.

### 2026-12-29 — the view behind the player is that of a sat nav

- The camera stands low and close behind the player. What is between it and them, a house or a tree, is cut open: the
  shader leaves out what lies in a cone from the eye to the player, with a ragged edge. A view that has nobody to show
  is drawn as before, without that question.
- The line of the route keeps to the road. The ground knows only the highest thing at each place, so the line goes on at
  the height it has and takes the top where a road can lead there, or the lowest ground around where a roof or a tree
  is over it.
- While the map goes along with somebody, the card of the stop stays closed, the bar has one line, and planning a route or
  going on to the next stop does not take the map away from them. In three dimensions the notices on the ground and the
  legend of the gangs stay away as well, and only the next four stops are shown. A click on the name of the stop still shows it.

### 2026-12-29 — what it looks like where something is

- "See the place in 3D" on the card of a marker, and in the menu of an item on the checklist, goes close to the place in
  the world of the game and around it once. What stands between it and the camera is cut open, and the mark stands on
  the street there, also below a bridge. Dragging ends it, turning and coming closer only stop the round. A game
  without a world to show does not offer it.

### 2026-12-29 — a save has its name at once

- The picker of the save shows "…" until the save has told its name. It had the name of the file for the blink of an eye.

### 2026-12-29 — a place outside every district names the one beside it

- What lies on a bridge or in the water off a shore is told as "near Brighton" on its card, in the lists of the checklist,
  in the stops of a route, in `map` and in the export, and a search for the district finds it. The card gave its
  coordinates, and the lists nothing.
- A district counts as beside a place when it is no farther away than half its own width, so that an island far out has
  none. A place whose name says where it is, as "Stunt jump (water off Sunset Park) 1", keeps to that.
- "Outside every district" stays the heading of such places in the checklist by district, and no count changes.

### 2026-12-29 — the save editor grows with the screen

- It opens on 78% of the width and 86% of the height, from 1060 by 760 up to 1620 by 1240, and smaller where the screen is.
  It was 1060 by 760 on every screen.
- From a page width of 1440 on, three groups of values stand beside each other, as those of Michael, Franklin and Trevor.

### 2026-12-29 — figures that agree with each other, and words that a player knows

- The table by region counts everything. What has no place has a column of its own, so that the first column says the same
  as the cards. It left 577 things out of GTA V, and gave another percentage than the page beside it.
- Of two missions that can be played now neither is "Play next": both say "Can play now". Only a single one is the next.
- What "can be missed" has the sign and the colour of a warning among the filters. It was called "Soon missed".
- The sign "Next" goes to where it covers nothing, with a line to its mark. What an evening brought is written above
  whatever stands in its way, with a line down to its bar. The largest gain of all had been left out.
- A kind of content has one name in every row of the mods. "Files with a fixed winner", "Settings from two presets" and
  "Saves of this profile" replace "Per-file winners", "Preset remix" and "Default vault".
- What is written to a file has the sign for saving. An arrow upwards stood on a page that promises to send nothing.

### 2026-12-29 — the map of GTA IV has its bars, clubs, games and shops

- 58 places in the first story, 60 and 61 in the others: bowling, pool, darts, bars, clubs, strip clubs, shows, helicopter
  tours, internet cafés, gun shops, food, Pay 'n' Spray, car washes and fire stations, and in the two others air hockey,
  arm wrestling, golf and cage fights. They come from the table that `main.sco` of each story fills
  (`docs/formats/gta-iv-save.md`, "Places in the city").
- What a story does not use is left out: the clothes shops are open in the first one alone, and there are no shows in The
  Ballad of Gay Tony.
- The 80 garments for sale stand under the Russian Shop (34), Modo (24) and Perseus (22), with the way to the nearest shop
  and a route through all of them. The checklist named shops in Bohan and Alderney that the game does not have.
- One place in Westminster has an icon that is not known yet, and is not shown.

### 2026-12-29 — the map of GTA V lists its bars, clubs, games and shops

- Bars, cinemas, tennis courts, golf, darts, the clubs, shooting ranges, the cable car, fairground rides and yoga; Ammu-Nation,
  Los Santos Customs, the four clothes shops, masks, barbers and tattoo parlors by their names; car washes, hospitals and
  police stations: 90 places in 25 kinds.
- The package has their headings and marks. The coordinates stand in the scripts alone (`docs/formats/gta-v-save.md`,
  "Marker positions"), so they are in the user's own `map.toml`, as those of the pickups are.

### 2026-12-29 — a list of missions says how far off each one is

- In a list whose items wait for each other a row says "3 missions away" and no longer after which of the rows above it it
  opens: that name was in the line before. "+4" stands for other things that have to be done as well. Who gives a mission
  and where it begins have columns of their own again.
- What opens sooner stands first among what comes later, unless the list goes by the distance.

### 2026-12-29 — the bar of the game's 100% says where the rest is

- Below "Where it comes from" stand the two categories with most of the missing percentage: "Most of the rest: Activity
  levels 22.8%, Missions 14.3%". The parts of the bar had their names only under the pointer.
- When the map is asked for something without a known place it says so, and not that it "has no place on this map".

### 2026-12-29 — a mark is as high as its thing

- The position codecs of San Andreas, GTA IV, Saints Row 2 and Saints Row: The Third say how high a thing lies
  (`heights` in the answer of `marker_positions`). In 3D its mark stands on the roof, the ledge or under the bridge where
  it is, and "See the place in 3D" goes there and not to the street below.
- While the world is there, the card says it in words: "Up high, 39 m above the ground around it", "Under a roof or a
  bridge", "Under water, 7 m deep". Of the world only the top of every four metres is known, so nothing is said where
  that could deceive: on a slope, and on the wall of a house. Stunt jumps have no height, because theirs is in the air.
- The sea is at the height the game has it. Saints Row 2 has its streets below nought and its sea at -6.5, and its marks
  stood four metres above the street.
- A place that is visited is looked at from a side where no house stands before it, and the round turns back at one. In
  a yard with walls all around the look is from above.

### 2026-12-29 — the map of Saints Row 2 has Forgive and Forget, the casino and the ways underground

- Five drive-thru confessionals, which take all notoriety away, the casino at the boardwalk, seven audio kiosks, the ways
  into the Ultor Depot mall and the Pyramid, six elevators, and the hospitals and police stations where the game goes on.
- They are told by what their triggers do (`docs/formats/saints-row-2-packfiles.md`, "Places in the city"), in the files of
  the game with its mods. The seven train stations are there without Gentlemen of the Row alone, which takes them out.

### 2026-12-29 — the checklist moves as smoothly as the map

- The page collected all items of the save anew for every picture, five times over, with some thousands of lookups. The
  checklist now keeps the lists, the figures of the filters and regions and what is next (`completion_tab/kept_lists.rs`),
  for the last six requests of each kind, and forgets them when a mark, a place or another save changes it.
- Measured with the optimised program at 3200x2000, with other work on the PC: a picture of the checklist of San Andreas
  took 8.8 to 15.5 ms and takes 6.1, one in twenty took up to 24 ms and takes 7.7; that of GTA V went from 10.3 to 4.7 ms.
- `ui --screenshot … --view pace=150` prints how long a picture takes at rest, while the page is dragged and under the
  wheel, with its parts: logic, shapes and drawing.
- The Play page resolved the open game twice for every picture, from the files of its package on the disk. With a busy disk
  a picture took up to 1.6 seconds. The window now remembers the open game (`window/resolved_game.rs`) and looks it up
  again beside the pages; so do the facts in the bars. The Library, the conflicts, the Overview and the games use it too.


### 2026-12-29 — many impossible changes are told apart quickly

- The review of San Andreas made the whole save, half a second, for each attempt to find the changes at fault: 20 seconds
  for a full garage. An attempt now asks the game's codec alone, and the values beyond the limits of the package are read
  from one edited save. The findings are the same.
- Of two values for one field in one command the last one counts in San Andreas as well; it was an error.

### 2026-12-29 — the 3D view moves without stuttering

- While San Andreas is dragged or zoomed, drawing a frame takes 5 ms and no longer 36 to 48 (`ui --view pace=150
  --view flight=true` in a build for development, on a PC with other work; the rest of a frame is the window itself).
- A shadow is drawn a little wider than it has to be and kept while the view moves inside it. Both together were 41,000
  of 58,000 calls in every frame. What comes into the world meanwhile throws its shadow a quarter of a second later at
  the most.
- The shapes lie in a few large buffers, and the graphics card reads what it has to draw out of a list, where it can:
  16,000 parts of San Andreas are some 340 calls, and 43,000 of Liberty City some 2,600. A card that reads no lists
  draws the same picture as before.
- What was read is put together by the threads that read it. The window hands it over for 3 ms in a frame and goes on in
  the next one; a block of Stilwater of 14 MB had cost 10 ms by itself.

### 2026-12-29 — what no map shows, in every game

- San Andreas: Pay 'n' Spray, bomb shops, hospitals, police stations, impounds and garages, and where aircraft, boats, bikes
  and the cars stand that no traffic has.
- GTA IV, all three stories: arcade machines, telescopes, food stands, drinks and cash machines, the cable car, subway
  stations with their names, toll booths, the card game of The Lost and Damned, every room that can be walked into with
  its name, and the houses with stairs. All of it comes from the lists of what stands where.
- Saints Row: The Third had no places of its own on the map. It has the bar, the casino and other rooms, the shops with a
  till and what is in it, garages, helipads and docks, hospitals, dancers and guitar players.
- The map works for the original Saints Row: The Third too. Its archives and zones are packed in another way, which no codec
  could read: the picture, hoods, blocks, roads and every place of the checklist were missing. The city from above is still for
  the Remastered only.
- GTA V has headings for telescopes, arcade, drinks and cash machines, buildings to enter and parked vehicles. Their
  places are in the user's own `map.toml`; `docs/formats/gta-v-save.md` says how they are read without a key.
- GTA IV: the checklist names the thirty cars for Stevie and says which are sold, and which Exotic Exports are delivered.
  The save keeps the order they are asked for in the record of a script. A save layout can have an `optional` anchor for
  that, and a `count_field` an `order`.

### 2026-12-29 — sliders that are seen, and saves that are told apart

- The bar of a slider in the save editor is seen in both themes: the full part in the accent, the empty part in grey, and
  the knob no longer touches the number at the highest value.
- A list of saves tells how long each was played where the game gives them no names (Saints Row 2), and the seconds where
  two were written in the same minute. A list without a tick keeps no room for one.
- The save editor and the review tell a reason of Windows as a sentence, without "(os error 2)".

### 2026-12-29 — amounts are taken as they are shown

- The save editor, `saves patch` and `saves edit` take "$1,000,000", "138,115.25" and "1 000 000" for a number. "12,5" and
  "1.000.000" are still refused, since they could mean another number.

### 2026-12-29 — names are found as they are typed

- A search does not ask for accents ("cafe" finds "Internet café") nor for the hyphen between a letter and a number ("ak47"
  finds "AK-47"). It holds for every list, the commands and the search of the whole window, which marks what it found.

### 2026-12-29 — a path may be pasted in quotes

- The save editor, the save folder, the folder of backups, tools and recipes take a path as the Explorer copies it.

### 2026-12-29 — two windows keep each other's choices

- What is chosen in the map window that Steam opens, such as the theme or the size of the small window, is no longer taken
  back by another window that is still open. The last change counts, in whichever window it was made.

### 2026-12-29 — the list of places stays short

- The map of San Andreas has 54 kinds of places now. A list of more than 16 begins with its headings: a short first one is open,
  and each other one says how many kinds and which of them it has. A click unfolds it, and a search shows everything.
- A kind says how far its nearest place is: "230 m · 22 on the map". A click opens that one, as before.

### 2026-12-29 — from afar a thing has fewer triangles

- Every shape of a 3D world has three simpler versions, drawn where it is small in the picture: corners that would lie on
  the same point become one, and nothing moves by more than about one and a half points. From above, Steelport was 71
  million triangles in a picture and is 13 million, Liberty City 52 and is about 17 to 20. A dragged frame of The Third
  Remastered takes 9 ms of drawing and no longer 23 (3000 by 1880, a build for development, on a PC with other work).
- Crowns of trees and lamp posts stay: a version has to cover about as much as the shape itself, and what is long and
  thin is not merged away.
- The tests that need a graphics card take turns. A driver stopped for good when several opened it in the same moment.

### 2026-12-29 — keys of the save editor

- Ctrl+F leads to the search of the page that is open in the save editor, and no longer to a search behind it. Ctrl+S opens
  the last look at the changes, once there are some and all of them can be written.

### 2026-12-29 — back to the game

- "Back to the game" stands where "Play" is while the game runs, and brings its window to the front, minimized or not;
  `Ctrl+G` too. Only a click or the key does it. The line about a minimized game opens the small window and is shorter.

### 2026-12-29 — a planned route shows its way

- "Show me the way" on the bar of a route, or the key R, goes along the route from stop to stop as if somebody drove it,
  and stays a moment at each. In a game with a 3D view the camera is behind them there, and the sign of the next turn
  and the bar go on with it. Space holds it, a button makes it faster, and Esc goes back.
- It takes about twelve seconds from one stop to the next, however far that is. Afterwards the route, the part of the map
  and which map it is are as before. Whoever moves the map ends it and stays there.
- In 3D a mark without a height stands on the street before a house and not on its roof: missions, shops, the player and
  the stops of a route. On a bridge it stays on that. The camera behind the player follows a bridge as well.
- While a game runs, its own number says how high the player is, so the camera behind them is on the bridge or below it as
  they are. It was the third of the numbers that were read already.

### 2026-12-29 — the checklist of Saints Row 2 counts along with the running game

- What was done since the last save counts at once on the map, in the lists, the next steps and a planned route: CDs, tags,
  stunt jumps, secret areas, barnstorming, missions, activities, territories, races, hitman targets, chop shops and cribs.
  The line of the save says "3 not saved yet". The game is only read, once a second, and nothing is taken from one that
  has loaded no save.
- `[[live.list]]` and `[[live.number]]` of `world-map.toml` say where a game keeps the lists of a save (package contract
  1.10). The places and what was compared stand in `docs/formats/saints-row-2-save.md`, "In the running game".
- Tried from end to end with a program that holds the recorded memory of the game: a CD that it picked up was on the map
  within seconds. Not tried yet with the game itself.
- San Andreas is prepared (`docs/formats/gta-sa-progress.md`, "In the running game") and waits for a comparison with the
  running game.

- `[[live.list]]` and `[[live.number]]` of `world-map.toml` say where the running game keeps the lists of a save. What was
  done since the last save counts at once on the map, in the lists, the next steps and a planned route, and the line of
  the save says how many things are not saved yet.

### 2026-12-29 — what was just picked up is told in a line

- While the map counts along with the running game, a slim note says what was picked up last, "Tags: 40 of 50, 3 not saved
  yet", with a bar that grows, and which of its kind comes next: an arrow, its name and how far it is. The whole card of
  the changes would lie over the map after every single thing; one click on the note opens it.

### 2026-12-29 — Maisonette 9

- The map of The Ballad of Gay Tony has its main club, which the game marks with an icon of its own.

### 2026-12-29 — the lists of places have the same order in every game

- Shops, Things to do, Services, Doors, Vehicles that are parked, Pickups that come back: in this order in San Andreas,
  GTA IV, GTA V and Saints Row 2. A heading that a package or the user's own map file names again stands there once.

### 2026-12-29 — counting along: rewards and homies, and the profile that runs

- The checklist of Saints Row 2 counts rewards and homies along with the running game too. Compared with one recording of
  the game's memory and the save made beside it.
- What the running game counts goes to the active profile alone. The save of another profile that was looked at while the
  game ran got the same counts.
- `packed = true` of `[[live.list]]`: a list that the save keeps with one bit for each entry. No package uses it yet; the
  stores owned and the weapons in the crib of Saints Row 2 wait for a comparison with the running game.

### 2026-12-30 — the way of a jump in 3D curves up in the world itself

- In the world in three dimensions the way from the start of a jump to its landing is now a curve laid in the world:
  it rises between its ends and passes over the top of whatever stands under each step, bridge rails and roofs alike,
  so it no longer bends up or down differently as the camera turns and no longer goes through what stands in the way.
- A jump begins and ends on top of what is there, on the deck of a bridge too, where it breaks off over the water beside
  it: the two jumps of the broken bridge of Bohan no longer stand in the water in the 3D view.

### 2026-12-30 — the 3D view and the satellite view have a time of day and weather

- `[` and `]` move the hour of the day (Shift: three hours; the first press starts at noon and it turns at midnight),
  and `W` goes from clear to overcast and fog. Both views share the chosen hour and weather: the live 3D view redraws
  its light and shadows, and the top-down satellite tiles are painted and kept for that sky.
- The sky and its weather live in `sa-mod-manager-world-scene` (`Sky`, `Weather`): the sun's path, warm light near the
  horizon, weak blue moon light at night; overcast spreads the sun into a grey sky and fog closes the horizon in.
- Without a key pressed the light is exactly what it was before.

### 2026-12-30 — places of different games stand side by side at one scale

- "Side by side" in the land area card shows any places picked from this map or from the other games as stencils
  next to each other at the same number of metres to a point, each with its name and size in square kilometres:
  an island or a district of one game beside one of another. The other games now measure every district too.
- Picked places stay in the order picked; a second click on one takes it away, and Clear empties the row.

### 2026-12-30 — a look from the street, and the keys of the 3D view

- `G` in the 3D view looks at the chosen place, the place under the pointer or the middle of the map from the
  street: the camera stands low near the ground, leans toward the horizon (26 m around the place instead of 85 m)
  and orbits it as it does for "See the place in 3D". `Home` turns north up again, `Page Up` and `Page Down` lean
  the view toward the horizon and back up.
- A place card (shops, doors, buildings to enter) has "Look inside", which opens that place in the 3D view.

### 2026-12-30 — GTA V world files: the things of the Enhanced edition are read

- `read_placements` in `sa-mod-manager-gta-v-codec` scans one archive of GTA V (no index, the same
  512-byte deflate test as the radar tiles) for map files (`0x50524430` at 0x10 of the inflated file)
  and reads their things and parking places: type 0xc71ec7f7, 32-byte records with x, y, height and the
  model's name hash at 0x14; type 0x2cb8cab0, 80-byte records with the model at 44 and place at 48.
  On the owner's Enhanced install x64a.rpf gave 45,225 placements in 0.66 s. The layouts are noted in
  `docs/formats/gta-v-save.md`, "World files on the Enhanced edition".
- What still stands between this and a `gta-v.world` codec: the model names of the hashes (to find the
  drawable and texture dictionary of each), the drawable and texture readers of the world's own files
  (the radar ones only read position and colour), and the other map-file blocks (rooms and more).

### 2026-12-30 — GTA V Enhanced: the kinds of world resources and what still blocks the world codec

- Probed the archives of the Enhanced install: map files are type 0x4069b018, texture dictionaries 0x4068c308 (texture names inside),
  drawables 0x4068c7f0 (own name inside, as `name.#dr`); many drawables start with a fixed-Huffman deflate block, so the
  radar's strict stream test misses them. Notes in `docs/formats/gta-v-save.md`, "What the archives of the Enhanced edition hold".
- Still open before `gta-v.world`: which archive holds the models that the map files place, how a placed hash names its
  drawable and texture dictionary, the drawable geometry (UVs, normals, texture references) and texture formats of the
  Enhanced edition.

- Further GTA V Enhanced probe: 0x4068e798 is a drawable dictionary (`.ydd`, LOD children names), 0x4068e340
  holds animation clips, 0x4068c7f0 drawables seen in x64h are interiors (`v_lirg_*`), and none of the names
  matched a hash placed by x64a so far. Recorded in `docs/formats/gta-v-save.md`.

### 2026-12-30 — GTA V: a placed model hashes its drawable's name, and two map layouts are told apart

- In the archives whose map files use the older layout (`x64j.rpf`), the lower-case one-at-a-time hash of a
  drawable's name is the model number a thing is placed with (3,985 names of x64j's drawables match its 11,266
  placed hashes, e.g. `HW1_27_Ground_LOD` -> 0x07dcbb9c). `read_placements` now reads that layout's things,
  rooms and parking (10,941 placements from x64j.rpf in 0.3 s); the compact layout of x64a is not read yet.
  The earlier reading of x64a's 0xc71ec7f7 records as things was wrong and is corrected in the code and notes.
- Recorded in `docs/formats/gta-v-save.md`, "World files on the Enhanced edition". Next: read the drawables
  and texture dictionaries (geometry, UV, textures) and a map's world as shapes and textures.

- GTA V codec groundwork: looked into a drawable dictionary (pointer tables at 0x20/0x30/0x40, plain names, embedded
  0x406b77d8 blocks) and a texture dictionary (pointer at 0x30, count at 0x38, like the radar tiles' dictionaries);
  noted in `docs/formats/gta-v-save.md`. Next: read the drawable's geometry/UV/texture references and texture pixels.

- GTA V texture dictionaries of the world parse with the radar reader's record layout (Enhanced offsets: name 0x28,
  size 0x18/0x1a, format 0x1f BC1/BC3 with mips, blocks 0x08/0x0c, data 0x38; one 0x2000 system page then graphics);
  x64j 0x78c600 held 20 textures of a district (hw1_01_superlod, slod_prop_palm_med_01a, ...). Noted in
  `docs/formats/gta-v-save.md`.

- `read_texture_dictionary` in `sa-mod-manager-gta-v-codec` decodes the textures of one Enhanced world
  texture dictionary to RGBA: on x64j 0x78c600 it read all 20 textures (e.g. `hw1_01_superlod` 512x512).
  The block count in a record includes the mip levels; the largest level starts at the data pointer.

- `read_archive_textures` scans a whole archive by the plain deflate stream (any block kind) for texture
  dictionaries and decodes only the textures whose name is wanted: on x64j.rpf it found `hw1_01_superlod`
  (512x512) and `hw1_01_superlod_s` (256x256) in 15 s, with 1440-odd dictionaries passed over.

- GTA V codec: followed a real drawable (x64j 0x15cc600, `hw1_01_props_combo06_dslod`) through the radar mesh offsets
  to its model (0x406bb948), geometry (0x406bb7e8), index buffer (0x406b90b8) and corner data; the Enhanced corner
  format is packed, not the radar's 16-byte place-and-colour. Noted in `docs/formats/gta-v-save.md`.

- GTA V codec: the Enhanced corner and triangle layout is read (36-byte corners: position, normal, packed 4 bytes,
  u and v; u16 triangle lists; counts at geometry + 0x58 and + 0x60), verified on `hw1_01_decalsa` and two
  `hw1_01_emissive_*` drawables of x64j. Noted in `docs/formats/gta-v-save.md`. Next: the drawable's texture
  dictionary reference, then a `Shape` from a drawable and its texture from the dictionary.

- GTA V codec: inside `hw1_01_emissive_a.#dr` (x64j 0x1f53e00) found the shader group (0x406b7940), shader
  (0x406bb978, name `RSN_DC_Emissive_Windows_0002`) and a sampler list beginning with the hash of
  `DiffuseSampler`; the drawable names no texture dictionary directly, and the one `hw1_01_emissive` texture
  of x64j is `hw1_01_emissive_shell` in two dictionaries. Noted in `docs/formats/gta-v-save.md`.

- `read_drawable` in `sa-mod-manager-gta-v-codec` reads an unpacked Enhanced drawable (0x4068c7f0): its name
  (without `.#dr`), the models and geometries behind the two list layouts, and each geometry's 36-byte corners
  (place, normal, u, v) and triangle indices. Verified on x64j 0x1f53e00 (`hw1_01_emissive_a`: 68 corners,
  34 triangles) and 0x15cc600 (`hw1_01_props_combo06_dslod`: 3 corners, 1 triangle); synthetic tests pass.

- `read_archive_drawables` scans an archive (plain deflate, any block kind) for standalone drawables and reads
  the wanted ones: on x64j.rpf it found `hw1_01_emissive_a` (68 corners, 34 triangles) in 24 s. Drawables
  inside a drawable dictionary (0x4068e798) are not found by it yet.

- `read_dictionary_drawables` reads the drawables embedded in an Enhanced drawable dictionary (0x4068e798):
  each carries its own 0x4068c7f0 type word inside the dictionary and is read at its offset
  (`read_drawable_at`). Verified on x64j 0x1c200 (`hw1_01_emissive_hillside_slod_children`: 2 meshes,
  28 corners, 14 triangles) and 0x3e00 (303 KB, 4 drawables with 79 to 3081 corners); synthetic tests pass.

- `read_archive_drawables` now visits drawable dictionaries too: on x64j.rpf it found the dictionary drawable
  `hw1_01_emissive_hillside_slod_children` (2 meshes, 28 corners, 14 triangles) by name in 28 s.

- GTA V codec: the eight-byte table at 0x1190 of `hw1_01_emissive_a.#dr` (hash, packed words) begins with the
  hash of `DiffuseSampler`; the others are unknown. Beside the shader struct stands 0x8f245469, the hash of
  `emissive` (perhaps a texture dictionary name). Noted in `docs/formats/gta-v-save.md`.

- GTA V codec: 223 of the 256 emissive drawables of x64j carry the hash 0x8f245469 of `emissive` (variants such
  as `hw1_02_emissive_melt_pstrs_lod` do not), which points to an emissive texture dictionary or material name.
  None of the other hashes of the 0x1190 table is the name of any of x64j's 8,382 textures. Added
  `read_archive_texture_names` (names of all textures of an archive without decoding pixels).

- GTA V codec: the district textures of x64j sit in separate dictionaries by purpose (e.g. `hw1_01_superlod*`,
  `hw1_01_ground_lod*` and `hw1_01_emissive_shell` in three different ones), and `WorldTexture` now says which
  dictionary of the scan it came from. Until the drawable's own dictionary binding is read, `best_texture(model,
  textures)` picks the texture named like the model or, failing that, the district's texture of the material the
  name says (`emissive` -> `_emissive_shell`, `ground`/`decal` -> `_ground_lod`, else `_superlod`/`_lod`).

- GTA V codec: `WorldTexture` now keeps the packed blocks of its largest level (BC1 or BC3);
  `shape_of(drawable, texture_name)` turns a drawable into a `world_scene::Shape` (corners, UVs, white light,
  one solid surface) and `packed_texture(&WorldTexture)` into a `world_scene::PackedTexture` (DXT1 or DXT5,
  open for BC3). The codec now depends on `sa-mod-manager-world-scene` like the other codecs. Tests pass.

- GTA V codec: `build_world(placements, drawables, textures)` puts the first world together in memory:
  each placed model whose drawable was read becomes a `world_scene::Model` (named by the drawable, wearing the
  texture `best_texture` chose), its `Shape` and `PackedTexture` are kept by name, and every place becomes a
  `Placed` thing; things without a drawable are counted. Synthetic test passes.

- GTA V codec: the whole chain ran on x64j.rpf of the real Enhanced install: `read_placements` gave 53,335
  placements of 10,940 model hashes in 1.5 s; `read_archive_drawables` found 5,099 drawables for 5,099 of those
  hashes in 28 s; `read_archive_textures` found 240 textures chosen by name in 16 s; `build_world` gave 5,099
  models (3,508 with a texture), 5,176 placed things and 3.58 million faces, 46,326 placements without a model
  in this archive (their drawables/textures live in the other archives). A `model_hash(name)` helper is exported.

- GTA V codec: locators for the codec contract added: `read_archive_drawable_places` and
  `read_dictionary_drawable_places` say where in which resource (512-byte block, offset inside the unpacked
  resource) each wanted drawable lies, `drawable_in_resource` reads that one drawable again on its own, and
  `textures_in_dictionary_at` decodes wanted textures from one dictionary resource by block. All 110 codec
  tests pass.

- GTA V gets a `gta-v.world` codec: the package module now answers `world`, `world_shapes`,
  `world_textures` and `source_identity` (shapes named `archive:block:inner:texture`, textures
  `archive:block:name`), registered in `packages/gta-v/codecs.toml`, and `world-map.toml` names
  `satellite = { codec = "gta-v.world" }`. For now the codec reads only `x64j.rpf`; the other district
  archives join it once this one is shown in the satellite view. The package module was rebuilt, and with
  the changed world-scene crate every module built from it was rebuilt too; architecture and shipped-module
  tests pass.

- GTA V satellite view works end to end through the real install: `map --picture … --satellite` ran the
  `gta-v.world` codec on `Grand Theft Auto V Enhanced`, painted the world and wrote a 683x1024 picture showing
  the HW1 district (the only archive in the codec's list so far). Two things were needed: the sandbox gives the
  `world` operation more fuel (400 billion) and memory (1 GiB), since a world without a readable index is scanned
  block by block; and `shape_of` drops corners whose place or UV is not a finite number (the world scene takes
  only numbers). The other district archives are still to be added, and texture binding is still by name, so
  much of the district shows untextured.

- GTA V world codec reads `x64j.rpf` and `x64q.rpf` now (the sandbox's `world` operation gets 1.2 trillion fuel
  and 2 GiB memory): the satellite picture of the real Enhanced install painted the HW1 district and the northern
  hill district (Chiliad area, partly textured brown) in 3 min 52 s on the first paint (then cached). The other
  district archives (x64r, x64s, x64t, x64u, …) are still to be added, and texturing is still by name.

- The six-archive GTA V world (`x64j`, `x64q`, `x64r`, `x64s`, `x64t`, `x64u`) painted on the real Enhanced
  install in 8 min 16 s within the 4-trillion-fuel / 3-GiB `world` budget (exit 0, picture 683x1024): the
  northern hills and a mountain strip came out textured (olive, brown, roads), while the city districts still
  show white where the name-based texture choice finds no texture. More archives (the southern city ones) and
  the drawable's own texture binding are the next steps.

- GTA V shape corners now carry the game's daylight (222) as their light rather than full white, as GTA IV's
  codec does, so textures do not burn out. A trial paint of x64j alone with lower light left the HW1 district
  grey-white: its large terrain/LOD surfaces still get no texture from the name choice (the textures those
  models need are either not named after the district or not in these archives). The six-archive list is
  restored; the next step is to decode the drawable's real texture reference.

- GTA V texture choice coverage on x64j: 3,508 of 5,099 drawables get a texture by name (e.g. `hw1_01_a` ->
  `hw1_01_superlod`, `hw1_01_decalsa` -> `hw1_01_ground_lod`, `hw1_01_emissive_a` -> `hw1_01_emissive_shell`);
  1,591 get none (e.g. `hw1_10_land_*`, `hw1_10_bridge*` whose textures are not named after their district prefix).
  So the pale HW1 picture is not caused by missing choices for all: the chosen LOD textures are pale and the
  drawable's real texture binding (which texture inside which dictionary) still has to be read.

- The guest world scan was folded to two passes per archive: one scan (`scan_archive` in the codec) reads the map
  files' placements and the names of every texture in the dictionaries at once (no pixels), then the drawables
  are read with the names chosen by `best_texture_name` among all found names. With all names known (not only
  those guessed from districts) the texture choice covers far more models: the six-archive satellite paint of the
  real Enhanced install (7 min 47 s, cached) now shows the northern county fully coloured — roads, hills, fields,
  red-roofed buildings — instead of white, with the snowy/untextured white area to the east and the HW1 district
  partly coloured and partly white.

- GTA V world archives extended to nine: `x64e`, `x64f`, `x64i` joined `x64j`, `x64q`–`x64u` (sandbox `world`
  budget 10 trillion fuel / 5 GiB memory). The real-install satellite paint (11 min 49 s, cached) now shows the
  southern city too: Los Santos street grid and blocks, the airport runway at the south-west, green parks, hills
  and the northern county. Some artefacts remain: large dark-brown and flat grey rectangular patches (terrain /
  ground LOD models whose texture is missing or wrongly chosen), and the eastern snow-coloured white area.

- The district fallback of the GTA V texture choice now ranks the textures whose names begin with the district
  instead of taking the first met: LOD/super-LOD sheets first, then ground, shell, detail/decal, then the rest
  (both `best_texture` and `best_texture_name`). Module rebuilt; the next satellite paint will show whether the
  dark and grey patches change.

- Repainted the nine-archive satellite with the ranked district fallback (11 min 27 s, cached): the dark-brown
  and flat grey patches are unchanged, so they are textures actually chosen (or a ground sheet) rather than the
  first-hit fallback; fixing them needs the drawable's own texture binding. The picture otherwise shows the full
  map with the northern county and Los Santos in colour.

- GTA V texture binding probe: the drawables `hw1_01_a`, `hw1_01_decalsa` and `hw1_01_ground` of x64j hold
  none of the lower-case one-at-a-time hashes of their heuristic texture names (`hw1_01_superlod`,
  `hw1_01_ground_lod`, ...), so the link to a texture is not a plain u32 name hash in the drawable; it goes
  through the shader's own structures and remains to be decoded. The loop over the owner's list ends here: all
  other items are in place and the GTA V satellite world codec renders the full map with the residual textures
  noted above.

- GTA V world codec: a model hash that several drawables carry (LOD levels or a dictionary whose children share
  a name) now takes the drawable with the most corners instead of the first met, so placed models get their
  fullest shape. Module rebuilt.

- The satellite repaint with the most-detailed-drawable choice finished the same as before (11 min 46 s, same
  picture size): the duplicate-named dictionary children change nothing visible. Then the phone map's two failing
  tests were fixed (a mark whose category is not in the checklist gets a kind of its own), the clippy arithmetic
  and index lints were cleared in the codec, world crates, phone map and desktop tests, and the FLIGHT hint was
  shortened to its limit — committed and pushed to dev (b443d45cc).

- GTA V material probe: `hw1_01_decalsa` holds the hash of `decal` at 0x19450, as the emissive drawables hold the hash
  of `emissive`: drawables name their shader or material, not their texture, which is why no texture-name hash is
  found in them. The full workspace test suite (`cargo test --locked --workspace --all-targets`) passes.

- GTA V texture choice now matches by shared name words: a model and a texture whose names share three or more
  underscore words belong together (`hw1_01_wall_001` takes `hw1_01_wall_lod_001`); the repaint (8 min 40 s,
  cached) shows a new dark-green forest area in the north-west that was brown before; the other residual patches
  and the white east area are unchanged. Pushed as 1d7a69c13.

- GTA V texture choice: when no texture of a model's own district fits, a texture of any district whose name
  shares at least two words with the model's is taken (`zz_forest_01` -> `cs_forest_01_lod`). Module rebuilt and
  pushed (1715c97fb); the next paint shows its effect on the remaining white/dark patches.

- The repaint with the anywhere texture fallback (8 min 50 s, cached) filled the eastern white area: it is now textured
  hills and buildings, and the HW1 city block picked up more colour; the dark-brown rectangular patches and the flat
  grey square in the south-west remain. README now describes "Side by side", "Look inside" and the street-level keys.

- GTA V: the dark-brown patches and the flat grey square were the game's reflection proxy meshes (map files place
  `dt1_21_reflproxy` 6.7 km and `dt1_05_reflproxy` 5.9 km around; a probe of x64e/f/i found them as the largest placed
  models). The world codec leaves `*_reflproxy` out; the repaint (9 min 9 s, cached) is now a clean, textured full
  map of the northern county and Los Santos with no dark or grey plains. The south-west airport/port area that the
  proxy had covered is missing for now: its real models come from archives not yet in the codec's list.

- GTA V: the codec's archive list grew to eleven archives (x64k and x64l added; a probe found the airport's `ap1_*` models in
  x64l and the port's `port_xr_*` in x64k). The repaint with them (about 14 min, cached) shows the full map at last: the
  airport with its runways in the south-west and the docks and terminal on the south-east now stand beside the city and the
  county. A few patches (red, yellow and green areas) are models wearing a neighbouring texture of their district.
- GTA V: palette strips (`*_pal`, the lookup strips decals take their colours from) are no longer chosen as a model's
  surface texture (`model_textures.rs`), so a model sharing a name prefix with a palette no longer takes its bright squares
  (`hw1_01_decalsa_pal`). More of the Enhanced drawable was looked into: a drawable holds its texture names as plain strings
  in `0x406b7940` objects, and can carry an embedded texture dictionary (`0x4068c308`); which geometry draws with which
  shader's texture is still to be worked out.

- GTA V: the repaint after the palette exclusion was identical to the one before (no palette had been chosen), so the
  bright red, yellow and green patches are not palettes.
- GTA V: a drawable's texture names are now read from its `0x406b7940` references (`Drawable.textures`), and a model
  prefers one of those that the scan found over what its name alone would guess (`best_texture_for`,
  `best_texture_name_for`; palettes, normal/reflection sheets and, unless the model is named so, glowing and decal
  sheets are left out). Repaint (about 16 min, cached): the airport, docks, city and county now wear far more of their
  real textures — runways and tarmac, county hills, roads, buildings — and a few big models still wear a wrong sheet
  (a red block downtown, a yellow patch on the west side) because which geometry draws with which of its drawable's
  textures is not decoded yet.

- GTA V: the per-geometry texture binding (material list of the shader, each material pointing at its texture
  references) was parsed and tried (`DrawableMesh.textures`, one surface per mesh texture). The repaint wore worse: large
  plain areas and rainbow patches, so it was reverted to the per-model choice; `world_textures` keeps its larger fuel
  budget. The layout is recorded in `docs/formats/gta-v-save.md` ("How a geometry finds its textures").

- GTA V: referenced textures now have to share a word with the model's name, and a plain sheet is chosen before a
  LOD sheet. Repaint (about 9 min, cached): much the same as the one before — airport, docks, city and county keep
  their real textures, and the red block downtown and the yellow patch on the west side stay; they come from
  district sheets whose names do share words with their models, so only the per-geometry binding can settle them.

- GTA V: with CodeWalker's `Drawable.cs` (`ShaderGroup`, `ShaderFX`, `ShaderParametersBlock`, `ShaderParamInfosG9`,
  `DrawableModel.ShaderMapping`) as the format reference, the per-geometry binding was redone: each geometry's
  material number comes from the model's shader mapping, and the material's diffuse parameter (`diffusetex` and
  friends) names the sheet. The repaint (about 25 min, cached) is the best yet: no red block downtown, no yellow patch
  west, the park and city blocks wear their own textures, and the airport and docks look right. GTA V World Map by
  Flamm64 holds prerendered map tiles only (not a codec), so it was not used.

- GTA V: resources (drawables and texture dictionaries) are now read in growing pieces (32 KB, 256 KB, 2 MB,
  8 MB) instead of asking for 8 MB of every one, which copied the rest of the archive to the module for nothing; the
  `world_shapes` operation got room for multi-surface shapes (100 T fuel, 48x memory). With the world already cached,
  the remaining 90% of the map painted in 114 s (was about 25 min for the whole map after the per-geometry textures);
  the picture is the same as the one before and the clean one with the right textures throughout.

- GTA V: the satellite picture written at 2048 (4 s from the tile cache) was looked over: county roads, hills, the
  city blocks and park, the airport and the docks all carry their textures with no glaring wrong patches; the middle
  lake stays a flat brown as the game's water is not drawn by the satellite painter. Packages (619), world-scene (63)
  and world-flight (10) tests pass on the multi-surface shape wire.

- GTA V: the flat brown lake was looked into. CodeWalker reads the game's water from `common.rpf\data\levels\gta5\waterheight.dat`
  (a big-endian `WMAP` grid of 50 m cells with river, lake and pool refs, built into quads by `Watermaps.cs`), but
  the Enhanced edition's `common.rpf` (19 MB, encrypted index) holds no deflate stream that inflates to `WMAP` at any
  512-byte block, so the water data either moved or changed format; the lake stays ground colour for now.

- Phone map (iOS and Android): the page can be added to the home screen as an app of its own. It now carries a web
  app manifest (standalone display, dark theme colour, 192 and 512 icons and a maskable one), the Apple web-app
  metas and a 180-pixel touch icon, served under the same keyed path (`manifest.webmanifest`, `icon-*.png`,
  `apple-touch-icon.png`); the page tries to keep the screen lit with the Screen Wake Lock API where the browser
  allows it and hides the screen-timeout hint when it does; the page no longer rubber-bands when pulled.

- Phone map: the phone's back gesture (Android back button, iOS swipe) closes the kinds sheet instead of leaving the
  map; buttons give a pressed hint and the sheet's buttons are 44 px tall; text size is not inflated in landscape on
  iOS; the sheet keeps clear of the home indicator; the manifest names the app `id` "./".

- Phone map: the map canvas tells a screen reader the game's name and the next place with how far it is, kept up to
  date as the next place changes; iOS no longer turns numbers in the page into phone-number links.

- Phone map: README now tells how to open it ("Map on your phone", the address and QR code, "Show the map on a phone")
  and that the page can be added to the home screen as an app of its own; the phone switch's hint says so too.

- Phone map: picking a place on the map or tapping the next-place card gives a short vibration where Android allows
  it; the kinds sheet scrolls with the phone's momentum.

- Mobile app (iOS and Android): `mobile/sa-mod-map` is a Capacitor 9 shell for the phone map. It keeps recent PCs,
  scans the QR code SA Mod Manager shows (Capacitor ML Kit Barcode Scanner; Google Code Scanner on Android, ML Kit on
  iOS) or takes a typed address, and opens the manager's page inside its WebView (cleartext LAN allowed, camera and
  local-network usage descriptions, generated icons/splash, iOS privacy manifest). Privacy policy and store listing
  answers are in `mobile/sa-mod-map/PRIVACY.md` and `store/listing.md`. Built here with a portable JDK 21, Android SDK 37
  and Gradle 9.8.2: debug APK, and a release signed with an upload key kept outside the repository
  (`F:\build\app-release-key`), producing `F:\build\sa-map-dist\app-release.aab` (for Play Console) and
  `app-release.apk` (to install directly). Still the owner's: Play Console and Apple Developer accounts, keystore backup,
  a public privacy-policy URL, store screenshots, and a Mac with Xcode to archive the iOS app.

### 2026-12-30 — GTA V lists the categories without places on its map
- A `[[layer]]` in `world-map.toml` can give `no_positions` and why instead of a position codec (contract 1.11). Its items
  appear in the map lists as having no place, and the map says why; a user `map.toml` still gives them places and takes
  the layer's place.
- GTA V uses it for wildlife photographs, shops held up, garages/hangars/helipads/marina slips and bail bonds brought in
  alive, so those categories are no longer absent from the Map tab. The seven other hidden-package collections keep their
  positions from the user's own map file (the Enhanced install's `.sa-mod-manager/map/map.toml` has all of them: letter
  scraps, spaceship parts, epsilon tracts, nuclear waste, submarine pieces, monkey mosaics and the rest). On this PC's
  saved view, 27 categories were hidden and "Missing" plus "Can do now" were on, which folded story-locked collectibles
  (epsilon tracts, nuclear waste, submarine pieces, etc.) under "Nothing to do now"; clearing the eye and those two
  filters shows all 33 layers (867 placed markers).
- Wildlife photographs have no fixed places (the animals roam); hold-ups, vehicle homes and bail bonds have places only in
  the game's scripts, which the owner can supply in their own `map.toml`; the legacy install has no `map.toml` yet.

- Phone map: "What is done too" and "What comes later" start ticked, so every collectable, including the ones a save
  has not unlocked yet (nuclear waste, submarine pieces, epsilon tracts and the rest), is drawn on the phone without
  opening the kinds sheet first.

- Phone map ergonomics: on narrow screens the kinds sheet rises from the bottom as a sheet with a grab bar and
  closes when the map is tapped; the control column gained closer/farther buttons beside turn/follow/kinds; buttons are
  52 px and a tap picks the nearest marker within a wider finger radius (34 px).

### 2026-12-31 — GTA V hidden packages tracked by hand
- A `progress.toml` category can say `state = { by_hand = true }` when the save does not record its items (contract 1.12):
  every item is unknown in every save and the user's own marks tick them in the checklist and on the map.
- GTA V lists the 15 hidden packages (11 money briefcases under water, $143,500; 4 at the Altruist Camp, $25,000 each)
  with values in their names. The package has a `no_positions` map layer; the Enhanced install's own `map.toml` supplies
  all 15 places from `underwaterpickups.c` and `altruist_cult.c` (the $3,000 twelfth wreck is not one of them), so all 15
  markers show on the PC and phone maps.

### 2026-12-31 — Map beside the game without mods, and the phone map without a window
- Steam launch prompt: added "Play without mods, with the map" (and "Play with the map on your phone" / "Play without
  mods, map on your phone"): the no-mods map choice opens the manager's map beside the unmodded game without an active
  profile, so GTA V can be played as installed with the map beside it; the phone choices start only a console phone-map
  server (no manager window). `--choice no-mods-with-map` / `no-mods-with-phone` / `last-profile-with-phone` added.
- Phone map: new headless `sa-mod-manager phone [--game] [--profile] [--save] [--local] [--stop-with]` command serves
  the phone page without the manager window, prints address + QR (ANSI), follows saves via the save watcher, reads live
  position/counts for SA and SR2 (never GTA V memory), and exits with Ctrl+C or when the launching shim ends. Reuses
  `ShownMap::read`, `phone_places`, map picture/icons and `PhoneMap`; route/GPS way is null in headless mode.

### 2026-12-31 — GTA V's world from above and in three dimensions, with everything the game has for it
- **Distant models.** The dictionaries of distant models name all of theirs alike, so 71,865 of the 73,853 that the game
  places had been found nowhere, and the picture of the whole state was drawn from its horizon sheets. They are found by
  the hashes that the dictionaries list now, and each thing knows its simple version by the game's own numbers.
- **What was missing close by:** things that can break, the models in `x64c.rpf`, and how large a thing is. North Yankton
  and what is there only at night are left out.
- **One state of each place.** What only the game's scripts ask for is left out, except for what stands there when
  nothing has happened yet: until then the cargo ship lay beside its own wreck, the farmhouse stood in its ruin, and race
  arches stood in the streets.
- **One level at a time.** A world can say which simple version stands for which things (form 3, module contract 1.4). The
  3D view then goes down from the simplest level to the one that is near enough, once all of that is read, and reads what
  is seen from where one is; the picture from above takes the closest simple versions.
- **Each archive is looked through once** (`surveys`, module contract 1.4), several at a time, and what was found in it is
  kept for as long as the archive is the same, also when the module is another one.
- **Textures** come with their smaller sizes and at most 1,024 pixels wide, and leave the graphics card with the last
  thing that wears them. That holds for every game.
