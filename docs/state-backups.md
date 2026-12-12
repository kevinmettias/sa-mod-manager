# Control-state backups and recovery

Large content has its own recovery paths:

| Content | Recovery |
|---|---|
| Game files changed by a native run | Run journal + `backup-store`, `rollback` / `cleanup-run` |
| Removed mods, old environments, stale records | `trash list|restore` |
| Environments | Per-profile isolated copy; rebuild/delete moves the old one to trash |
| Update imports | Captured mod versions and update batches; `mod rollback`, `update rollback-batch` |
| Saves | Save snapshots, save sets, managed save sessions |
| Steam `localconfig.vdf` | `steam intercept` backup + record; `steam intercept restore-backup` |

The new layer covers **control state**: profiles, mod configs, active-profile,
baseline, game version, package/update metadata, provenance, separators,
ModLoader priorities, local packages, user config and the instance registry.
Records of what is in the game folder (run and install journals, the loader
files `bootstrap-install` placed) are not control state: a snapshot does not
hold them and a restore leaves them as they are. A restore is refused while a
run is still applied or an install is interrupted.

## Snapshots

Snapshots live outside the game root so losing `.sa-mod-manager` does not lose
them:

```
%APPDATA%\sa-mod-manager\state-backups\
  games\<root-hash>\objects\<sha256>
  games\<root-hash>\<snapshot-id>\manifest.json
  global\objects\<sha256>
  global\<snapshot-id>\manifest.json
```

Each manifest records every file's path, size and SHA-256, plus the reason and
trigger. Objects are written through the shared verified content store, so
duplicate content is stored once and a damaged object is repaired from its
source. A snapshot is written `in_progress: true` before its objects and
`in_progress: false` afterward; incomplete snapshots are listed but never
restored.

`SA_MOD_MANAGER_STATE_BACKUP_ROOT` overrides the location for tests or a custom
setup.

## Settings

`config.json`:

```json
{
  "state_backup_mode": "every-write",
  "state_backup_keep": 40
}
```

- `every-write` (default): snapshot before each control-state write.
- `destructive-only`: snapshot before delete/import/update/restore/baseline and
  similar overwrites only.
- `off`: automatic snapshots disabled; manual `backup create` still works.

A snapshot failure aborts the write with an error rather than proceeding
without a recovery point. Unchanged state is deduplicated.

## Commands

```powershell
sa-mod-manager backup create --reason "before experiment"
sa-mod-manager backup list
sa-mod-manager backup verify <id>
sa-mod-manager backup restore <id> --yes
sa-mod-manager backup prune --keep 40 --yes
sa-mod-manager backup prune --orphans --yes
```

`--global` operates on user config/registry snapshots instead of the current
game root. `--game <root>` selects another install.

Restore refuses while a game run, managed save session, environment build or
active update batch is in progress. It verifies every object before touching
live state, takes a `pre-restore` snapshot, restores atomically, moves files
that only existed after the snapshot into trash, and verifies the result. On a
failure it re-applies the pre-restore snapshot and reports both ids.

## Manager surfaces

- Health tab → **State backups**: Create now, Refresh, Verify, Restore (with
  confirmation) and Prune, plus the current mode and retention.
- `doctor` reports `state-backup-incomplete` for interrupted or unreadable
  snapshots.
- `report state --json` includes `state_backups`, `state_backup_bytes` and
  `last_state_backup`.

## Recovery entry points

`recover` now recovers an interrupted permanent install and interrupted managed
save sessions. Existing commands remain the specific recovery paths:
`trash restore`, `cleanup-run`, `rollback`, `mod rollback`,
`update rollback-batch`, `saves session recover`, and `backup restore`.
