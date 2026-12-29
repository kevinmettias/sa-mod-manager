# State, profiles, and mod configs

Every install keeps its manager state under `<game-root>/.sa-mod-manager`. The
game root is the instance boundary, so two installs never share state. All
control files are written through `write_text_atomic` (temp file, fsync, atomic
replace), so a crash leaves the old file or the new one, never a truncated one.
Profiles and mod configs record their mod configs and library sources as
absolute paths into the state folder; a stored record reads such a path as the
same place under the state folder it lives in now, so a game folder that was
moved or copied keeps using its own mods.

## State layout

| Path | Contents |
|---|---|
| `profiles/<name>.json` | One profile per file; `default` is created by `init`. |
| `separators/<name>.json` | Load-order group dividers for that profile. |
| `active-profile` | Marker holding the active profile's name. |
| `mods/<id>/mod.json` | Mod config (see below). |
| `mod_meta.json` | Owner presentation overrides and annotations (title, author, summary, description, thumbnail, categories, color, note), keyed by mod id. |
| `display_meta.json` | Cached provider/local presentation metadata (hosted name, author, version, summary, description, page URL, thumbnail record, fingerprint), keyed by mod id. Not mod identity. |
| `cache/map/*.shapes` | Maps that a package draws from the game's files, kept until those files change; made again when they are gone. `calibration.toml` beside them is the user's own. |
| `cache/answers/*.answer` | What the packages' codecs read out of the game's files: roads, places, icons, the map's picture. Each is kept until its codec changes or a file or folder that the codec looked at, and made again when it is gone. |
| `cache/thumbnails/` | Normalized PNG thumbnails referenced by `display_meta.json`; cache-only, never part of state backups. |
| `library/<id>/source/` | Extracted/copied mod files the profile materializes. |
| `library/<id>/import.json` | Import manifest: archive/tree hashes, file count, bytes. |
| `journals/*.journal` | Transaction journals for installs and runs. |
| `backups/<txid>/` | Per-transaction backups of overwritten game files. |
| `backup-store/` | Content-addressed (SHA-256, hardlinked) backup store. |
| `pending-runs/` | Records for materialized runs awaiting cleanup. |
| `run.lock`, `install.lock` | Exclusivity for ephemeral runs and permanent installs. |
| `staging/`, `tmp/` | Extraction and scratch space. |
| `provenance/` | Append-only `runs.jsonl`, `saves.jsonl`, `fetch.jsonl`, `fixes.jsonl`. |
| `save-backups/<id>/` | Timestamped save snapshots (unless configured elsewhere). |
| `save-sets/<name>/` | Independent save sets: revisions with per-root file manifests. |
| `save-sets/objects/` | Shared content-addressed save file store (SHA-256); unreferenced objects go to trash. |
| `sessions/<id>.json` | Managed save-session journal; `sessions/<id>/pre/` holds pre-session snapshots. |
| `save.lock` | Exclusive lock for managed save sessions. |
| `local-packages/<id>/` | Manifests for adopted in-place folders (no copies). |
| `downloads/` | `.part` files and verified results from explicit `fetch`, one folder per dependency (`downloads/dependencies/<id>/`); update archives go to `downloads/updates/<id>/`. |
| `library/<id>/versions/` | Captured rollback versions (`index.json` plus one directory per version, keyed `<release>-<tree-hash8>-<timestamp>-<n>`). |
| `update/cache/` | The last update check per mod. |
| `update/index.json` | One-file summary of the last complete check (fast path for badge loads; the per-mod cache files remain authoritative). |
| `update/page-cache/` | Conditional-GET state (ETag/Last-Modified and the scanned version) for page sources. |
| `update/plans/`, `update/batches/` | Reviewable update plans and applied batch records. |
| `update/snapshots/` | Profile bundles captured before an update batch (`<batch-id>.json`). |
| `deployments/<profile>/` | Environment game root and its manifest. Builds are isolated by default (`write_isolated` true: block clones/copies, no hardlinks); `--hardlink` opts into shared storage and sets `write_isolated` false. A game whose package deploys by linking shares its mod files with the library unless `--copy` is given. |
| `game/version.json` | The canonical detected game version/build record. |
| `badge-cache/<profile>.json` | Overwrite/compat badges cached against a revision of the profile file, member `mod.json` files, ModLoader priority overrides and `game/version.json`. |
| `trash/<batch>/` | Restorable batches (`manifest.json` + moved/copied items). |
| `cache/hashes.json` | Size+mtime keyed SHA-256 cache; flushed on root switch. |
| `exports/`, `oiv/` | Default destinations for `.wrap`, profile bundles and OpenIV scaffolds. |
| `telemetry/`, `logs/` | Summaries and the process log. |

## Profile JSON

```json
{
  "version": 1,
  "name": "save-july-2026",
  "variant": "eflc",
  "launch_executable": "PlayGTAIV.exe",
  "launch_args": ["-nointro"],
  "launch_env": {"VAR": "value"},
  "mods": [
    {
      "id": "rosa_evolved_june",
      "enabled": true,
      "load_order": 90,
      "config": "F:/.../.sa-mod-manager/mods/rosa_evolved_june/mod.json",
      "root_overrides": {"files": {"enabled": true, "target": "modloader/RoSA"}}
    }
  ]
}
```

Unknown top-level fields are preserved verbatim in `extra` across edits. The
manager uses these keys:

| Key | Meaning |
|---|---|
| `skip_files` | `["pattern", ...]`; matching files are not materialized (`*`/`?`; a bare name matches the file name; a pattern with a slash matches the trailing folders and name of where the file lands, so `data/handling.cfg` holds it back from any root that places it in a `data/` folder). |
| `ignore_files` | `["pattern", ...]`; ModLoader `IgnoreFiles` entries for this profile. |
| `winners` | `{"<game-relative destination>": "<mod-id>"}`; only that mod copies the destination. A pattern may be a bare file name. Runtime, `conflicts`, `explain`, `plan-run`, preflight and `doctor` all use the same matcher. |
| `save_policy` | `{ "mode": "off\|snapshot\|prompt", "save_root": ..., "backup_dir": ..., "retention": N }`; falls back to settings, then the built-in default. A shared profile bundle carries the mode and retention but not `save_root` or `backup_dir`: they name folders on the exporter's machine. |
| `root_overrides` | `{"<install-root source>": {"enabled": bool?, "target": "..."?}}`; per-profile overrides of one of a mod's install roots. `adopt --merge --apply` writes one for a matched live `modloader/<folder>` whose mod roots target elsewhere, so the profile models that folder as an identity root without changing the mod config; `doctor` treats such an override as ownership of the folder. |
| `patches` | `{"<game-relative target>": [line operations]}` applied after every mod copy of a run. Operations: `{"op":"replace-line","match":"substr","line":"..."}`, `remove-line` (`match`), `insert-after` (`match`, `line`), `append-line` (`line`), `replace-bytes` (`match` and `with` of the same length in hex, `??` for any or the same byte; `at`, the place in hex, is tried first, and otherwise the bytes must stand in one place only). Each applies to every matching line; an unmatched match is journaled (`patch_unmatched`) and reported, not fatal. Encoding is preserved (UTF-16 stays UTF-16) and the write is journaled like a copy, so `cleanup-run` restores the pre-run bytes. Targets may not be absolute or contain `..`. Managed with `profile-patch`, `profile-patches`, `profile-unpatch`. |
| `deployment` | `native` (default), `environment` or `vfs`; how Play launches this profile. `native` is the journaled run into the game root; `environment` uses the profile's copy-on-write root under `deployments/`; `vfs` mounts the overlay plan through the optional USVFS provider and launches through it. Aliases `isolated`/`cow` are accepted for the environment and `usvfs`/`virtual` for VFS. A VFS launch whose provider lacks write isolation requires explicit consent (`--allow-existing-writes`, or the UI checkbox). |
| `online_policy` | `single-player`, `online` or absent (unspecified). A single-player managed launch requires the adapter's verified offline arguments; an online launch with enabled mods requires `online_risk_acknowledged` and is applied to native, environment and VFS launches. |
| `online_risk_acknowledged` | `true` after the owner explicitly accepts running this profile's mods online (`profile-online <profile> online --acknowledge` or the profile panel checkbox). |
| `display_name` | Human title shown in the profile picker and headings instead of the profile id. Purely presentational; the id, environment, save sets and ModLoader section keys do not change. Managed with `profile-display`. |
| `description` | One-line explanation of what the profile is for, shown in the picker tooltip. |
| `step_choices` | `{"<archive>::<destination>": "<mod-id>"}`; which mod's external-tool package the user applies for a game file several enabled mods' `.oiv` packages declare they write. Advisory only (the manager never applies external steps): `conflicts` and preflight count targets without a choice as undecided, and the choice is shown in the text/JSON reports and the mod-details Steps tab. Managed with `step-choice` / `step-unchoice`; clearing the last choice removes the key entirely. |

`separators/<profile>.json` holds a profile's load-order group dividers (UI/list
organization); they are separate from the profile file.

A `winners` entry naming a mod that is missing, disabled, or provides none of
the files it matches is rejected when written and blocks preflight, because no
mod would then copy the destination.

Precedence for a profile's launch target: explicit `--variant` / `--launcher` >
the profile's fields > the settings file > the install's default.

## Mod config JSON

```json
{
  "version": 1,
  "id": "rosa_evolved_june",
  "package": "E:/Downloads/RoSA.zip",
  "source_root": "F:/.../.sa-mod-manager/library/rosa_evolved_june/source",
  "enabled": true,
  "shape": "modloader-folder",
  "review": "approved",
  "requires": ["pedfuncs"],
  "conflicts": ["storyline"],
  "install_roots": [
    {
      "source": "files",
      "target": "modloader/RoSA Project Evolved",
      "kind": "modloader",
      "enabled": true,
      "optional": false
    }
  ],
  "package_metadata": [],
  "manual_payloads": [
    {
      "path": "update/Ash_HiRes_Misc/Ash_HiRes_Misc_IV.img",
      "tool": "OpenIV",
      "reason": "game archive content must be inserted with OpenIV; the manager does not edit archives",
      "readme_evidence": "Readme.txt line 4: Ash_HiRes_Misc_IV.img => high-resolution map and radar"
    }
  ],
  "generated_roots": [
    {
      "source": "files",
      "target": "modloader/RoSA Project Evolved",
      "kind": "modloader"
    }
  ]
}
```

- `package_metadata` records dependency/ordering metadata declared by the
  package itself in a well-known format: `fabric.mod.json`,
  `META-INF/mods.toml`, `META-INF/neoforge.mods.toml`, a Bethesda plugin
  header (`.esp`/`.esm`/`.esl`, `TES4` record), or a Minecraft `pack.mcmeta`
  (format `minecraft-pack`, pack format as version, description as name) or a
  Fluffy Manager `modinfo.ini` (format `fluffy-modinfo`, name/version and the
  optional `screenshot` file name). Each entry carries format,
  id, name, version, screenshot (when declared) and dependencies tagged
  `requires`, `conflicts`, `suggests`, `before` or `after`. A Bethesda plugin's `MAST` master files are
  `after` declarations (the master loads first). Forge/NeoForge/Bethesda
  ordering declarations feed the load-order solver as `mod-metadata` edges;
  everything is surfaced by `analyze`, `mod info` and `report state`.
- `manual_payloads` lists files the manager must not copy: archive-bound
  assets, binary patches and other artifacts applied by an external tool
  (`OpenIV`, a compatible patcher). It is regenerated on import, and entries
  covered by an accepted install root are filtered out. `analyze`, `mod info`
  and preflight surface them as manual steps. `readme_evidence` (optional) is
  the readme line that names the file or its folder, so a step carries the
  author's own description of what the payload is or which variant to pick.
  `choice_group` (optional) marks sibling installer files that are
  alternatives — one `.oiv` per version — so the step list shows one decision
  ("apply one") instead of two files that look jointly required; sequential
  parts (`PART ONE`/`PART TWO`) are never grouped.
- `report state` records each profile mod's manual step count, detected option
  groups and readme load-after constraints, and the profile-level patch
  targets/operations, in both its JSON and Markdown forms.
- `generated_roots` is the manager's snapshot of what the last import planned.
  On re-import a root whose `target`/`kind` still matches this snapshot is
  planner-owned and may be corrected (the change is reported as “refreshed by
  the planner”); a root that differs — or a file that predates the snapshot —
  is treated as a hand edit and kept. `import --refresh-roots` is the explicit
  opt-in for adopting corrected routing in either case. `enabled` and
  `optional` are always user-owned.
- `generated_notes` records the analysis notes the last import produced
  (context hints, risks, readme insights). On re-import, a note that still
  matches this snapshot is replaced by the fresh analysis (stale detections do
  not linger) while a note the snapshot does not contain — a hand edit — is
  kept; `import --refresh-roots` adopts the fresh set outright. A config
  written before this snapshot existed keeps the older union behavior, so
  re-import once with `--refresh-roots` to clean up legacy notes.
- `readme_order` records load-order constraints the package's readme states
  (`kind: "after"`, the named `target`, and the `evidence` line). The load-order
  solver consumes them as `readme` edges; a target no enabled mod matches is
  reported as `missing-mod`.
- `readme_conflicts` records incompatibilities the package's own readme states
  (`text` is the author's line, `evidence` names its file and line). Preflight
  warns when another enabled mod's name or id tokens appear in one of these
  lines, carrying the author's text as evidence; the statement itself is never
  treated as a hard block.
- `available_options` lists detected option groups a profile may include
  (`--include` or the profile option list): quality tiers, variants and
  distribution modes. `generated_options` records the last analysis snapshot:
  a re-import replaces options that still match it (dropping stale values) and
  keeps hand-added ones; `import --refresh-roots` is the explicit opt-in for
  adopting the fresh detection outright. `mod info` prints the options and
  recorded `notes`, and `plan-run` lists which mods offer choices.
- `release_version`, `version_scheme`, `update_source`, `update_policy` and
  `game_compatibility` are the release-tracking metadata; see
  [updates-and-environments.md](updates-and-environments.md). They are
  user-owned and preserved across re-imports. A source is inert until
  `update_source.confirmed` is true.
- `shape` is a `PackageShape` id; `direct-game-tree`, `img-pack` and
  `installer-payload` also require `review: "approved"` before a run.
- `requires` / `conflicts` are matched against enabled mod ids and the dependency
  catalog, and block preflight when unsatisfied.
- `kind` selects the target semantics: `modloader`, `cleo`, `cleo_text`,
  `cleo_plugins`, `cleo_modules`, `cleo_saves`, `asi`, `plugin`, `bootstrap`,
  `runtime`, `direct`, `direct_managed`. A root whose target is not inside a
  `modloader/` tree is recorded `direct_managed` even when the payload was
  detected as ModLoader content, so a game-tree copy on a game without
  ModLoader (GTA IV/V, Saints Row) never claims that runtime. Adopted in-place
  folders use the ordinary kind and point `source_root` at the live folder,
  with their manifest under `local-packages/`.
- Readers accept missing optional fields and default them; a `version` newer
  than the manager supports is refused rather than guessed at.

## Import manifest (`library/<id>/import.json`)

`version`, `id`, `package`, `imported_unix`, `entry_count`, `operation_count`,
`archive_sha256` (absent for folder imports), `source_tree_sha256`,
`file_count`, `total_bytes`. `doctor` and preflight compare the library against
this manifest; `--verify` re-hashes every file.

## Journals

A journal is a line-oriented record written and fsynced before the destructive
action it describes. Prefixes the readers understand:

| Line | Meaning |
|---|---|
| `txid=`, `profile=`, `mode=`, `profile_manifest_hash=` | Header fields. |
| `backup=<relative>\|<backup>\|<hash>` | Original copied to `backups/` before overwrite. |
| `new=<relative>` | File did not exist before the transaction. |
| `copy=<source>\|<dest>\|<hash>` | Materialized copy. |
| `skip_file=<relative>` | Held back by a `skip_files` pattern. |
| `skip_winner=<relative>\|<mod>` | Suppressed by a `winners` override. |
| `patch_applied=<target>\|<edits>` | A profile line patch wrote the target after copying. |
| `patch_unmatched=<target>\|<match>` | A patch operation matched no line; reported, not fatal. |
| `patch_missing=<target>` | The patch target was absent after copying; reported, skipped. |
| `blocked_bootstrap=<relative>\|<dest>` | A runtime-layer file (loader/proxy DLL or game exe) was refused by a copy. |
| `blocked_save=<relative>\|<dest>` | Game save/profile data was refused by a copy. |
| `blocked_state=<relative>\|<dest>` | A file that would land in the manager's own `.sa-mod-manager` folder was refused by a copy. |
| `blocked_review=<id>\|<shape>` | Skipped because the package still needs review. |
| `preflight_override=<reason>` | A `--force` run recorded its overridden blocker. |
| `rolled_back=<unix>` | Appended once the rollback has restored the folder; a later rollback of this journal does nothing. |

Rollback restores `backup=` originals, removes `new=` files and leaves skip
lines alone. A journal rolls back once: its records would still match a later
run that deployed the same files, so cleaning it up again would undo that run. `cleanup-run` reverses a materialized run in reverse order;
`--keep-ini` leaves `modloader.ini` as-is. A file whose bytes changed since the
run deployed it (a mod or overlay saving its settings during play) is copied
to a `run-changes` trash batch before it is restored or removed, so cleanup
never refuses over it and `trash restore` brings it back. `rollback` of a
permanent install still refuses such a file: an install or edit since owns it.
