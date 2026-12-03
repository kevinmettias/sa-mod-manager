# Expanded scope, second wave: game environment, integration and diagnostics

This plan records the enlarged brief issued 2026-12-02 (after the first
`expanded-scope.md`). It adds the game-management, Steam, Special K, online
isolation, diagnostics and XVPE-consumer workstreams to the existing
GTA/Saints Row program. The ordering rule is unchanged: the GTA and Saints Row
phases finish before new ecosystems (E7 in `expanded-scope.md`).

The operating rules in the loop prompt (`Execution, Architecture and
Validation Requirements`) apply to every item here. In particular: no
anti-cheat or multiplayer-restriction bypass; fail closed when online safety
cannot be established; prefer authoritative external state over a duplicate;
and record a blocker instead of inventing work.

## Evidence reviewed

- `C:\Users\kmett\Downloads\Brainstorming\XVPE\sa mod manager.txt` — the
  repository review and the appended requirements. Key conclusions adopted:
  the product is a game management/modification/composition/development
  environment; the L0–L6 layer hierarchy decides where logic belongs; conflict
  analysis should grow past file-level (document → record → asset →
  sub-asset → runtime); derived packages are first-class artifacts with
  provenance; consolidation every ~5 iterations; per-game completion gates and
  engineering metrics rather than feature counts.
- Existing records: `stress-test.md` (F1–F92), `status.md`,
  `expanded-scope.md`, `conflicts-and-load-order.md`, `dmc-manager-survey.md`.

## Workstreams

### G1. Steam and Workshop integration (game management)

Scope: discover Steam installs/libraries and app ids, launch through the
supported Steam URL/CLI, and treat Workshop items as package sources for games
that use them (GTA V does not; Bethesda/Minecraft do, so this mostly matures
with E7). State ownership: Steam owns subscriptions and installed state;
the manager reads it (library folders + `steamapps/workshop/<appid>`) and keeps
only its own profile decisions. No duplicate subscription database.

First slice candidates: read `libraryfolders.vdf` + `appmanifest_*.acf` and the
existing instance registry to report Steam ownership/install path for
supported apps; launch a profile via Steam when the adapter says so. Verify
formats against the real Steam libraries on this machine before coding.

Landed (read-only): `steam status [--json]` resolves each registered game
install to its Steam library and `appmanifest_<appid>.acf`, reporting the app
id, manifest name and `StateFlags`, plus the installed workshop item count from
`steamapps/workshop/content/<appid>`. Steam stays the owner of all of that
data — the manager only reads it. Nested roots (GTA IV's `GTAIV` under
`Grand Theft Auto IV`) resolve through the common folder; roots outside a
Steam library are reported as such. Verified on the real libraries: GTA IV
12210, GTA SA 12120, SR2 9480, SR3 Remastered 978300, all `StateFlags 4`, zero
workshop items. Steam-based launching and workshop-item importing are the next
slices; no assumption is made about a game having workshop support without
reading its own manifest.

Workshop inventory landed: `steam workshop <app-id|instance-id> [--library
dir] [--json]` parses `appworkshop_<appid>.acf`'s `WorkshopItemsInstalled`
block (ids, sizes, update times, manifests), marks items Steam has downloaded
under `workshop/content/<appid>/`, and totals the bytes. Real evidence: a
registered instance resolves by id; the numeric form with `--library` reads
any Steam library. On this machine Civilization VI lists 80 installed items /
13.8 GB (all downloaded), while GTA V's manifest is empty — an honest zero, not
an assumption that the game lacks workshop support. Item content is not
imported yet; the inventory is the reference a later importer needs.

### G2. Online vs single-player profile isolation (safety, first-class)

Profiles gain an explicit `online_policy` (`single-player` | `online` |
`unspecified`). A single-player profile must not be able to reach the game's
online services through the manager's managed launch when the adapter has no
verified offline launch. Per-game adapter strategy supplies the supported
offline launch arguments (documented flags only) and the online-risk facts;
where none is verified, the gate fails closed with an explanation instead of
guessing. Never a network block, proxy, anti-cheat tool or process patch: those
are bypasses, not supported configurations. This also feeds KWB compatibility
knowledge later.

First slice: profile field + CLI/UI setter + preflight/launch validation that
names the adapter's evidence and refuses an unproven single-player launch.
Verify each game's supported flags from its own documentation/readme evidence
before adding them.

Landed: `profile-online <profile> <single-player|online|unspecified>` stores
`online_policy` in the profile (unspecified removes it; other profile extras
are untouched). Both managed launch paths (CLI `prepare-run --launch` and the
UI's launch action) run `online_launch_gate` before materializing: unspecified
and online profiles are unchanged; a single-player profile on a game with
online services either receives the adapter's documented offline arguments or
is refused with an explanation — never a network block, proxy or anti-cheat
manipulation. GTA V supplies `-scofflineonly` (Rockstar support, "Launching
Grand Theft Auto V on PC in offline mode":
https://support.rockstargames.com/articles/25mTxnG63MfCGZua50IhjH/ and the
full command-line parameter list); IV and the Saints Row adapters have
no verified switch and therefore refuse; vanilla San Andreas declares no
online services and needs no argument. The gate is deliberately limited to
managed launches — a profile prepared for manual launch cannot be enforced by
the manager, and that limitation is recorded rather than papered over with an
unverified claim.

The policy is now visible where it is used: the profile launch settings panel
shows it with Single-player / Online / Clear buttons, and preflight names the
consequence before any run — for GTA V, that managed launches add
`-scofflineonly` and a manual launch must add it too; for IV and Saints Row,
that managed launches are refused and a manual launch must not go online.
Verified on the real GTA V and GTA IV stress profiles (set single-player,
preflight showed the respective warning, then the policy was cleared again).

### G3. Special K integration

Special K is already present on this machine and has broken games before (see
the Saints Row 2 camera-spin episode). Integration is read/config oriented:
detect a global/local Special K install and profile (`SpecialK.ini`,
`Global/`), report whether a game is being injected, read SK's own logs for
errors, and let the manager apply/remove an SK config as a derived
configuration artifact (provenance + replayable recipe). State ownership: SK
owns injection behavior; the manager must not patch SK or the game to force
it. The next slice is a survey of SK's on-disk formats and an
`sk status <game-root>` read-only report; no injection changes.

Landed (read-only): `sk status [--root dir] [--json]` finds the Special K
install (default `%ProgramFiles%\Special K`), reads `Global/blacklist.ini`,
`Global/whitelist.ini` and the `Profiles/` game folders, and reports which
registered installs are blacklisted/whitelisted and which have a local SK
profile. Matching normalizes SK's escaped backslashes and the game path
case-insensitively; profiles are matched by Steam's manifest name or the
`steamapps/common` folder name. Real evidence: SK is installed with 9
blacklist entries, 1 whitelist entry and 72 profiles; GTA IV and Saints Row 2
are blacklisted (consistent with the earlier SR2 camera-spin episode), GTA SA
and SR3 Remastered have SK profiles, and no game state was changed. Injection
control and SK-config composition remain future slices.

Logs landed: `sk logs [--root dir] [--json]` inventories each registered
game's SK profile `logs/` folder (file name, bytes, modification time) and
includes the last non-empty `crash.log` lines (BOM stripped, large files named
but not read). Real evidence: the SA profile has six logs including a 13 KB
`SpecialK.log`, a crash log and `game_output.log`; the tail names the debug-
symbol warning SK itself recorded. Read-only, like the rest of the integration.

### G4. Diagnostics and debugging

Grow the existing doctor/last-run/journal surface into a session diagnosis:
associate a run with its profile revision, patches, load order, game version,
loaded modules (where readable) and crash/log evidence. Candidates for XVPE
contracts: Task Manager (process/module resource observations), Sniffer
(network/I-O observations during controlled diagnostics), Device Manager
(controller/audio/display state), Input Lab (input replay for bug
reproduction). Keep each integration read-only until a proven contract exists;
own no duplicated device/process state.

Runtime installation plan: `bootstrap-plan [profile] [--json]` lists every
file a run will not copy (bootstrap roots, loader/proxy DLLs and the game
executable inside ordinary roots) with its source, game-relative destination,
whether the destination exists and whether it is byte-identical. It turns
"install the runtime layer by hand" into concrete steps and exposes provider
choices. Real evidence: SA has 8 such files (modloader.asi from two providers,
vorbisFile/vorbisHooked, an ENB d3d9.dll missing at `modloader/…/d3d9.dll`, and
a bundled `gta_sa.exe`); GTA IV has 6 FusionFix/ENB DLLs, all present, with two
of three d3d9 providers identical. Read-only; no runtime is installed.

The completion gate now measures its runtime item from this plan (files,
identical/differing/present, missing with destinations) instead of counting
roots, so attention names the file that is absent. Doctor raises the same
missing files as a warning with the provider and the install command, preflight
names the plan/install commands in its bootstrap-root warning, and support
bundles carry the active profile's bootstrap plan.

Installation landed: `bootstrap-install <mod-id> [--dry-run]` copies one mod's
bootstrap roots as a persistent runtime layer under the run lock, backing up
any existing destination into `state/bootstrap-backups/<id>/` and writing a
manifest with each file's installed SHA-256; `bootstrap-uninstall <mod-id>`
restores backups or removes files it created, and refuses when a destination
changed since the install or is missing. The game executable and launcher names
are always skipped, copies are staged through a temp file, and a failure
mid-install rolls completed files back. Real dry-runs: SA's Silent's ASI Loader
would overwrite `vorbisFile.dll` (backup recorded) and leave `vorbisHooked.dll`
unchanged; IV's FusionFix 5.1.2 `d3d9`/`dinput8` are already identical no-ops.
No live runtime was installed on the owner's games.

Provenance: `bootstrap-status [--json]` reports each recorded install's files
as unchanged, changed or missing; doctor warns on drift (uninstall would
refuse), and support bundles carry the install list. Ownership is explicit: a
second provider overlapping a recorded install is refused until the recorded
one is uninstalled.

Landed: `support-bundle --output <folder> [--json]` writes a read-only
diagnosis folder — `state.json` (profile, mods, priorities, conflicts, saves,
last run), `doctor.json` (every finding with severity), `environment.json`
(manager version, game root, adapter, online policy, Steam app/manifest facts,
Special K status when installed, journal inventory), `logs.txt` (the last 200
manager-log lines) and a `README.txt`. It copies no mod sources and changes no
game state. Real SA evidence: 65 mods, 1 conflict, 8 preflight blockers, 13
warnings, doctor 0 errors / 0 warnings / 6 infos, 9 retained journals, Steam
and Special K facts present. Session correlation with loaded modules and
resource observations remains future work behind the XVPE contracts.

Doctor now also reports the tools around the game: a Steam app whose
`StateFlags` lacks the installed bit is a warning, a game root inside a Steam
library without a matching `appmanifest` is an info, and a Special K install
whose blacklist matches the game is an info naming the entries. Real evidence:
GTA IV's doctor reports `Special K blacklists this game` (entry
`common\Grand Theft Auto IV`), while SA — fully installed and not blacklisted
— gains no new finding.

The doctor findings are one diagnosis, not one per subsystem: a missing runtime
file whose name an adapter warning already carries is not repeated by the
runtime-layer check. The runtime check filters against every finding already
present, so GTA V's missing `dinput8.dll` appears once, while SA's ethmods
`d3d9.dll` — named by no adapter — still raises the runtime warning with the
plan/install fix.

### G5. Mod-development loop

Continue E5: dev-link, JSON deploy, recipe replay. Next ergonomic slice is the
file-level drift view (`dev-status --diff`) with recorded fingerprints, so the
developer sees exactly what changed since linking; then a repeatable
deploy–launch–collect cycle that keeps development deployments distinct from
imported revisions.

Landed: `dev-link` records a size+mtime fingerprint per file in its manifest,
and `dev-status` reports the file-level drift since linking — changed, added
and removed paths (text caps each list at 20; JSON carries all). Manifests
written before fingerprints (adopted live folders, older dev links) report no
file-level drift rather than inventing one; the real SA RoSA adoption shows
this honestly. The copy engine still compares content bytes when it deploys,
so the cheap fingerprint is a change overview, not a deployment decision. A
`dev-status --refresh` to re-baseline after a deploy is the next slice.

Refresh landed: `dev-status --refresh` rewrites each local package's counts,
bytes and fingerprints from the current folder, so the next diff shows only
changes made after that point. It also upgrades legacy manifests (for example
an adopted live folder) to fingerprint-aware ones without touching the game
files. Verified on the real SA profile: the adopted RoSA folder was refreshed
and then reads "files: unchanged since link" at 124 files.

### G6. Foreign mod-list import without duplicated state

Already: MO2 `modlist.txt`, Bethesda `plugins.txt`, LOOT YAML, Fluffy
`installed.ini`. MO2's list is read with MO2's own rules (`src/profile.cpp`):
`-` disabled, `+`/`*` enabled, no prefix enabled, separators ordinary, BOM
tolerated; the Fluffy-state commands refuse an MO2 file and name the import
command that reads it. Extend only where a proven format exists (NMM/Vortex exports are
XML/JSON with their own ownership semantics). Rule: import into a profile as a
decision record, but do not mirror the foreign manager's database; record the
source path/version in the profile so staleness is visible.

### G7. XVPE extraction boundaries (progressive, evidence-driven)

Candidates from the review, in extraction order: content identity,
atomic writes, text encoding/diff, hash cache, load-order graph, archive
interfaces, copy journal/rollback, composition, declared dependencies,
profiles. Extract leaf capabilities before the whole engine; add contract
tests at the boundary. Do not migrate unfinished abstractions; do not add
`no_std` pressure to the desktop application.

### G8. Composition and conflict semantics

Continue the hierarchy: file → document (section/key, existing) → record
(token tables, plugin records) → asset (texture/mesh/sound families) →
sub-asset → runtime. Every conflict decision remains explainable and
reproducible; derived packages carry source provenance and replayable recipes.
The next semantic slice is record-level comparison for the established
token-table formats and asset-family-aware conflict reporting where the
adapter declares families.

Asset-family conflict reporting landed: `conflicts --assets [--json]` groups
contested content targets by the adapter's declared family (SA `txd`/`dff`,
IV `wtd`/`wdr`/`yft`, V `ytd`/`ydr`), so "how many textures and models are
contested" is answered without game-specific branches in the report. The real
SA stress profile has no asset-family conflicts (its single conflict is
`alsoft.ini`, a config); the unit test covers texture/model grouping and the
unknown-adapter case. Sub-asset and runtime layers remain future work.

## Cadence, gates and metrics

- Failure injection exists for the copy/rollback path: a read-only destination
  fails a run mid-copy, and the test asserts the journal recorded the attempt,
  earlier copies were restored and no staging file remains. The same injection
  covers bootstrap install: a read-only destination fails the install, earlier
  files are restored, the backup folder and staging file are removed and no
  manifest is written.
- Every ~5th iteration is consolidation: duplication removal, boundary review,
  regression analysis or performance work instead of new features.
  First pass: `install_root_relative` / `install_root_destination` became the
  single owner of install-root layout for both `plan-run` and materialization,
  removing the preview's duplicate rule (the source of the F88 drift class).
  Second pass: `steam_instance_names` is the single mapping from Steam status
  rows to Special K profile-matching names (doctor, support bundle, `sk`).
  Third pass: Steam and Special K report text moved into their modules
  (`render_*`), leaving CLI handlers to parse and emit; output unchanged.
  Fourth pass: bootstrap enumeration is one planner shared by `bootstrap-plan`
  and `bootstrap-install`, so a plan and an install cannot disagree.
  The per-game completion gate is now measured: `report gate [profile] [--json]
  [--output path]` emits the review's checklist with measured statuses —
  inventory/review, manual requirements, runtime/bootstrap roots, preflight,
  declared dependencies, file conflicts, deploy/restore evidence, save policy —
  and names the owner-only items (real sessions, fixtures, unsupported
  functionality) as `manual` instead of inventing a verdict. On the real SA
  stress profile it reports 65 enabled mods (6 awaiting review), 44 manual
  steps, 6 bootstrap roots, 8 preflight blockers, 1 conflict, no recorded run,
  snapshot saves: 2 ok, 4 attention, 1 blocked, 3 manual, 1 unknown.
- Per-game completion gate (from the review): inventory/classification,
  requirements and options represented, mandatory dependencies validated,
  conflicts explained, deploy/restore reliable, runtime infrastructure
  validated, save protection verified, representative sessions manually
  validated, fixtures established, unsupported functionality documented.
  The current gate status lives in `stress-test.md`; live play sessions remain
  owner-gated.
- Maintain metrics beyond test counts: corpus coverage, automatic planning
  rate, incorrect-inference rate, unresolved steps, conflict explanation
  coverage, rollback integrity, cross-ecosystem reuse, import/deploy
  throughput, GUI latency, verified sessions. Never trade incorrect inference
  for a higher automatic rate.

## Blockers (recorded, not invented around)

- Real gameplay sessions and OpenIV application of built packages need the
  owner; stress fixtures stay until the owner declares the run finished.
- Special K / Steam / workshop verification depends on reading the real
  installations; no assumption is made about formats until inspected.
- Single-player online safety is per-game evidence; until a game's supported
  offline launch is verified, the gate refuses rather than guesses.
