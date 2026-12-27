# Expanded scope: from stress-tested GTA/SR manager to a general modding workbench

This plan records the enlarged brief that follows the GTA/Saints Row stress
run. It does **not** replace the existing plans; it names the new workstreams,
their layers, what already exists, and the order the owner asked for.
The second wave (Steam/Workshop, online isolation, Special K, diagnostics,
foreign-list ownership, XVPE extraction, conflict hierarchy, cadence/metrics)
is recorded in `expanded-scope-2.md`; its ordering rule is the same.

## Ordering constraint

The owner's words: *"leave the plurality of all these games until the end
after the gta and sr phases are completely finished since we want this to be
used for real gaming for a few games soon to get environmental feedback."*

So:

1. GTA/SR phases first. The stress-run analysis is complete and every recorded
   finding is fixed or decided; the run itself stays in fixture state until the
   owner declares it finished (see `stress-test.md`). Environmental feedback
   from real gaming is the input to everything below.
2. New GTA/SR-scoped workstreams (E1–E5, and GTA/SR parts of E6) run now.
3. Multi-game adapters (E7) start only after the GTA/SR phases are declared
   finished, with real-play feedback folded in.

Hardcoding policy, restated for the new scope: game/mod specifics belong in
**adapters, rules data, or tests/fixtures** — never in generic pipeline code.
Tests may encode real-world complexity and specific packages deliberately.

## Workstreams

### E1. Real-world data as test data (in scope now)

The stress run produced ~150 real packages across five games and a catalogue of
shapes and failure modes (`stress-test.md`, F1–F61 plus the decided items).
Those paths live on E:/D: and cannot be test dependencies; the durable form is:

- keep each observed shape as a **synthetic fixture** in the test suite with a
  comment naming the real package it reproduces (many already exist);
- extend the smoke suite with integration cases built from batches that only
  have unit coverage (portable zip/folder fixtures shaped like the originals);
- keep the stress docs as the evidence catalogue that justifies each fixture;
- a fixture inventory section (package → reproducing test) so gaps are
  visible.

Fixture inventory (observed package → reproducing test; `A` = analysis-level
unit test, `S` = smoke test through the real binary):

| Observed package / batch | Shape | Test |
|---|---|---|
| NaturalVision Evolved (batch 23) | cumulative `.oiv` parts, INSTALL/UNINSTALL pairs, density options | A `naturalvision_style_parts_and_addon_pairs_are_classified`; S `naturalvision_style_package_imports_as_manual_openiv_steps` |
| DriveV 7.0 (batch 23) | Install/Uninstall `.oiv`, FiveM resource, readme archive destination | A `drivev_style_package_separates_install_uninstall_and_destinations`; S `drivev_style_package_imports_as_manual_archive_steps` |
| SR3 Female Nude (batch 7, F45) | loose `xtbl`/`str2_pc`, hair delivery alternatives | A `saints_row_loose_overrides_are_plan_content`, `loose_override_detection_is_adapter_scoped`; S `saints_row_3_loose_overrides_import_as_game_root_content` |
| SR2 no-intro (batch 6, F14) | `videos/` payload with no rule | S `saints_row_2_unrecognised_payload_imports_as_manual_placement` |
| Fluffy `Games/<GAME>/Mods` archive (E6) | `modinfo.ini` wrapper folder | A `fluffy_modinfo_metadata_is_collected`; S `fluffy_shaped_archive_imports_with_modinfo_metadata` |
| QuantV / iCEnhancer ReShade+ENB (batches) | key=value presets, sections, duplicate keys | A `presets.rs`/`diff_tests` unit tests; S `preset_inspect_and_mix_work_on_reshade_style_configs`, `preset_mix_plan_takes_settings_from_several_presets` |
| SA texture/asset libraries (stress profile) | loose `txd`/`dff` targets | S `compose_builds_a_package_from_picked_files_with_provenance` (winner/`--from`/`--skip`/plan) |
| GTA IV handling/EFLC builds (batch 27) | per-vehicle token tables, line overrides | S `conflicts_diff_reports_lines_for_every_text_conflict`; real-state `explain`/`conflicts --diff` |
| MO2/LOOT/Bethesda lists (interop) | `modlist.txt`, `plugins.txt`, LOOT YAML | S `loot_order_import_applies_rules_and_reports_a_missing_target`, `order_export_writes_tool_lists_and_round_trips_through_mo2` |
| FusionFix versions (batch 27, F61) | `.img` external-tool steps shared across versions | A `shared_external_tool_paths_collide_after_normalization`, `uninstall_and_save_steps_never_collide`; S `conflicts_json_reports_shared_external_tool_steps` |
| Encrypted `sa_mixsets` (batch) | AES-encrypted archive needing a password | S `an_encrypted_package_needs_the_password_flags` (committed AES-256 zip; 7-Zip required to extract, as the manager already requires for `.7z`/`.rar`) |

The inventory no longer has an open gap: the encrypted-package path is a
committed fixture and smoke test, and external-tool collisions are covered
beside the file-conflict fixtures.
External-tool collisions are now fixture-covered, and `conflicts --json` reports
them beside file conflicts (`manual_step_collisions`), matching the real GTA IV
profile's five FusionFix step collisions.

Fixtures added so far reproduce real packages named in comments: the Fluffy
`modinfo.ini` package, ReShade preset mixing (QuantV), a NaturalVision-shaped
package (cumulative PART ONE/TWO installers, INSTALL/UNINSTALL `.oiv` pairs,
trash-density level choices), and a DriveV-shaped package (Install/Uninstall `.oiv`, FiveM resource, `Optional Traffic Edits`
with originals under `Uninstall/`, readme-declared archive destination). That
last fixture exposed a real inconsistency: option folders were only detected
from stored directory entries, and a zip need not store them (Python's zipfile,
some packers), so the same content gave options in a folder import but not in
a zip. Name-based option detection now derives folders from file paths too
(`mark_named_option_folders`), making detection independent of how the archive
was written. Batches that had only unit coverage are becoming integration
cases: the NaturalVision-shaped package (batch 23) now goes through the real
binary too — imported as six manual OpenIV steps (cumulative PART ONE/TWO, an
INSTALL/UNINSTALL pair, `uninstall` classified as removal not installation)
with the trash-density folders recorded as options and no install roots, which
is exactly the shape the stress run produced. The DriveV-shaped package got the
same treatment: the real binary records its Install/Uninstall `.oiv` pair
(removal classified as `uninstall`), makes the traffic file an OpenIV step from
the readme's declared archive destination (keeping the readme line as
evidence), treats the originals under `Uninstall/` as removal steps, lists the
`FiveM` folder as manual placement, and records `Optional Traffic Edits` as an
option. The SR3 loose-override package (batch 7, F45) is pinned the same way:
its `.xtbl`/`.str2_pc` files become two game-root install roots with no manual
payloads, and the `Pubic Hair`/`Waxed` delivery folders are listed as
alternatives with the "include one" note. The SR2 no-intro shape (batch 6,
F14) is pinned too: a `videos/` payload with no install rule imports as one
`manual placement` step with no roots, and the readme's vague "copy" line does
not turn into an install root. The Fluffy Manager layout (E6) is
pinned through `import` too: a `PinkSherry/` wrapper folder imports as
`wrapper-folder`, keeps `PinkSherry/modinfo.ini` as `fluffy-modinfo` metadata
with name, version and screenshot, and lands as one manual-placement step on a
supported root (DMC5 itself still waits for an adapter).

### E2. ReShade and ENB as first-class configs (in scope now, GTA/SR)

Deep integration means: read presets, list their properties with file/line
provenance, compare two presets property-by-property, and **mix** — choose
properties from preset A and B to write a new preset. Build on what exists:

- `parsing/text_diff` and `explain --diff` already pair setting lines by key;
- profile patches already understand `key=value`, `key: value`, `[Section]`
  scopes and token tables, with `set-key`/`remove-key`;
- the conflict index already routes ReShade/ENB files (`.ini`, `.fx`, textures)
  through normal mods.

Discovery came first: `configs [profile] [--match <pattern>] [--from
<mod-id>] [--json]` lists the key=value configs a profile deploys (`.ini`,
`.cfg`, `.conf` whose winner parses to settings) with provider list and setting
count — the inventory preset tools work from (real SA profile: 122 configs;
GTA IV: FusionFix `.ini` with 78 settings from two providers and ZolikaPatch
with 2,146; GTA V: 13).

First slice done: `preset inspect <file> [--json]` lists every setting with
its `[Section]`, value and line number, and `preset mix <base> <overlay>
--output <file> [--only <Section/Key>|Key]... [--dry-run]` applies chosen
overlay values onto the base through the existing `set-key` patch engine
(comments, layout, duplicate sections and `=`-in-values preserved; a missing
key is added like a patch; unmatched selectors are reported). With no
`--only`, every shared setting whose value differs takes the overlay value —
an overlay pass, not a file replace. Verified on the real QuantV ReShade
presets (mixing the cinematic `Techniques` line into the basic preset applied
exactly one line) and on iCEnhancer/QuantV `enbseries.ini` for inspection;
unit tests parse sections/comments/`=`-in-values and cover mixing and
selector misses, and a smoke test runs inspect+mix end to end on
ReShade-shaped files (fixture provenance comment names the real package).

Second slice done: `preset diff <a> <b> [--json]` lists only settings that
differ (or exist in one side), with both values and line numbers, and
`preset export-patches <base> <overlay> --target <game-relative path>
--output <file> [--only …]` writes the same selection as a portable profile
patch document — validated through the parser the runner uses, so
`profile-import-patches` consumes it directly and no config file is
materialized. Verified on the real QuantV presets (diff lists overlay-only
effect settings with lines; exporting the Techniques mix yields one
`set-key` operation) and end to end in the smoke suite (export → new profile →
import → `profile-patches` shows the target and key).

Per-key value-source choice across three or more presets is now a document:
`preset mix-plan <base> --plan <file> --output <file> [--dry-run] [--json]`
reads a versioned recipe `{version, picks:[{from, only?}]}` and applies each
pick in order, so later picks see earlier results exactly like running
`preset mix` once per overlay — but one document names where every value came
from, and every pick reports its own applied count, unmatched keys and
unmatched selectors. Verified on the real GTA IV ENB configs (Excellent ENB's
medium settings as the base, the Low settings preset contributing its two
`FilterQuality` values and a second ENB contributing `BloomQuality`: three
settings applied, every unselected setting untouched), with a newer plan
version refused and a smoke test running the plan, a dry run and the JSON
report. Recipes also start from a single mix: `preset mix ... --save-plan
<file>` writes the invocation as a one-pick plan in the same versioned shape,
and replaying it reproduces the mix byte for byte (verified on the real ENB
pair), so a hand-tuned `--only` selection becomes the seed for a larger
recipe.

Selectors are gate-level too: `--only Section/*` takes every setting the
overlay has in one section (adding keys the base lacks, which is how a whole
quality block moves between presets) and `--only *` takes the entire overlay,
in every command that accepts `--only` (mix, mix-plan picks, mix-profile,
export-patches, diff-profile). Verified on the real ENB pair: `EFFECT/*` from
the simple ENB applied its two differing EFFECT switches
(`EnableBloom`, `EnableSkyLighting`) and left base-only EFFECT keys alone.

The UI surface landed in the Play panel: a **Preset remix** section takes a
game-relative config target and a losing mod id, **Preview differences** lists
each differing setting with both values and line numbers, and every row has a
**Take** button that records just that setting as a profile patch, while
**Mix into patches** applies the comma-separated selectors from the form (or
every shared setting when empty). It drives the same `diff_profile_preset` /
`mix_profile_preset` engine the CLI smoke-tests, with no new mixing rules.
The same section now has a **recipe file** field and an **Apply recipe**
button for `preset mix-plan` documents: each pick's provider and selectors are
recorded in order through `mix_profile_preset_plan`, so a multi-provider remix
assembled on the command line can be replayed from the UI.

Next slice for E2: recognizing ENB's non-`=` files (e.g. `enblocal.ini` is
plain ini but `enbseries.ini` uses `[SECTION]` + `KeyValues` rows already
covered) for the same mix flow, and exercising the new form interactively.
Placement landed: a high-confidence readme that says "copy the contents of X
in your GTA San Andreas" now makes X one game-root folder root, even when the
detector had mirrored it into `modloader/`. The real Ethmods preset installs
`-Main` to the root (44 files) with its proxy DLL planned separately at the
root (F96).

### E3. Asset picking and texture-pack remixing (in scope now, file-level first)

"Pick specific assets from specific mods to create your own texture pack."
Layered approach:

- file-level composition now: choose files/patterns from enabled mods and emit
  a local package or a portable profile bundle (the content index already
  knows which mod provides which target path, and `explain` resolves
  providers);
- asset-level naming later: adapters can recognise engine asset families
  (GTA `txd/wtd/ytd`, engine texture packs) so a pick names an *asset*, not a
  path;
- never copy bytes twice when a reference is enough: a composed profile should
  reference source packages and record picks; materialization still runs
  through the normal plan.

First slice done: `compose <output-dir> --take <target pattern> [--from
<mod-id>]... [--profile name] [--dry-run] [--json]` builds an ordinary package
folder from files picked out of a profile's content index. Each `--take`
selects every target matching the pattern; by default the profile's winner is
taken, and `--from` takes a named mod's copy instead (a target that mod does
not provide is reported, as is a pattern that matches nothing). Output paths
are game-relative and cannot escape the output folder. Provenance is recorded
twice: a `README.txt` inside the package summarises it (documentation, ignored
by import) and the machine-readable manifest is written beside the folder as
`<output>.compose.json`, so the composed package itself carries no stray
payload. Verified
on the real GTA V stress profile (picking `ExtendedCameraSettings.ini` shows
the preset provider; `--from` on the QuantV preset mod selects its two presets
and reports the `.ini` files it does not provide), and end to end in the smoke
suite (winner default, loser via `--from`, unmatched pattern). Asset families are now adapter-declared and selectable: `compose …
--take-family texture|model` matches every target whose extension the game's
adapter maps to that family (`txd`/`dff` for SA, `wtd`/`wdr`/`yft` for GTA IV,
`ytd`/`ydr` for GTA V); other adapters declare none until real data says
otherwise. Verified on the real profiles: the SA stress profile yields 1,647
texture targets from clean loose content, while GTA V reports
`unmatched: family:texture` because its textures live inside `.rpf`/manual
OpenIV steps — an honest result of the evidence-scoped mapping.

The profile model also has the inspect side:
`preset diff-profile <profile> --target <game-relative config> [--from
<mod-id>]` lists the settings that differ between a deployed config's winner
and a losing provider (the nearest loser by default) with both values and line
numbers. Verified on the real SA profile (`alsoft.ini`: winner nextgen weapon
sounds vs earshotmod, per-setting differences listed) and in the smoke suite.

Preset mixing is now part of the profile model too:
`preset mix-profile <profile> --target <game-relative config> [--from
<mod-id>] [--only <Section/Key>|Key]... [--dry-run]` finds both providers of a
config the profile deploys, takes the chosen values from the named (losing)
provider — the nearest loser by default, mirroring `diff-profile` and records them as `set-key` profile patches, which a run applies on
top of the winner's copy — Deep ReShade/ENB remixing without writing a new
file. Verified on the real SA profile (`alsoft.ini`: winner nextgen weapon
sounds, overlay earshotmod, one `[eax] enable=true` patch written, then
removed); the smoke suite proves the patch lands and a dry run adds none, and
`profile-patches` now prints key operations with their key/value/section.

A profile mix can take values from several losing providers in one ordered
recipe: `preset mix-profile … --plan <file>` reuses the versioned
`{version, picks:[{from, only?}]}` document `preset mix-plan` already accepts,
where `from` now names a provider mod id. Each pick is applied to the running
result — exactly like `preset mix-plan` — but recorded as `set-key` profile
patches, so later picks win for a key more than one provider changes, and one
profile write covers the whole remix. `--save-plan <file>` writes the resolved
selection as the same document (a one-pick recipe for a single `--from`), and a
`--plan` cannot be combined with `--from`/`--only` so the recipe is the only
source of selection. Verified on the real GTA IV profile
(`plugins/GTAIV.EFLC.FusionFix.ini` with four providers): a two-pick plan from
`fusion_fix-234` then `gtaiv.eflc.fusionfix` reports 7 then 0 operations
against the v5.1.2 winner, dry-run only. The smoke suite proves the recorded
patch count (3 after the two-pick recipe) and the saved document.


The pick can be installed in one step: `compose … --import` imports the
composed package into the library and adds it to the profile it was built
from, so a remixed texture pack becomes part of the running game without a
separate import/profile-add (smoke-covered end to end: compose with `--import`,
then `mod list` and the profile both show the new pack).

Picks can also exclude targets: `--skip <pattern>` (repeatable, same pattern
rules as `--take`) and an optional per-pick `skip` array in plan documents, so
a texture remix can take a family and leave out normal maps, readmes or a
specific file. Verified on the real SA stress profile: `--take-family texture
--skip '*_1a.txd'` reduced 1,647 texture targets to 1,643, removing exactly the
four `_1a.txd` files and nothing else; the saved-plan round trip carries the
skip list.

Selections are now documents: `compose … --save-plan <file>` writes the picks
as a versioned `${version, picks:[{take|family, from?}]}` plan, and
`compose <output> --plan <file>` replays it — so a curated texture pack is a
shareable, re-runnable recipe rather than a series of commands. Plans are
validated (exactly one of `take`/`family` per pick, version refused when newer
than supported), verified on the real GTA V profile (save then replay picked
the same preset `.ini`) and replay is covered in the smoke suite.

The pick-list itself is available: `assets [profile] [--family
<texture|model>] [--match <pattern>] [--from <mod-id>] [--external] [--json]`
lists every
content target the profile deploys with its providers in load order,
filterable by adapter asset family, name pattern and providing mod — the inventory a user curates before `compose`
(verified on the real SA profile: 1,647 texture assets with providers; family
filtering covered in the smoke suite). `--external` lists the game files
external-tool steps declare they write (OpenIV manifests) — including targets
only one mod writes and loose game files written outside an archive, filterable
by the same `--match`/`--from` flags — so the archive content GTA V hides from
the content index is visible for picking:
630 declared targets on the real GTA V profile, with loose adds such as
`QuantV.asi` labelled by their bare destination.

The UI picker landed: the mod-details window's Roots tab lists the selected
mod's content targets in the profile under a collapsible `Compose assets (N)`
header (capped so a 1,600-target mod cannot stall the frame), each target with
a button that copies its exact `--take "<target>" --from <id>` arguments for
`compose` — so a remix recipe is assembled from the mods the player is already
looking at. Targets can also be ticked (the selection survives tab switches in
egui memory), and **Copy compose command** builds one shell-ready command with
every chosen `--take`, the mod and the profile; a skip field adds
comma-separated `--skip` patterns to the same command, and paths with spaces are
quoted by the shared builder (`compose_command_line`), which is unit-tested.

Next slice: per E6, reading which asset paths other managers expose so imported
picks can name the same assets.

### E4. Replace-to-add-on conversion (game-dependent, GTA V first)

For vehicle/weapon replacements shipped as `Replace`, add-on delivery is often
possible by wrapping metadata into a `dlcpacks/<name>/` layout. This is
adapter-territory: GTA V add-on packs need `dlc.rpf`, `setup2.xml`, content
metadata and `dlclist.xml` registration. Slice landed: analysis explains replace-only content — when a GTA V package
offers replacement folders and no add-on sibling in the same family, a
context hint states that it is installed as a replacement and that add-on
delivery needs the author's add-on pack or an OpenIV-built `dlc.rpf`.
Verified by a unit/analysis test (replace-only hint present, both-variant
package silent) and checked against the imported car library, where every car
already ships both deliveries or add-on only.

Decision: **no automatic replace→add-on conversion.** The add-on layout is an
archive (`dlc.rpf`) plus registration data; generating it faithfully is an
OpenIV/repack operation the manager does not perform. Packages that ship both
already surface the choice, and replace-only packages get the explicit
guidance above. Revisit only if a proven `dlc.rpf` packer is integrated.

### E5. Mod-development workflow (in scope now)

"Full control over moddability … develop and test mods in an integrated and
ergonomic environment", with xvpe providing code injection later.

- a local package that is *editable in place* (adopted folders already model
  this) plus a deploy/iterate loop: materialize picks, run the game, capture
  conflicts, iterate;
- a "dev root" profile that references working folders without copying.
  First slice landed: `dev-link <folder> --profile <name> --target
  <game-relative path> [--source <subpath>] [--id name]` registers a working
  folder as an in-place local package (manifest under `local-packages/`, no
  library copy) and adds it to the profile, so a run reads the live folder and
  edits are picked up without re-importing. `dev-status [profile] [--json]`
  inventories every in-place package (dev links and adopted live folders):
  source and target, current file/byte totals against the counts recorded at
  link time (drift after an edit), whether the source still exists, and whether
  the package is enabled in the profile; on the real SA profile it reports the
  adopted `local_rosa_project_evolved` at 124 files, enabled, targeting
  `modloader/RoSA Project Evolved`. Verified on the real SA profile (a
  scratch folder appeared in the plan and was removed cleanly) and end to end
  in the smoke suite (plan sees a file added after linking);
- integration points for xvpe are future work; the manager should expose a
  stable "deploy this profile / run this executable / collect the journal and
  diagnostics" surface that xvpe (or any tool) can drive. First slice landed:
  `prepare-run --json` returns `{profile, journal, overrides, launched,
  launch_args}` on stdout (logs stay on stderr), so a driver can deploy, keep
  the journal path for `cleanup-run`, and see exactly which preflight blockers
  `--force` waived. A launching run reports `launched: true` and the arguments
  it used; its outcome is already recorded for `last-run --json`. Verified on
  the real GTA IV stress profile: a `--force --no-save-backup --json` deploy
  printed the journal plus all 21 review overrides, then `cleanup-run` rolled
  back and the journal was removed. Unit and smoke tests cover the report.

### E6. External manager integration (GTA/SR now, others later)

- DMC5 manager (Fluffy Manager 5000): surveyed read-only in
  `dmc-manager-survey.md` — package layout, `modinfo.ini` contract (including
  the real-world `key=value` spelling our parser now accepts), `installed.ini`
  install state, backups, and the feature map. First integration landed:
  `modinfo.ini` is package metadata (`fluffy-modinfo`). A foreign-archive
  reader also landed: `foreign scan <dir> [--json]` describes every archive in
  a manager's mod folder (shape, entry count, declared metadata, per-archive
  errors) without importing — verified on the DMC5 folder (22 archives, names
  read from `modinfo.ini`, one without metadata). Foreign install state is
  readable too: `foreign state <installed.ini>` lists Fluffy's installed mods,
  install types and file counts (the per-file numeric suffixes turned out to be
  part of the mod file names, not manager metadata). `foreign diff
  <installed.ini> [--profile name]` compares that file set with a profile's
  plan targets and reports what a switch would drop and add; verified on the
  DMC5 state (433 installed files, no plan given) and end-to-end in the smoke
  suite with a synthetic plan. `foreign apply <installed.ini> --profile
  <name> [--apply]` carries activation: names are matched like every rule
  token, matched mods that are disabled are enabled (preview unless
  `--apply`), and unmatched installed mods are reported; the real DMC5 state
  against the GTA V profile previews safely with six unmatched names and no
  changes. Screenshot preview is implemented
  (`modinfo.ini` screenshots are package metadata and the mod details Roots tab
  opens them in the system viewer), and bulk import exists generically:
  `import-batch <folder> [options]` imports every `.zip/.7z/.rar/.wrap` in a
  folder serially, reporting failures and continuing — usable on a foreign
  manager's `Mods` folder for any game with an adapter (games without one,
  such as DMC5, wait for E7).
- GTA managers: survey the landscape (OpenIV handling is already modelled as
  manual steps; LOOT/MO2-style list import/export already exists for modlists)
  and record which proven formats are worth reading/writing. First reader
  landed: `oiv inspect <package.oiv> [--json]` parses OpenIV's `assembly.xml`
  through the normal archive path (zip, 7z or folder) and reports the package
  name/version/author and every archive + destination its `<add>` elements
  write. Verified on the real libraries: Realistic Euphoria Reactions lists 4
  targets across `update/update.rpf` and `common.rpf`; Sparky's Traffic
  Overhaul lists 118 targets under `update/update.rpf` — the knowledge a
  manual OpenIV step previously hid. That groundwork is now the conflict
  report itself: `conflicts` reads every enabled `.oiv` payload's manifest and
  lists each in-archive file written by more than one mod (text and JSON), with
  unreadable manifests named rather than silently skipped. On the real GTA V
  profile this surfaced 122 shared targets that the file-level conflict list
  could never see, preflight now warns with that count and three examples
  before a run, and `mod info` lists each step's declared written files (capped
  in text, complete in JSON). Uninstaller-named steps are excluded even when a
  stale import tagged them OpenIV. The mod-details Steps tab has an
  **External-tool writes** button that runs the same scan on request and lists
  every game file this mod's steps declare they write — marking the ones
  another mod writes too, and offering the provider buttons that record
  `step-choice` — plus `assets --external` for the whole profile's inventory.
  `explain <name>` falls back to that inventory when no content target matches,
  so a conflict reported as `archive::destination` can be explained too
  (providers and any recorded decision, in text and JSON).
  Once the user
  decides, `step-choice` records which package to apply per target; the
  decision is shown in every report and preflight stops counting that target as
  undecided; a decision that no longer matches a shared target is reported by
  doctor instead of silently looking resolved. `step-suggest [--json]
  [--apply]` covers the bulk case with the same rule file conflicts use — the
  provider latest in load order — previewing every undecided target and
  recording them in one profile write only with `--apply`; on the real GTA V
  profile it names all 120 shared targets (72 defaulting to Sparky's Traffic
  Overhaul, 39 to Custom Muzzle Core Effects, 8 to Realistic Weapon Play, 1 to
  E.R.O) and the preview writes nothing; the Steps tab's **Use load-order
  defaults** button records the same decisions without leaving the UI. The Steps tab itself offers an
  "apply <mod>" button per provider (the chosen one marked) and a clear button,
  so the decision can be recorded where the overlap is seen. Preflight also
  warns when recorded choices no longer match profile content, so a run cannot
  rely on a decision that has silently gone stale.
- The rule stays: integrate where a mature tool exists; implement in-house
  where it cannot express the semantics or xvpe can do it better.

MO2 profile switching carries activation as well as order:
`load-order --import-list <modlist.txt> --mo2 --apply-activation` applies the
`+`/`-` markers to matching profile entries (and Bethesda's `*` marker) before
ordering the enabled set, reporting how many mods were enabled or disabled.
Without the flag the import keeps its original reorder-only behaviour; the
`--json` report now includes `activated`/`deactivated` counts. Smoke-covered
with an MO2 list that disables one mod and keeps another.

### E7. Multi-game adapters (deferred)

Target list from the owner: Ninja Gaiden games, DMC, Doom, Batman Arkham,
Souls, Elden Ring, Nier, Ultrakill, Hollow Knight, HK: Silksong, Resident
Evil, Bayonetta, Marvel's Spider-Man, KCD 1/2, Witcher, Cyberpunk, RDR 1/2,
BG3, Battlefront 2 (2017 and classic), Stalker, Payday, Mafia.

Approach: adapters declare game root, variants, known directories, loose-file
extensions, archive tools and runtime layers; generic pipeline stays shared.
**Strategy pattern is the house rule for game-specific logic**: the owner asked
for full use of it, so per-game behaviour belongs behind `GameAdapterId`
methods (save/user-data names, manual-payload rules, variant tokens, loose
content extensions, asset families, payload placement) rather than in matches
scattered through policy code. Placement moved first: `target_root` now lives
in `game.rs` (GTA IV `plugins/`+`scripts/`, GTA V root+`scripts/`, Saints Row
game root, SA ModLoader/CLEO), and the planner delegates to it; the planner's
tests and the real SA (93 roots / 4,135 files) and GTA IV (79 / 763) plans are
unchanged. Overlay recognition moved next: `overlay_target` on the adapter
decides whether a source already carries a tree the game uses (GTA IV
`update/`/`common/`/`plugins/` with container aliases, GTA V's overlay folders
with root aliases, Saints Row's `Mods/`/`packfiles/`/`cache/`) or is ordinary
payload, replacing the planner-side dispatch. The detection vocabulary rule
followed: `game_directories_only_below_root` on the adapter says that GTA IV/V
packages treat a top-level `Data/` as tool data while SA/SR packages use the
SA-style tree from the root, and `detect` asks the adapter instead of matching
ids. Save handling followed: `save_locations` (Documents folders, Steam cloud
app id, SR2's LOCALAPPDATA folder), `save_scan_kind` (Rockstar `sgta4`/`sgta5`,
SR2, SR3, generic) and `save_folder_prefers_eflc` sit on the adapter, while the
save module keeps only the environment probing and traversal. Unknown-folder
placement completed the planner's adapter moves: `unknown_folder_target` on the
adapter says GTA IV/V keep an unrecognised top-level payload folder's name under
the game root (no ModLoader to route into), while SA/SR return `None`; the
planner computes only "is this source a file". Catalog policy followed:
`uses_sa_compatibility_catalog` (only SA profiles are checked against the
SA-runtime catalog) and `mod_folder_requires_patcher` (SR2's `Mods/` needs the
Juiced patch) are adapter methods, so `compat` asks instead of matching ids.
Adoption followed: `adopt_style` (loose IV/V trees, Saints Row's `Mods/`
collector, SA's ModLoader collector), `adopt_bootstrap_items` (executables,
loaders and runtime trees per game), `adopt_uses_identity_roots` and
`is_runtime_patch_folder` (Juiced core is SR2's) live on the adapter; `adopt`
holds no direct game-id matches and `doctor` asks the adapter for Juiced
folders. The save-snapshot policy joined it: `save_snapshot_kind` says which
files a snapshot keeps (SR2 `.bbsave` + profile files, SR3 `.sr3s*`, Rockstar
`Profiles/` + `controlmap.dat`, or the generic rule), while `saves` keeps the
traversal and filtering code. Bootstrap followed: `bootstrap_kind` picks the
runtime collector (IV, V, Saints Row, SA), `runtime_executable` and
`runtime_checks` are the Saints Row runtime entries as data (Juiced, Mods,
`packfiles/pc`, `cache/`, ...), and the large-address-aware presentation
(id/label/missing-detail and which executables to inspect) is adapter data;
`bootstrap.rs` keeps only the filesystem probing. The strategies live in
`crates/sa-mod-manager-engine/src/game_strategies.rs` (inherent `impl GameAdapterId` blocks plus private
helpers) so `game.rs` stays under the file-size limit while `crate::game::…`
paths keep working through a re-export. Package-content rules joined them:
`has_scripts_folder` (IV/V), `mods_folder_is_mod_root` (Saints Row),
`supports_add_on_delivery` (GTA V) and `has_sa_runtime_mechanics` (SA's
ModLoader/CLEO/catalog runtime) replace the remaining id matches in analysis,
preflight, run, load-order and the CLI. A compile-time guard test
(`strategy_boundary_tests`) reads the policy modules — now twelve, including
the four UI files that gate panels by game — and fails if any mentions
`GameAdapterId::` again, so the discipline is enforced rather than remembered;
adapter-scoped modules (the per-game doctor collectors and tests) are
deliberately exempt. The game panel's placement guidance moved too:
`placement_rules` and `uses_openiv_scaffold` are adapter data, and the UI's
SA-only gates use `has_sa_runtime_mechanics`. Runtime logs followed:
`runtime_log_files` lists the loader/script-hook logs a failed run writes and
how many tail lines the doctor keeps (IV's ScriptHook trio, V's two, SA's
ModLoader/CLEO pair as the Saints Row fallback), replacing five hardcoded lists
across the doctor and the last-run report.
Most of these are served by NMM/MO2 today, so first research which metadata
and formats are worth importing (`.esp`/`.esm`, `.pak`, `.ucas/.utoc`,
`.archive`, loose `.ini` etc.) and where an integration beats an in-house
implementation. Start only after the GTA/SR phases close.

**Adding a game is a strategy implementation, not a pipeline change.** New work
should land as: a `GameAdapterId` variant plus its methods in
`game_strategies.rs` (`as_str`, `display_name`, `manual_payload_rule`,
`is_save_file_name`/`is_user_data_file_name`, `variant_folder_tokens`,
`loose_content_extensions`, `asset_family`, `target_root`, `overlay_target`,
`unknown_folder_target`, `game_directories_only_below_root`,
`save_locations`/`save_scan_kind`/`save_snapshot_kind`,
`adopt_style`/`adopt_bootstrap_items`/`adopt_uses_identity_roots`/
`is_runtime_patch_folder`, `bootstrap_kind`/`runtime_executable`/
`runtime_checks`/large-address-aware data, `runtime_log_files`,
`content_hazard_kind`, `has_scripts_folder`/`mods_folder_is_mod_root`/
`supports_add_on_delivery`/`has_sa_runtime_mechanics`,
`uses_openiv_scaffold`/`placement_rules`), a detector in `game.rs` for its
executable(s), and — before any feature work — a real package from the owner's
drives turned into an analysis test plus a real-binary smoke test (the E1
fixture pattern). The strategy boundary test will fail any policy module that
matches game ids directly, and the first real packages are the evidence that
chooses each method's answer.

## Decisions needed (owner)

1. E3 output shape: a portable "composition" document (profile + picks) vs a
   new local package carrying references; either can materialize the same way.
2. E4 default: should replace→add-on be offered only when the package ships
   add-on metadata, or also generated from scratch (riskier)?
3. E6 DMC integration: import/export its lists, drive its manager executable,
   or only study it for features to generalise?

## First unit

E2 (`preset-inspect` / `preset-mix` over generic key/value configs) — it is
GTA/SR-scoped, evidence-rich (many ReShade/ENB packages were imported), and
builds directly on the existing key parser and portable patch format.
