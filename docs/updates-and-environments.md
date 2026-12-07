# Updates, rollback, compatibility, and isolated environments

This page covers the release-tracking layer (update sources, checks, plans,
rollback and version history), game-version compatibility, the MO2-style
overwrite badges, and the copy-on-write environment that runs a profile without
writing to the Steam install.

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
sa-mod-manager update rollback-batch <batch-id> --yes

# Per-mod rollback and retention
sa-mod-manager mod versions mixsets
sa-mod-manager mod rollback mixsets --to <version-key> --yes
sa-mod-manager update gc --keep 3
```

### Providers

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
  Manage the key with `update auth status|set|clear`; `set` reads the key from
  stdin and never echoes or logs it.
- **page** — HTTPS GET with ETag/Last-Modified conditional requests and a 4 MiB
  cap. With `version_pattern`, the first version token after the literal marker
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
  "update_check_interval_minutes": 0
}
```

- `update_check_scope`: `library` (default) checks every imported mod;
  `profile` checks only the selected profile's members.
- `update_check_on_start`: run one check when the manager starts (default off).
- `update_check_interval_minutes`: minutes between automatic checks; `0`
  (default) means on-demand only. Capped at one week.
- `config show` reports the resolved values; the Health tab shows the active
  scope and schedule.

### Version comparison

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
planned item records the from/to version, provider and page URL. A single-mod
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
   hardlinked because imports replace the tree atomically).
2. Uses a local archive (`--archive id=path`) or the provider download recorded
   by the check. Downloads are HTTPS-only, bounded, streamed to `.part`, hash
   verified when the provider published a SHA-256, then atomically renamed.
3. Re-imports under the existing mod id (`--as-id`) so a renamed release does
   not create a duplicate mod. Options, roots, review state and hand edits are
   preserved.
4. Records `update/batches/<id>.json` with each mod's result and captured key,
   then redeploys the active profile's environment if one is built.

`mod rollback` restores one captured version and captures the current one first,
so a rollback is itself reversible. `update rollback-batch` restores every mod in
a batch. Both rebuild a built environment for the active profile so the next
launch uses the restored files.

`update gc --keep N` keeps the newest N captured versions per mod and prunes
older update plans/batches into the manager trash.

## Game-version compatibility

`.sa-mod-manager/game/version.json` persists the canonical record
(`adapter`, `variant`, display name, version key, build, exe hash, detection
time). A later detection that disagrees raises a "game updated — verify mods"
warning. Each mod's `game_compatibility` is evaluated against that record:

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

## Isolated environments (copy-on-write)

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
- Large base files and assets are hardlinked; small/writable files are copied so
  a game or tool writing to them cannot change the Steam install. The game
  executable is never hardlinked.
- The profile's files are materialized as an overlay in that root, and the
  profile's ModLoader settings are written into the environment's own
  `modloader.ini`.
- `verify` checks every base link and overlay hash. `launch` verifies first and
  refuses a tampered tree rather than starting it. `rebuild` keeps the previous
  environment in the manager trash; `delete` moves it there too, so both are
  restorable with `trash restore`.
- The manifest records the profile's hash (`enabled mods`, load order, configs,
  imported tree hashes) at build time. If the profile changes afterwards the
  environment is reported `stale`, Play rebuilds it automatically in
  environment mode, and `environment launch` refuses until it is rebuilt. A
  manifest written by an older build has no hash and is rebuilt once.
- In the UI, the Play tab's **Isolated environment** section builds, verifies,
  launches and deletes the environment for the selected profile.
- The per-profile mode is stored as `deployment` in the profile's extra fields
  (`native` or `environment`). `environment mode <profile> [native|environment]`
  shows or sets it; Play follows it, building the environment first when it is
  missing. The mode is parsed through one `DeploymentMode` type, so a future VFS
  engine can be added without changing profile or launch code.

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
without mounting or launching anything. `vfs probe` performs an end-to-end
check against a disposable directory: it mounts virtual files and launches both
a 64-bit and a 32-bit hooked `cmd.exe` to read them, then checks that a new file
was redirected to the overwrite directory. The 32-bit check requires the x86
USVFS DLL and proxy beside the provider; GTA SA, IV and SR2 are 32-bit. It does
not start the game. `vfs launch <profile>` mounts
the profile's overlay plan, stages file-level overlays, mounts a per-profile
overwrite directory at the root with create-target, launches the profile
executable through the provider and waits for it; a bound save set runs inside a
managed save session. After the game exits it verifies every mounted library
source against its import manifest and any file overlay against a pre-launch
hash, reporting drift (`--no-verify` skips that). Because the provider does not advertise write isolation,
in-place writes to existing base or mod-source files can still reach the real
files, so `vfs launch` is not yet approved for the live install — use the COW
environment for play until that is closed.

First real-game validation: GTA San Andreas (32-bit) was launched through the
provider against a disposable copy. It stayed running, ModLoader initialized
(its window appeared), and new CLEO directories were redirected to the
per-profile overwrite directory. Independent confirmation that ModLoader saw the
virtual probe folder was not obtained in that run. No implicit DLL search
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
write to an existing mod-source file is applied to that source (the real Steam
install is not touched); library verification catches that drift. A successful
status is therefore not full VFS isolation. The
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
