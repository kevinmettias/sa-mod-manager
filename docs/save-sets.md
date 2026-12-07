# Save sets and managed save sessions

Save progression is managed independently of mod profiles. A **save set** is a
named progression with an immutable revision history; a **profile** may bind a
default save set, but neither entity owns the other. Several compatible profiles
can share a set, and one profile can switch between sets or branch a progression
for experimentation.

This is the initial implementation. It covers save-set storage, revisioning,
branching, transactional materialize/capture/restore, external-change detection,
cloud-path consent and crash recovery. It does not yet cover mission-attempt
history, runtime instrumentation, semantic editing, deterministic replay,
emulator save states, or content-addressed deduplication. Isolated launches from
the UI now run a managed session in a background worker, so the interface stays
responsive while the game runs and the session is captured and restored when it
exits.

## State layout

| Path | Contents |
|---|---|
| `save-sets/<name>/set.json` | Name, description, origin and timestamps. |
| `save-sets/<name>/index.json` | Revisions, the active revision, and the last live manifest. |
| `save-sets/<name>/revisions/<id>/` | `revision.json`; content lives in the shared object store. Older revisions may also have `roots/<n>/` copies (read as a fallback). |
| `save-sets/objects/<sha256>` | Content-addressed save files shared by every set and revision. |
| `sessions/<id>.json` | The save-session journal (written before live files change). |
| `sessions/<id>/pre/<n>/` | The pre-session live snapshot for each root. |
| `save.lock` | Exclusive advisory lock for managed save sessions. |

Each revision records per-root manifests (relative path, SHA-256, bytes) and may
carry a user milestone `label` and `tags` (`saves set label`). File content is
stored once by SHA-256 in the shared object store, so identical saves across
revisions and sets are deduplicated; a revision written by an older build keeps
its `roots/` copies and is still materialized. `saves set gc [--dry-run]` moves
unreferenced objects to the manager trash. Labels are user-authored metadata for
future mission-attempt history, not inferred semantics, and they do not follow a
branch.

## Commands

```powershell
# Create a set from the current live saves (default), empty, or another revision
sa-mod-manager saves set create main-campaign --from-live --description "Main campaign"
sa-mod-manager saves set create experimental --from-set main-campaign --revision <id>

# Inspect and extend
sa-mod-manager saves set list
sa-mod-manager saves set show main-campaign --json
sa-mod-manager saves set capture main-campaign --reason "after mission 12"
sa-mod-manager saves set label main-campaign <revision> --label "Before Mission 12" --tag mission
sa-mod-manager saves set import main-campaign D:\snapshots\mission-12 --label "Attempt 1"
sa-mod-manager saves set gc --dry-run

# Branch a progression independently of any mod profile
sa-mod-manager saves set branch main-campaign <revision> before-mission-12

# Bind a default set to a profile (optional; not ownership)
sa-mod-manager saves set bind vanilla-plus main-campaign
sa-mod-manager saves set unbind vanilla-plus

# Explicit managed sessions
sa-mod-manager saves session begin --set main-campaign --backend native --save-root "C:\...\saves" --save-root "C:\...\episodes"
sa-mod-manager saves session end            # capture, then restore the pre-session live set
sa-mod-manager saves session end --keep-live
sa-mod-manager saves session recover
sa-mod-manager saves session list
```

`environment launch` runs a managed session automatically when the profile binds
a save set. It requires waiting for the game to exit (the default); detached
launches are refused for managed sessions. `--save-root` is repeatable when a
game keeps several save roots (for example episodes); roots are positional and
labeled `saves`, `saves-2`, … in evidence.

An unfinished session is surfaced at manager start, as a `doctor` warning
(`saves.interrupted`), and in the Health tab's **Save sets and sessions**
section, which also lists revisions and recent sessions and offers **Recover
interrupted session** behind a confirmation. `saves session recover` is the CLI
equivalent. Recovery is explicit by default; setting `save_auto_recover: true`
in the user config makes the UI recover on startup (progress is still captured
before the live set is restored). It is off by default because it assumes no
other managed session or game is running.

`saves set import <set> <directory>` brings in a snapshot produced elsewhere —
a runtime checkpoint, an emulator save state or a manual export — as a new
revision with source `import` and an optional label/tags. This is the ingestion
path future runtime integrations use; no game-specific event source is built in.

In the UI, Health → **Save sets and sessions** can create a set from the current
live saves, bind a set to the selected profile, capture live saves into the
bound set, and unbind. An isolated launch for a profile that binds a save set
runs in a background worker: it builds or rebuilds the environment when needed, begins the
session, waits for the game process, then captures and restores. If live saves
changed outside the manager, a modal lists the differences and offers
**Preserve and launch** (the current live saves are kept as an external
revision) or Cancel. Cloud-synced roots are refused in the UI; the explicit
override is `environment launch --allow-cloud`.

## Session lifecycle

1. **Acquire** — refuse if another managed session is active; create `save.lock`.
2. **Inspect** — compare the live roots to the set's `last_live` manifest.
   Changes made outside the manager are listed and refused unless
   `--accept-live` is passed; when accepted they are preserved as an `external`
   revision first.
3. **Preserve** — snapshot every live root under `sessions/<id>/pre/<n>/`.
4. **Materialize** — remove live files the selected revision does not name, copy
   every named file, and verify each hash.
5. **Execute** — the game runs (environment launches with managed saves wait for
   the process to exit).
6. **Capture** — the resulting live roots become a new revision, so intentional
   in-game deletions are reflected in the active set while older revisions keep
   the deleted content.
7. **Restore** — by default the pre-session live set is restored and verified.
   `--keep-live` leaves the selected set materialized instead.
8. **Finalize** — record the result revision and the live manifest; release the
   lock.

The journal is written before live files are touched. An interrupted session is
reported by `saves session recover`, which captures recoverable progress as a
`recovered` revision before restoring the pre-session set. If that capture
fails, recovery refuses to restore rather than risk losing progress.

## Cloud-synced saves

A save root under OneDrive, Dropbox or Google Drive is detected, and cloud
placeholder reparse points anywhere under a save root are also treated as
cloud-synced; managed sessions are refused unless `--allow-cloud` is passed. Managed isolation cannot guarantee correctness
while an external sync client writes the same files; the session record notes
that the path was cloud-synced.

## Compatibility and provenance

Each session records the game root, profile and its manifest hash, a
configuration hash over the profile file and every member's `mod.json` (options,
patches, roots, review), adapter, backend, selected set and revision, the
recorded executable fingerprint/Steam build and canonical game variant (when
`game/version.json` exists), external-change decisions and the result revision. Future fields will add a configuration fingerprint,
mission-attempt identity and runtime checkpoints. Exact state restoration is only claimed for the files a
revision captures.
