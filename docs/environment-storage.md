# Environment storage and trash retention

Measured 2026-12-10 on the San Andreas install, after the base was cleaned:

| Area | Size |
|---|---:|
| `library/` (unique mod content) | 19.3 GB |
| `deployments/` (three environments) | 42.0 GB |
| `trash/` | 51.6 GB |
| `backups/` + `base-backups/` | 2.0 GB |
| `deployment:save-july-2026` | 18.6 GB |
| `deployment:save-july-disabled` | 18.8 GB |
| `deployment:vanilla-fixes` | 4.7 GB |

`F:` is NTFS with 4 KiB allocation units. It has no reflink support.

## Why it grows

An environment is a write-isolated copy of the game plus its overlay. Rebuilding
moves the old environment into `trash/` before the new one is built, and nothing
purged those batches. Two 18.8 GB redeploys therefore add two 18.8 GB trash
entries; three older 4.7 GB entries were also still present.

An environment materializes runtime-layer files too — proxy DLLs such as
`d3d9.dll` and the game executable — from the profile's approved roots, because
the isolated copy is the protection. An ordinary native run still skips those
files so it cannot write a loader or executable into the live base. The
environment manifest hashes them like any other overlay file, so verification
covers them.

## Trash rule now in force

- `environment_trash_keep` (default `1`) keeps only the newest previous
  environment batch restorable.
- The prune runs **after** a rebuild or delete has completed successfully. A
  failed build leaves the previous environment in trash untouched.
- Deleting or renaming a profile moves its environment to the trash the same
  way, since nothing would reach it under the old name again. While a game
  holds the run lock the environment is left in place and a warning is logged.
- Older `cow` batches beyond the keep count are permanently removed. Other
  trash kinds (mods, saves, updates) are not touched by this rule.
- An immediate cleanup is `sa-mod-manager trash empty --yes`; age-based cleanup
  remains available through `gc`.
- The owner still decides whether to empty existing trash now.

Steady state with the default: deployments for every profile + library + one old
environment in trash. A rebuild temporarily holds the old environment and the
new staging tree, so peak usage is roughly old + new; the next successful
rebuild removes the previous old batch.

## Design comparison

| Design | Per-profile cost | Per-redeploy cost | Isolation | Availability |
|---|---|---|---|---|
| Full copy (current) | one environment copy (18.6–18.8 GB here) | old environment moved to trash; peak old + new | full | works on NTFS |
| Incremental redeploy | one environment copy | only changed/added bytes; replaced/removed files go to trash | full | implementable on NTFS; needs a manifest diff and journal |
| ReFS block clone | near zero for unchanged blocks | changed blocks only | full (independent extents) | only on a ReFS volume; `F:` is NTFS |
| Content store + hardlinks | deduplicated | changed objects only | **not** write-isolated | rejected for writable environments |
| VFS overlay | near zero copies | near zero | provider-dependent; existing-file writes may reach the base | opt-in; USVFS licensing decision pending |

## Recommendation

1. Keep the new retention rule: it caps trash growth without weakening recovery.
2. Implement **incremental redeploy** next. It preserves the current isolation
   model and requires no new volume: reuse unchanged files, copy only changed
   bytes, journal every replacement, and move only removed/replaced files to
   trash. A redeploy that changes a 500 MB mod would cost about 500 MB rather
   than another ~19 GB.
3. Measure a ReFS Dev Drive clone build before considering it as a default; the
   current volume cannot provide reflinks.
4. Keep VFS as an explicitly chosen alternative because its write isolation is a
   provider property, not a manager guarantee.
