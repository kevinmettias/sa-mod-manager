# Updates, rollback, compatibility, and isolated environments

This page covers the release-tracking layer (update sources, checks, plans,
rollback and version history), game-version compatibility, the MO2-style
overwrite badges, and the profile-specific environment that runs a profile away
from the Steam install (isolated by default: large assets are block-cloned where
supported and copied otherwise, never hardlinked; `--hardlink` opts into shared
storage).

Every feature below is exposed through both the CLI and the desktop UI. The CLI
is the authority; the UI calls the same code paths.

## Update metadata in `mod.json`

| Key | Meaning |
|---|---|
| `release_version` | The mod's own release version. Never reuse the schema `version` guard. |
| `version_scheme` | `numeric`, `semver`, `calver`, `build-id`, `manual` or `unknown`. Inferred when absent. |
| `update_source` | Where release information comes from (see below). |
| `update_policy` | `{ "mode": "auto\|notify\|pinned\|manual", "include_dependencies": bool, "allow_prerelease": bool }`. `pinned`/`ignored` skips checks. |
| `game_compatibility` | `{ "supported": [...], "unsupported": [...], "mode": "warn\|block", "origin": ..., "confidence": ..., "evidence": ..., "confirmed": bool }`. |

All of these are user-owned keys: re-importing a package preserves them.

### Update source shapes

```json
// Nexus
{"kind":"nexus","page_url":"https://www.nexusmods.com/gtasanandreas/mods/233008",
 "nexus_game":"gtasanandreas","nexus_mod_id":233008,"confirmed":true}

// GitHub (optionally a tag/asset pattern)
{"kind":"github","page_url":"https://github.com/owner/repo",
 "github_owner":"owner","github_repo":"repo","tag_pattern":"android",
 "asset_pattern":".zip","confirmed":true}

// A mod page scanned for its version (a literal marker is strongly recommended)
{"kind":"page","page_url":"https://example.invalid/mod","version_pattern":"Version:","confirmed":true}

// A version the user enters by hand
{"kind":"manual","manual_latest_version":"1.3","confirmed":true}
```

A source is never queried until `confirmed` is true. Detection writes candidates
unconfirmed so the owner reviews them first.

Each check caches a result per mod and rewrites `update/index.json`, a one-file
summary of the last complete check. Badge loads read the index first; the
per-mod files remain authoritative and are the fallback if the index is missing
or malformed.

## Commands

```powershell
# Find Nexus/GitHub hints in readmes, then confirm the ones you trust
sa-mod-manager update detect --all
sa-mod-manager update detect 233008-prop-vehicles-project-gtasa_manual --write
sa-mod-manager update confirm 233008-prop-vehicles-project-gtasa_manual

# Point a mod at a source yourself
sa-mod-manager update source mixsets --kind github --github LINK/2012/ModLoader --tag v0.3
sa-mod-manager mod version mixsets --set 0.3.7 --scheme semver

# Check, review and apply
sa-mod-manager update check
sa-mod-manager update plan --all
sa-mod-manager update plan --all --exclude <mod-id>   # leave one out of the plan
sa-mod-manager update apply <plan-id> --yes
sa-mod-manager update all --yes          # check, plan and apply every available update
sa-mod-manager update all --yes --stop-on-error   # stop at the first failed mod
sa-mod-manager update rollback-batch <batch-id> --yes

# Per-mod rollback and retention
sa-mod-manager mod versions mixsets
sa-mod-manager mod rollback mixsets --to <version-key> --yes
sa-mod-manager update gc --keep 3
```

### Providers

`update providers [--json]` lists the provider kinds and their declared
capabilities (direct download, credential, conditional GET). An unknown source
kind is skipped with a reason instead of being guessed at.

- **manual** — compare against `manual_latest_version`.
- **GitHub** — `/releases/latest`, or the release list filtered by
  `tag_pattern`; prereleases are excluded unless `update_policy.allow_prerelease`
  is true. `asset_pattern` chooses the download asset (a zip/7z/rar is preferred
  otherwise).
- **Nexus** — API v1. The key is read from Windows Credential Manager
  (`sa-mod-manager:nexus-api-key`), then from `SA_MOD_MANAGER_NEXUS_API_KEY`.
  A Premium account yields a direct download link; a free account reports the
  update and opens the page for a manual import. When `nexus_game` is absent,
  the adapter's Nexus domain is used (`gtasanandreas`, `gta4`, `gta5`, ...).
  Rate limits are honored: a 429 is retried up to 3 times using `Retry-After`
  (then `X-RL-Reset`, then 1/2/4s backoff, capped at 30s), and a response that
  exhausts `X-RL-Remaining` throttles the next request or reports how long to
  wait rather than looping.
  Manage the key with `update auth status|set|clear`; `set` reads the key from
  stdin and never echoes or logs it.
- **page** — HTTPS GET with ETag/Last-Modified conditional requests and a 4 MiB
  cap. A 429 uses the same bounded retry/backoff as the Nexus provider. With `version_pattern`, the first version token after the literal marker
  wins; without one, the first `version` label is used and confidence is marked
  low. SVG `version="1.1"` drawing attributes are ignored. When no version is
  found the check reports an error instead of guessing.

### Check scope and schedule

The user config (`config-init` writes it) controls what an update check queries
and whether the manager checks automatically:

```json
{
  "update_check_scope": "library",
  "update_check_on_start": false,
  "update_check_interval_minutes": 0,
  "update_stop_on_error": false
}
```

- `update_check_scope`: `library` (default) checks every imported mod;
  `profile` checks only the selected profile's members.
- `update_check_on_start`: run one check when the manager starts (default off).
- `update_check_interval_minutes`: minutes between automatic checks; `0`
  (default) means on-demand only. Capped at one week.
- `update_stop_on_error`: `update all`/`update apply` stop at the first failed
  mod and mark the remaining included mods `skipped-after-error` (default off:
  every included mod is attempted). `--stop-on-error`/`--continue-on-error`
  override it per run, and the batch note records how many were skipped.
- `config show` reports the resolved values. The Health tab edits scope,
  on-start, interval and stop-on-error, writing them to the user config
  (preserving keys this build does not model); schedule and scope changes apply
  on the next manager start. The same tab stores or clears the Nexus API key in
  Windows Credential Manager; the key is never displayed.

### Version comparison

### Download progress

`update all` and `update apply` report progress through a callback: the stage
(`downloading <mod>`, `applying <mod>`, `finished`), bytes received/total and the
completed item count. Downloads also retry a rate-limited (429) response with
the same bounded backoff before failing. The UI shows it in the status bar with a percentage bar;
text-mode CLI output prints a line per stage and per 10% of a download, while
`--json` keeps stdout clean. Byte updates are throttled to 256 KiB.

`version_scheme` selects numeric, semver, calver or build-id comparison. A mod
without `release_version` reports `needs-version`; versions the comparator
cannot order report `unknown`. Neither is treated as an update.

### Detection heuristics

`update detect` scans readme-like files (bounded to 40 files, 128 KiB each) and
analysis notes for HTTPS links:

- Nexus mod links become a Nexus candidate. When the archive id embeds a
  plausible Nexus id (for example `...-233008-...`), a candidate is also
  proposed from it; years and timestamps are rejected.
- GitHub links become a candidate only when the owner/repo name resembles the
  mod's own id/name (so links to bundled libraries such as TinyMPL or OpenAL
  Soft are ignored), and credited/dependency lines are skipped.
- Candidates are written with `--write` and remain inert until `update confirm`.

## Update plans, version history, and rollback

`update plan` reads the last check cache only — it does not download. Each
planned item records the from/to version, provider, page URL, source
confidence, known download size, and the mod's compatibility with the installed
game version. Plan notes summarize the total provider download footprint,
updates without a known size (manual download or local archive), and any mods
explicitly incompatible with the installed game. A single-mod
plan includes its out-of-date dependencies (unless `--no-dependencies`);
dependencies are applied before dependents, and a failed dependency skips its
dependent. Every item can be toggled in the UI review modal or left out with
`--exclude <id>`; the chosen `include` flags are written back to the plan file,
which applying re-reads.

Applying a plan:

0. Writes the profile and its mod configs as a bundle snapshot to
   `update/snapshots/<batch-id>.json`, so the whole pre-update profile state is
   restorable in addition to the per-mod history.
1. Snapshots the current library source and config into
   `library/<id>/versions/index.json` (small files copied, large assets
   hardlinked because imports replace the tree atomically). Each capture key
   names the release and source tree, e.g. `1.2.0-a1b2c3d4-<timestamp>-<n>`, so
   history is readable and two different trees never share a key.
2. Uses a local archive (`--archive id=path`) or the provider download recorded
   by the check. Downloads are HTTPS-only, bounded, streamed to `.part`, hash
   verified when the provider published a SHA-256, then atomically renamed.
3. Re-imports under the existing mod id (`--as-id`) so a renamed release does
   not create a duplicate mod. Options, roots, review state and hand edits are
   preserved.
4. Records `update/batches/<id>.json` with the profile revision it started
   from, each mod's result and captured key, and then redeploys the active
   profile's environment if one is built, recording the rebuilt environment
   root on the batch. The
   redeploy verifies the environment against its manifest first: if it does not
   match (unmanaged drift), it is **not** rebuilt and the report lists the
   drifted paths, rather than silently discarding them.

Each captured version records a digest of the snapshot it wrote (from the
per-file hashes, using the same canonical tree hash as imports). Rollback
rehashes the materialized snapshot before replacing the live source; a damaged
snapshot is refused with the live source untouched.

`mod rollback` restores one captured version and captures the current one first,
so a rollback is itself reversible. `update rollback-batch` restores every mod in
a batch and the pre-update profile bundle (membership, order, options and hand
edits); both behave like apply for environment redeploy, refusing over drift.
A batch whose plan included dependencies skips a dependent when its dependency
failed or needed a manual download (`skipped-dependency-failed`).

A batch rollback is itself journaled: it records `rollback-running` before the
first restore and rewrites the batch after each item, so an interrupted
rollback resumes with the items still marked `applied` instead of repeating or
losing progress. Running it again on a completed `rolled-back` batch is a
no-op. Apply and rollback both hold the manager's run lock, so they refuse
while a deployment, import or another update holds it rather than writing
library sources a live run is reading.

`update gc --keep N` keeps the newest N captured versions per mod and prunes
older update plans/batches into the manager trash. Downloaded update archives
older than 90 days are also pruned; they remain re-fetchable from the plan’s
bound URL and hash. Version pruning reconciles
the index first (an entry whose directory vanished during an interrupted prune
is dropped) and writes the index after each removal, so history never lists a
rollback target that cannot be restored. It also trashes snapshot directories
with no index entry (an interrupted capture) once their newest file is a day
old, leaving fresh ones for a live writer.

## Game-version compatibility

`.sa-mod-manager/game/version.json` persists the canonical record
(`adapter`, `variant`, display name, version key, build, Steam `LastUpdated`
timestamp, exe hash, detection time). A change in any of these — including a
Steam revalidation that changes `LastUpdated` without changing the build id —
counts as a game update. A later detection that disagrees raises a "game updated — verify mods"
warning and immediately re-evaluates **every imported mod** against the new
record: the UI does this on startup and refreshes its compatibility badges with
a status notice, and `game version --refresh` reports how many mods were
re-evaluated and how many are explicitly incompatible (`--json` adds
`compatibility_rechecked` and `explicitly_incompatible`). Each mod's
`game_compatibility` is evaluated against that record:

- explicit supported/unsupported ranges, or
- a per-mod/per-profile override, or
- unknown (neutral — neither compatible nor incompatible).

A conflict warns by default; only an explicit, confirmed incompatibility with
`"mode": "block"` blocks a run. Findings appear in `doctor` and preflight and in
the UI's `⚠` badge.

Readme prose fills a mod's `game_compatibility` when no explicit value exists:
phrases such as "requires GTA San Andreas 1.0 US" become supported ranges and
"not compatible with the Steam version" becomes an unsupported range. Clauses
are split before matching, the result is marked `origin: "readme"`,
`confirmed: false`, `mode: "warn"` and confidence 0.5, and an import refreshes a
stale readme guess without touching an explicit or confirmed value. Typical
lines mentioning .NET, DirectX, Windows, or another GTA game are ignored.

```powershell
sa-mod-manager mod compat <id> --detect
sa-mod-manager mod compat --all --detect
sa-mod-manager mod compat <id> --clear
```

`--clear` removes the metadata entirely (explicit or heuristic).

## Conflict / overwrite badges

Badges are computed from the effective conflict report for the selected profile,
with `winners` overrides and ModLoader priority applied:

| Glyph | Meaning |
|---|---|
| `⬆` | Overrides files from other enabled mods |
| `⬇` | Some of its files are overridden by higher-priority mods |
| `⇅` | Both directions |
| `⚠` | Explicitly incompatible with the installed game |
| `↻` | The mod itself has an update |
| `⇢` | One of its dependencies has an update |

The per-mod details window explains full vs partial coverage and the
conflicting targets; `overwrites [profile] --json` emits the same data.

Badges are derived from the effective conflict report and the recorded game
version, and cached in `.sa-mod-manager/badge-cache/<profile>.json` against a
revision that covers the profile file, every member `mod.json`, the profile's
ModLoader priority overrides and `game/version.json`. The mod list loads them
with the profile state (no "Analyze content" click); a changed revision
recomputes and replaces the cache, and the full file index remains an explicit
scan.

## Environments (isolated by default)

The default Steam folder is never modified by a profile launch when you use an
environment:

```powershell
sa-mod-manager environment build vanilla-fixes
sa-mod-manager environment status vanilla-fixes
sa-mod-manager environment verify vanilla-fixes
sa-mod-manager environment launch vanilla-fixes
sa-mod-manager environment rebuild vanilla-fixes
sa-mod-manager environment delete vanilla-fixes --yes
```

- An environment lives under `.sa-mod-manager/deployments/<profile>/root` with a
  manifest recording every base file (linked or copied, size, mtime, link count)
  and every overlay file (SHA-256, owning mod).
- The game folder is the environment's vanilla base, so a build or rebuild is
  refused while a run is still applied or a permanent install was interrupted:
  their files would become part of every launch from the environment. A
  refused rebuild leaves the current environment in place, and so does one
  that fails or is stopped part way: a rebuild stages the new environment
  beside the current one and moves the current one to the trash only once the
  new one is complete.
- A build or rebuild runs the profile's preflight first, as `prepare-run`
  does: a mod awaiting review, a library that lost files since its import, an
  unmet requirement or a declared conflict refuses the build. `--force`
  overrides the blockers, as `prepare-run --force` does, and logs each one.
- A build does not copy the game. Its large read-only assets (archives,
  models, textures, audio) are block-cloned where the volume supports it
  (independent extents, near-zero space) and hardlinked to the install where it
  does not (NTFS): they stay in the game folder, and the environment holds only
  links, the profile's files and real copies of everything the game or a tool
  may write (executables, loaders, configs, data tables, scripts, logs). A game
  does not write its own archives, so its writes land in copies and never reach
  the install. Copying every base file filled the disk: a 24 GB copy of GTA IV
  per profile. A mod's large assets are linked the same way to its copy in the
  manager's library (patches replace a file rather than write into it, so an
  edit never reaches the library). `--copy` makes a full, fully independent copy; `--hardlink`
  links large assets even where cloning works; `--hash-links` records hashes
  of linked files so verification can detect a write through a link.
  `environment status` reports `write_isolated` (false while any file is
  linked) and the UI shows the same.
- The profile's files are materialized as an overlay in that root, and the
  profile's ModLoader settings are written into the environment's own
  `modloader.ini`.
- `verify` checks every base link and overlay hash, reports the manifest's
  `recipe_sha256` and game version, and with `--recipe <digest>` fails unless
  the environment's recipe matches that expected digest (bare hex or
  `sha256:` spelling). Copied base files carry a
  SHA-256, so an in-place edit is caught even if its size and mtime are
  preserved; hardlinked files are checked by size, mtime and link count, or by
  a recorded hash when the environment was built with `--hash-links` (which
  reads them at build time so an in-place write through the link is caught).
  Files under the environment root that the manifest
  does not know about are listed as `unexpected:` — games legitimately create
  files there, so they are reported rather than failing verification, but an
  injected DLL/ASI can no longer disappear from the report. Logs, crash dumps
  and `.ini` settings (ReShade's preset, `enbseries.ini`, a plugin's own ini)
  are rewritten by a normal session, so their bytes are not checked; a loader
  proxy's ini such as `dinput8.ini` still is. `launch` verifies
  first and refuses a tampered tree rather than starting it. `rebuild` keeps the
  previous environment in the manager trash; `delete` moves it there too, so
  both are restorable with `trash restore`.
- Environment launches are vaulted by default: a profile's bound save set wins,
  otherwise `vault-<profile>` is created from the live saves once and bound.
  `--save-set`, `--new-save-set` (with `--from-live`, `--from-empty` or
  `--from-set`), `--save-root` and `--shared` control the choice; see
  [save-sets.md](save-sets.md).
- The manifest records the profile's hash (`enabled mods`, load order, configs,
  imported tree hashes) and its inputs revision (everything else a run reads:
  skips, winners, root overrides, patches, each mod's config, the ModLoader
  priorities, and the files of a mod used where it lies: a dev link or an
  adopted folder) at build time. If what the profile deploys changes afterwards
  the environment is reported `stale`. Play and `launch-active` build an
  environment that was never built and rebuild a stale one before launching;
  `environment launch` refuses until it is built or rebuilt. Launch settings
  (arguments, environment variables, variant, launcher, the bound save set,
  save and online policy) and the profile's display name and description
  deploy nothing, so changing one leaves the environment current. That
  includes the first vaulted launch binding `vault-<profile>`. A manifest
  written by an older build has no hash and is rebuilt once. One whose
  revision still covered the launch settings counts while the profile is
  unchanged; its next launch records the current form in the manifest (no
  rebuild: the revision is not part of the recipe digest).
- The manifest also records a `recipe_sha256`: a stable digest of the profile
  hash, the base file layout (path and size), and every overlay file's content
  hash and owning mod. It ignores build mode (hardlink/copy/clone), timestamps
  and machine paths, so two builds of the same game version and mod set can be
  compared across modes and machines. `environment build` and `status` print it.
- An interrupted build is recoverable: a manifest written for a staging root
  that was never renamed into place is discarded and the build retries, and
  a staging folder is removed once the process its name records has exited,
  or once it is older than an hour. The staging name includes the process id,
  so a concurrent build never shares one. A build that fails
  part-way (disk full, unreadable source) removes its own partial staging tree
  immediately instead of waiting for the stale-folder sweep. Before copying,
  the build checks free space on the destination volume (full base size when it
  will copy, a small reserve when block cloning is actually supported) and
  refuses up front with a `--hardlink` hint rather than failing half-way.
- The manifest records the installed game-version record the environment was
  built against. If that record later changes (a game update), `environment
  status` reports `game_version_changed` and marks the environment `stale`, and
  Play rebuilds it in environment mode. The version is also part of the recipe
  digest.
- In the UI, the Play tab's **Environment** section builds, verifies, launches
  and deletes an isolated environment for the selected profile; it reports
  whether the built environment is a full write barrier, shows its recipe
  digest and game version, and reports live file progress while a large copy or
  clone runs in the background.
- The per-profile mode is stored as `deployment` in the profile's extra fields
  (`native`, `environment` or `vfs`). `environment mode <profile>
  [native|environment|vfs]` shows or sets it; Play follows it, building the
  environment first when it is missing and routing `vfs` to the provider launch.
  The mode is parsed through one `DeploymentMode` type, so the three engines
  share profile and launch code.

Native runs through the existing journaled run path remain available. A virtual
filesystem engine is planned as an optional, separately licensed provider; the
core does not link or bundle it.

## Optional VFS provider

A virtual-filesystem engine is planned as an optional provider built on USVFS
(Mod Organizer 2). It lives in a separate repository, `samm-vfs-usvfs`, and is
GPL-3.0-or-later because it incorporates USVFS. The manager core never links,
bundles, or redistributes it; it loads the provider at runtime through the C ABI
in `include/samm_vfs_usvfs.h` and falls back to native/COW when it is absent.

```powershell
sa-mod-manager vfs status [--json]
```

The provider is resolved from `SA_MOD_MANAGER_VFS_PROVIDER` or, by default,
`%APPDATA%\sa-mod-manager\providers\samm-vfs-usvfs.dll`. `vfs plan [profile]`
shows the ordered directory mounts a provider would receive (the mods' enabled
install roots, load order and root overrides) plus any file-level overlays,
without mounting or launching anything. It mounts what a copy run would place:
a bootstrap root is never mounted, and a folder holding a file a run leaves out
(a loader proxy DLL, save data, a `skip_files` match, a copy another mod's
`winners` claim takes) is overlaid file by file instead of whole. A package's
deployment strategy counts as it does in a run: a file it skips is not mounted
and is named in the notes, and a file it puts into an archive is listed under
that archive (`archives` in the JSON). `vfs launch` then mounts an edited copy of
the archive, kept under `.sa-mod-manager/tmp/vfs-archives` and made again only
when the archive, the mods' files or the package change; the first launch after
such a change takes as long as copying the archive. `vfs probe` performs an end-to-end
check against a disposable directory: it mounts virtual files and launches both
a 64-bit and a 32-bit hooked `cmd.exe` to read them, then checks that a new file
was redirected to the overwrite directory. The 32-bit check requires the x86
USVFS DLL and proxy beside the provider; GTA SA, IV and SR2 are 32-bit. It does
not start the game. `vfs launch <profile>` first runs the profile's preflight,
as `prepare-run` and an environment build do (`--force` overrides its
blockers), and stops when the package refuses the deployment plan or its strategy
fails, then mounts
the profile's overlay plan, stages file-level overlays, mounts a per-profile
overwrite directory at the root with create-target, launches the profile
executable through the provider and waits for it; a bound save set runs inside a
managed save session. Like environment launches, a VFS launch is vaulted by
default: a bound save set wins, otherwise the first-use vault is created from
the live saves once and bound (no save root resolved means an unmanaged launch).
`--save-set <set>` selects a set for this launch only and `--shared` launches
with the live saves unmanaged; the UI's **Saves** picker on the Play tab applies
the same choice to environment and VFS launches. A VFS first use from the UI
shows the same inherit/empty dialog as an environment launch; the CLI
`vfs launch` inherits the live saves once automatically.
After the game exits it verifies every mounted library source against its import
manifest and any file overlay against a pre-launch hash, and names an edited
archive the game wrote into (the next launch makes it again), reporting drift
(`--no-verify` skips that). The save-session journal is written before the game
starts, so an interrupted VFS session is recovered on the next start like an
environment session (progress captured, pre-session live saves restored).
Because the provider does not
advertise write isolation, in-place writes to existing base or mod-source files
can still reach the real files, so the launch refuses unless
`--allow-existing-writes` is passed; the UI requires an explicit checkbox. Use
the COW environment when write isolation is required.

The overwrite root lives outside the game root, under
`%APPDATA%\sa-mod-manager\vfs-overwrite\<game-root-hash>\<profile>`. A
create-target mount whose source sits under the game root is itself virtualized,
so redirecting new files into it re-enters its own subtree instead of reaching
disk. This was observed with ModLoader's log file: with an in-root overwrite the
log never appeared; with the out-of-root location it did.

First real-game validation: GTA San Andreas (32-bit) was launched through the
provider against a disposable copy. It stayed running, ModLoader initialized
(its window appeared), and new CLEO directories were redirected to the
per-profile overwrite directory. Independent confirmation that ModLoader sees
virtual mod folders was then obtained: a physical control folder was scanned and
logged, the physical folder was removed, the same folder was supplied only as a
virtual directory mount, and ModLoader's redirected log recorded
`Scanning files at "modloader\100_probe_mod\"` and
`Installing file "modloader\100_probe_mod\probe_marker.txt"` while no such
folder existed on disk. No implicit DLL search
path is used and nothing is loaded from the game directory. For a stronger
supply-chain check, set `vfs_provider_sha256` in the user config to the DLL's
SHA-256 (`vfs status` prints it). The manager hashes the file and refuses to
load a mismatch before `LoadLibraryW` runs; with no configured hash the provider
is unpinned. `vfs status` checks
the file exists, loads it, verifies the exported ABI version (4) and reads the
provider's capability mask. Discovery, loading and ABI negotiation are reported
separately from `mount_supported`, `launch_supported` and
`write_isolation_supported`. The USVFS build reports mount and launch true and
write isolation false: new files are redirected to the overwrite mount, but a
write to an existing file — a base install file or a mounted library source —
is applied in place. The base install is therefore not guaranteed untouched
while the game runs, and library verification reports source drift afterwards;
only the COW environment gives true write isolation. A successful status is
therefore not full VFS isolation. The
provider and ABI are in `F:\repos\samm-vfs-usvfs`; the capability contract is
implementation-independent so another VFS provider can implement it.

## Security notes

- The Nexus key is stored in Windows Credential Manager by default. The
  environment fallback is reported with a warning; `update auth status` never
  prints the key.
- Update downloads and provider requests are HTTPS-only; redirects away from
  HTTPS are rejected. GitHub/Nexus responses are parsed as data, never executed.
- Importing a downloaded archive still runs the normal package safety gates: an
  installer/executable payload requires review and may be refused.
- Secrets are not written to `mod.json`, logs, JSON reports, or support bundles.
