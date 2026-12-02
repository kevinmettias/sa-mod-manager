# Conflicts, load order, and external tool integration

Working note for the stress-test loop. Two questions guide every change:

1. **Which layer owns this?** A rule about files, versions and load order is a
   package-manager concern; a rule about `modloader.ini`, `plugins.txt` or
   Fabric metadata is an adapter concern.
2. **Can a mature tool do it better?** Integrate where a proven tool exists
   (LOOT, Mod Organizer 2, Modrinth/CurseForge metadata, packwiz); implement
   in-house where the tool cannot express the semantics or where xvpe already
   has the machinery.

## What exists today

- Content index maps every enabled mod's files to the one path a run would
  write (`planning/content_parts`). Providers are listed in load order;
  `providers.last()` is the materialized winner.
- `conflicts` lists every target with more than one provider, the winner, a
  profile `winners` override, and ModLoader mergeability.
- `explain <target>` shows each provider's load order, ModLoader folder and
  priority. `explain --diff` (new) resolves each provider's source file and,
  for text/INI-like targets, prints the setting lines the winner adds and the
  lines a losing copy would have contributed. Comment-only diffs are ignored.
- Automatic control today: profile `winners` (choose a file's winner),
  `skip_files` (do not copy), `ignore_files` (ModLoader IgnoreFiles), folder
  priorities, and SA compatibility rules with `priority_above`.
- Load order today: per-profile numeric `load_order` per mod, ModLoader folder
  priorities, and catalog priorities. There is no general constraint solver
  beyond the SA priority-rule application.

## Layer map

| Concern | Layer | Where |
|---|---|---|
| What file lands where; who wins a path | package manager (any game) | content index, winners, conflict report |
| Line/setting-level difference between two copies | package manager (any game) | `parsing/text_diff`, `explain --diff` |
| Choosing a winner / skipping / masking a file | package manager (profile model) | `winners`, `skip_files`, `ignore_files` |
| Line-level patch of a merged file | package manager (future) | see “Patch model” |
| Ordering constraints between two packages, cycles | package manager (future solver) | `LoadOrderConstraint` |
| Reading `plugins.txt`, ModLoader INI, Fabric/Forge metadata | adapter | per-game adapter |
| Masterlist semantics, plugin metadata rules | external (LOOT) | integration point |
| Deployment/VFS and profile modlists | external (MO2) or in-house | see survey |

## Survey of existing tools

### LOOT (Bethesda)

- Masterlist + per-plugin metadata; user rules (`after`, `before`, `req`);
  group-based ordering. Sorting is a graph problem with tie-breaks.
- Integration options: invoke the LOOT CLI for its games; consume masterlist
  YAML and user metadata directly; or link `libloot`. The rule vocabulary
  (`after`/`before`/requirement) is small and game-agnostic — worth mirroring
  as our internal constraint type so a LOOT-derived rule and an in-house rule
  are interchangeable.
- Not applicable to GTA/Saints Row, but the *shape* of the problem is the
  same, so our solver should be usable for any adapter that can express
  ordering edges.

### Mod Organizer 2

- Profile = ordered modlist; per-mod file conflicts are shown as “wins/loses”
  on hover — the same content-index view we build.
- “Hide files”, “overwrite” folder, per-file winner selection: equivalents of
  our `skip_files`, direct-managed roots and `winners`.
- VFS/USVFS deployment is a deployment mechanism, not a semantic. We copy and
  journal (materialize) instead; no need to integrate, but the conflict UI
  vocabulary is a good reference.
- Integration point if a user runs MO2 for Bethesda titles: read its
  `profiles/<name>/modlist.txt` + `plugins.txt` to import an ordered modlist
  and conflict decisions. A read-only importer is feasible later.

### Minecraft

- Fabric: `fabric.mod.json` (`depends`, `suggests`, `breaks`) — machine-
  readable dependency/conflict metadata, unlike GTA readmes.
- Forge/NeoForge: `META-INF/mods.toml` (`[[dependencies]]`, `mandatory`,
  `versionRange`, `ordering`), plus mixin configs that can collide.
- Load order is mostly dependency/graph driven (Fabric Loader resolves before
  launch), not a user-sorted list like Bethesda.
- Integration points: a generic *metadata reader* for well-known manifest
  formats (`fabric.mod.json`, `mods.toml`, `manifest.json`) that feeds the
  generic dependency model; packwiz/Modrinth metadata as discovery catalogues.
- This is where our dependency catalog should come from for Minecraft, not
  readme heuristics.

### General lessons

- Conflict reporting is a package-graph feature; the tool that sorts should
  consume the same edges the UI explains.
- Every external tool exposes *rules*; keep our internal constraint model
  powerful enough to represent them so integration is import/export, not a
  fork of behavior.

## Proposed generic model

### Load-order constraints

```
LoadOrderConstraint {
  subject: mod id,
  kind: Before | After | Requires | Conflicts,
  object: mod id / catalog id,
  reason: string,
  evidence: string,        // readme line, metadata path, user rule, masterlist id
  source: Builtin | Catalog | Readme | User | ExternalTool { name },
}
```

- `Requires` adds an edge (dependency must materialize), `Before/After` add
  ordering edges, `Conflicts` marks incompatibility.
- Solver: topological sort over ordering edges with a deterministic tie-break
  (existing profile load order, then mod id). Cycles and unsatisfiable
  constraints are reported with the participating edges, never silently
  broken.
- SA's `priority_above` rules become `Before/After` constraints at the adapter
  boundary; ModLoader folder priorities remain the adapter's materialization
  detail.
- External import: LOOT user metadata (`after`/`before`/`req`) and masterlist
  entries map directly onto these variants; the importer can be CLI-only at
  first.

### Patch model (fine-grained override)

Today the granularity is “whole file wins/loses/skips”. The next step is a
profile-level patch layer applied during materialization:

```
patch:
  target: data/handling.cfg
  mode: merge-sections | set-key | remove-key | replace-lines
  entries:
    - key: INFERNUS
      field: handling
      value: ...
```

- Generic operations are line/key oriented (`set-key`, `remove-key`,
  `replace-lines`); section/file format knowledge lives in an adapter or a
  small format registry (INI/CFG/IDE/JSON).
- Patches are journaled like any other write, show up in `conflicts` and
  `explain --diff`, and are exportable as a portable patch file (manual
  patching path).
- This is where “tools to patch it automatically or manually” stops being an
  instruction and becomes data.

## Roadmap (in dependency order)

1. **Done**: `explain --diff` per-provider source + text/INI line differences;
   winner/skip/ignore remain the automatic controls. Changed lines on the two
   sides are paired by key — the text before `=`/`:` when present, otherwise
   the first whitespace-separated token — and, when the file uses `[Section]`
   headers, by `Section/Key`, so a key repeated under two sections never pairs
   across them and every generated `set-key` carries its section. A config
   record reads as one
   `override \`APC\`: winner L89 … / loser L92 …` block (verified on the live
   GTA IV `handling.dat` conflict), with winner-only and loser-only lines
   labelled separately. `explain <target> --patch-template` turns the diff into
   a portable patch document (`set-key` per overridden key, carrying the losing
   provider's value) in the exact shape `profile-import-patches` reads — a
   conflict can become a reviewed patch without hand-writing offsets. The mod
   details **Conflicts tab** has the same action per overwritten file as a
   “Keep mine” button, which builds the same template restricted to that mod's
   losing values and merges it into the selected profile. The same evidence is
   available for the whole profile in one pass: `conflicts --diff [--limit N]`
   runs the per-provider comparison over every text/config conflict in a
   single content scan and prints each target's winner, providers and keyed
   override lines (or says only comments/ordering differ). Verified on the real
   GTA IV profile: 162 file conflicts, 33 with line-level differences, the
   `handling.dat` entry showing per-vehicle overrides with both sides' line
   numbers in about a second. A provider whose file matches the winner byte
   for byte is classified `identical` rather than `text` (or than `binary`
   for non-text targets, proven by size and content up to a 32 MiB review
   limit), and a target where every losing provider is identical is counted
   in a separate `identical` total instead of being listed as a line-level
   difference: on the same profile 34 of the 162 conflicts were fully
   byte-identical (shaders, `.gxt` text, `playerped.rpf`, …) with nothing to
   review or patch and only the landing copy decided, leaving 19 with real
   line-level differences; the summary also counts the remaining **109 without
   line review** (binary content or unreadable copies), so 19 + 34 + 109
   accounts for all 162 instead of leaving a silent remainder. The per-mod
   view `conflicts --by-mod [--json]`
   turns the same list into wins and losses per mod, sorted so the mod that
   only loses comes first — the ordering candidate — after resolving any
   `winners` overrides; on the real GTA IV profile it reads FusionFix v5.1.2
   winning 148 files while three other FusionFix variants lose 148/117/117,
   and on SA `earshotmod` loses its one shared config to the weapon-sounds
   pack. The same report lists the winner/loser **pairs** those losses come
   from, sorted by file count — the smallest actionable ordering unit (on GTA
   IV, `gtaiv.eflc.fusionfix-v5.1.2 beats fusion_fix-234-… on 117 file(s)`
   twice over, which is the whole FusionFix-version decision in two lines).
   Each pair has an explicit action: `conflict-prefer <profile> <winner>
   <loser>` moves the loser immediately after the winner (every other mod
   keeps its relative position), and the center panel's **Conflict pairs**
   section lists the pairs with a `Prefer <loser>` button per row, loading
   on request so no content scan runs per frame. A pair counts only targets
   whose winner load order decides: a target fixed by a `winners` override is
   excluded (moving the loser cannot flip it), while the per-mod win/loss
   counts still include it. The panel also shows the shared external-tool
   total (`steps`) beside the pairs so the GTA V profile's 120-target
   ordering problem is visible where the file pairs are empty. The per-mod report also
   carries the external-tool half (`steps`: shared/decided/undecided and which
   provider the load-order default would apply per undecided target), so the
   GTA V profile reads as 120 shared targets instead of "no file conflicts";
   the suggestion counts come from the same pass `step-suggest` uses. The mod-details Conflicts tab shows the same
   evidence inline: each overwritten file has a **Values** button that loads
   this mod's losing keyed lines (winner line number and text beside its own)
   beneath the header, capped at 40 lines; "Keep mine" and the preview draw
   from one shared filter (`losing_differences_for_mod`), so what is shown is
   exactly what a patch would keep. Every previewed line also has a **Take
   mine** button that records only that key/value as a `set-key` patch
   (`single_value_patch_document`), giving per-setting manual patching without
   taking the rest of the mod's file.
2. **Done (first slice)**: `LoadOrderConstraint` + stable topological solver
   (`planning/load_order.rs`), fed by the SA catalog's `priority_above` rules
   and each mod config's `priority_above` list. `load-order [profile]
   [--json] [--apply]` reports the proposed order, every constraint with its
   evidence and status (`applied`, `in-cycle`, `missing-mod`), and a cycle
   error; `--apply` writes the order and the Profile view has a "Solve load
   order" button. Rule tokens match a mod's id, name and install-root
   sources/targets with separator normalization, so folder-named catalog rules
   find id-named imports. Readme `load after` instructions are the next edge
   source.
3. **Readme → constraints (both directions)**: a readme line saying "load
   after X" / "priority after X" (or "loads after") records an `after`
   constraint; "load before X" / "priority before X" / "loads before" records
   a `before` constraint, so whichever direction the author stated becomes a
   solver edge. Import persists it in `mod.json` as a `readme_order` entry
   (`kind`, `target`, `evidence` = file, line and text). The generic solver
   consumes these as `readme` edges, reported with the author's line as
   evidence and `missing-mod` when no enabled mod matches; generic
   continuations ("this", "the game", "all other mods") stay evidence-only.
   The target is read from the marker's own line first and the paragraph only
   as a fallback, so two adjacent ordering sentences cannot bleed into one
   another (the import smoke test covers both directions, and no current
   library readme uses "load before" — the support mirrors the established
   after-language). `Requires`/`Conflict` instructions still carry only
   runtime targets (CLEO, Mod Loader, …), which the dependency catalog
   already covers, so they remain evidence rather than solver edges.
4. **Metadata readers (partial)**: Fabric `fabric.mod.json`,
   Forge/NeoForge `META-INF/mods.toml` and Bethesda `.esp`/`.esm`/`.esl`
   plugin headers are read into `package_metadata`: id/name/version,
   requires/conflicts/suggests, `ordering = BEFORE|AFTER`, and a plugin's
   `MAST` master files as `after` declarations (a master loads first).
   Ordering declarations feed the load-order solver as `mod-metadata` edges;
   the rest is evidence for preflight and `mod info`. `pack.mcmeta`
   resource-pack metadata (format + description) is also recorded. Declared
   `requires`/`conflicts` are evaluated and satisfiable (item 7). **LOOT and
   MO2 import are in** (see item 5). MO2:
   `load-order --import-list <modlist.txt> [--mo2]` applies an MO2 modlist
   (top = highest priority, so the list is reversed) or a plain ordered list
   to the profile, reports unmatched names, and keeps unlisted enabled mods in
   their current order. `--apply-activation` also applies the list's `+`/`-`
   markers (Bethesda `*`) to matching profile entries, so switching from MO2
   carries which mods are enabled and not just their order. Verified on the SR3 stress profile. The same command
   reads Bethesda `plugins.txt`: its `*` enabled marker is stripped and the
   file's first-to-last order is applied as load order. The export side is
   the exact inverse: `load-order --export-list <path>` writes the profile's
   current order as an MO2 `modlist.txt` (with `--mo2`: highest priority
   first, `+`/`-` per activation, disabled entries included) or as a
   Bethesda-style `plugins.txt` of the enabled entries in load order, so an
   order can move through a mature tool and be read back unchanged (the smoke
   suite proves export → scramble → import → export and the MO2 convention
   both ways).
5. **Done**: external import behind explicit commands; no network by default.
   `load-order --import-list` reads an MO2 `modlist.txt`, a Bethesda
   `plugins.txt` or a plain ordered list. `load-order --import-loot <yaml>`
   reads the ordering subset of a LOOT userlist or masterlist: `plugins:`
   entries' `name`/`after`/`before`/`req`/`group` and `groups:` entries'
   `name`/`after`, in block or inline-list form, with quoted scalars and
   comments; `msg`, `dirty`, `tag` and other metadata (and their nested lists)
   are skipped. `after` and `req` load the target first, `before` loads the
   subject first, and a group `after` orders every plugin in one group relative
   to another; a plugin with no `group` sorts in LOOT's `default` group. Every
   rule becomes a `LoadOrderConstraint` edge with source `loot` and the YAML
   file as evidence, so it solves alongside catalog and metadata edges and is
   reported with the same statuses. The command previews by default,
   `--apply` writes the solved order (refusing a cycle), and unmatched plugin
   names and missing rule targets are reported; `--json` emits the report. The
   export side is `--export-loot <path>`: it writes the derived ordering edges
   (catalog, metadata, readme and creator rules — not edges imported from LOOT)
   as a LOOT userlist with single-quoted, escaped names, one `plugins:` entry
   per rule subject. It is the inverse of `--import-loot`: the real SA profile
   exports its two catalog rules and imports them back with zero unmatched
   names; a profile with no edges writes `plugins: []`.
6. **Patch layer (first slice done)**: profile `patches` applies ordered
   line operations (`replace-line`, `remove-line`, `insert-after`,
   `append-line`) to a game-relative target after every mod copy of a run.
   Encoding is preserved, writes are journaled (`patch_applied`,
   `patch_unmatched`, `patch_missing`) and `cleanup-run` restores the pre-run
   bytes. Managed by `profile-patch` / `profile-patches` / `profile-unpatch`;
   the smoke suite proves apply-and-restore end to end. **Format-aware key
   operations are in**: `set-key` and `remove-key` understand the common
   key/value line shapes — `key=value`, `key: value` (a colon counts only
   before the first whitespace, so URLs and Windows paths in values are not
   mistaken for keys), and whitespace token tables such as `handling.dat`
   (`INFERNUS 1300.0 …`) — with an optional `[Section]` scope for INI-like
   files. `set-key` replaces every matching line in scope (keeping its existing
   separator/spacing) or appends the key when absent, using `=` in files that
   already use it and whitespace otherwise, and creating the section when the
   named one does not exist; keys match exactly and case-sensitively.
   `remove-key` removes every matching line and reports an unmatched key.
   `profile-patch … --op set-key --key K --value V [--section S]` writes them;
   unit tests cover INI sections, token tables and parsing, and a smoke test
   proves apply-and-restore. Patches are portable data:
   `profile-export-patches <profile> --output <file>` writes the map as JSON and
   `profile-import-patches <profile> <file>` merges it into another profile
   (`--replace` swaps the whole map). Imported operations are validated by the
   same parser the runner uses, and the round trip is covered by a unit test
   and the CLI smoke suite. `profile-patches <profile> --preview <target>`
   applies the profile's patches for that target in memory (same parser,
   engine and encoding) and reports operations, applied/unmatched counts and
   the lines that would be added, changed or removed — no run, no write.
   **The editor is in the profile/Play panel**
   ("Profile patches (applied after copies)"): it lists each target with its
   operation count and per-target removal, and an operation picker plus target,
   match, line, key, value and section fields add operations through the same
   validated `add_profile_patch` path as the CLI. Patches are also portable
   files (`profile-export-patches` / `profile-import-patches`, above).
7. **Done: declared-dependency satisfaction.** `deps --declared [--profile
   name]` evaluates every enabled mod's package metadata `requires`/`conflicts`
   against the imported library through the same id/name/install-root/metadata
   matcher the solver uses, so an ecosystem id (`fabric-api`, a Forge `modId`,
   a declared package id) finds the imported package even when the manager's
   library id differs. Statuses are `satisfied`, `available` (provider imported
   but not enabled), `platform` (loader/runtime ids the ecosystem supplies:
   minecraft, forge, neoforge, fabricloader, java) and `missing`; a mandatory
   `conflicts` with an enabled provider is `conflicting`. `deps --satisfy`
   enables the imported providers a requirement needs and nothing else — it
   never downloads. Preflight (every adapter) blocks on a missing mandatory
   provider or a declared conflict, and warns on an imported-but-disabled
   provider, naming `deps --satisfy`. The same pass made package metadata part
   of every rule-token haystack, so load-order and dependency rules can name
   ecosystem ids.
8. **Done: copy-vs-external-step collisions.** A copied file and an
   external-tool step that declares it writes the same game path are a
   conflict load order cannot decide: the step runs outside the manager after
   the copies. `collect_cross_kind_collisions` compares the content index's
   physical destinations with the external-target inventory (OpenIV manifests)
   case-insensitively, excluding archive-internal `archive::destination` labels
   and ModLoader virtual paths. It is reported by `conflicts` (text and JSON
   `cross_kind_collisions`), by `conflicts --by-mod`, and as a preflight
   warning naming both provider sets; `explain` now lists the external half even
   when a copied target matched and names the copy-vs-step collision for the
   queried file. The profile's "Conflict pairs" panel also lists
   them with both provider sets, and its load status counts them. A decision for such a file is recorded with the same
   `step-choice`; its valid providers are the copying mods plus the
   step's mod, preflight stops warning once one is recorded (the profile
   panel's "Use N" buttons record it with the provider on hover and a
   "clear" button forgets a recorded choice), and
   `stale_step_choices` reports a decision whose provider no longer
   copies or writes the file. Real GTA IV evidence: Rivers of Blood's
   step writes `pc/data/timecyclemodifiers2.dat`, which
   `responsive_plus_gta_iv` and `simple_enb` also copy; SA has no such
   overlap. Unit test covers the case-insensitive match and the archive-target
   exclusion.

9. **Done: case-insensitive target identity.** The content index keyed
   destinations by their exact spelling, so on Windows two mods writing
   `common/data/visualSettings.dat` and `common/data/visualsettings.dat` were
   two single-provider targets and their conflict was invisible. The index now
   folds the identity to lowercase (the target path is the file the OS will
   write) while keeping the first spelling for display, so conflicts,
   `explain`, per-mod win/loss counts, cross-kind matching and preflight all
   agree. Real GTA IV evidence: simple_enb writes `visualSettings.dat` and
   responsive_plus writes `visualsettings.dat`; conflicts 162 → 163 with the
   merged entry. SA (1) and SR2 (3) counts are unchanged.

10. **Done: runtime/bootstrap collisions.** Bootstrap roots are never copied by a
   run (an ASI loader, proxy DLL or the ModLoader runtime is installed by hand),
   so two enabled mods shipping the same file were only visible as two separate
   "has bootstrap root(s)" warnings. `collect_bootstrap_collisions` walks each
   enabled mod's bootstrap roots to file destinations (case-insensitive),
   reports every target with more than one provider in `conflicts` (text, JSON
   `bootstrap_collisions`, `--by-mod`) and the profile panel, and preflight
   warns that the user must install one provider's layer. The same
   `step-choice` records which provider was installed (validated against the
   mods that ship the file, canonicalized to their spelling); preflight counts
   only undecided files and `stale_step_choices` reports a decision whose mod
   no longer ships it; the profile panel offers the same "Use N" decision
   buttons. `explain <runtime-file>` also names the duplicated
   providers (a bootstrap file is not a content target, so it needs its own
   match list). Real profiles: SA
   reports `modloader.asi` (Mod Loader + Essentials Pack) and
   `vorbisFile.dll`/`vorbisHooked.dll` (Essentials Pack + Silent's ASI Loader);
   GTA IV reports `d3d9.dll` (Simple ENB + two FusionFix versions) and
   `dinput8.dll` (three FusionFix versions); SR2 has none.

## Non-goals

- Reimplementing VFS deployment.
- Auto-sorting without user-visible evidence (every edge keeps its source).
- Game-specific rule catalogs inside the generic solver; adapters translate.
