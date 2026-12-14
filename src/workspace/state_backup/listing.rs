//! Listing a target's snapshots, newest first, including unreadable ones.

use super::{StateBackupTarget, StateBackupEntry, AppError, scope_root, fs, read_manifest, entry_from_manifest, scope_key, game_root_string};

pub(crate) fn list_state_backups(
    target: StateBackupTarget<'_>,
) -> Result<Vec<StateBackupEntry>, AppError>
{
    let root = scope_root(target);
    let Ok(entries) = fs::read_dir(&root) else {
        return Ok(Vec::new());
    };
    let mut backups = Vec::new();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        if !entry.path().is_dir()
        {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "objects" || name == "trash"
        {
            continue;
        }
        match read_manifest(&entry.path())
        {
            Ok(manifest) => backups.push(entry_from_manifest(&manifest)),
            Err(err) => backups.push(StateBackupEntry {
                id: name,
                scope: scope_key(target).to_string(),
                game_root: game_root_string(target),
                reason: String::new(),
                created_unix: 0,
                trigger: String::new(),
                in_progress: true,
                files: 0,
                bytes: 0,
                digest: None,
                error: Some(err.to_string()),
            }),
        }
    }
    backups.sort_by(|left, right| right.id.cmp(&left.id));
    return Ok(backups);
}
