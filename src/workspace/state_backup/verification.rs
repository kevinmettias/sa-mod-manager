//! Checking that every object a snapshot lists is present and matches its hash.

use super::{StateBackupTarget, StateBackupVerifyReport, AppError, snapshot_directory, read_manifest, object_store, sha256_file};

pub(crate) fn verify_state_backup(
    target: StateBackupTarget<'_>,
    id: &str,
) -> Result<StateBackupVerifyReport, AppError>
{
    let snapshot_directory_value_2 = snapshot_directory(target, id);
    let manifest = read_manifest(&snapshot_directory_value_2)?;
    let mut missing = Vec::new();
    let mut corrupt = Vec::new();
    for file in &manifest.files
    {
        let object = object_store(target).object_path(&file.sha256);
        if !object.is_file()
        {
            missing.push(format!("{}:{}", file.scope, file.path));
            continue;
        }
        match sha256_file(&object)
        {
            Ok(actual) if actual == file.sha256 => {}
            _ => corrupt.push(format!("{}:{}", file.scope, file.path)),
        }
    }
    return Ok(StateBackupVerifyReport {
        id: manifest.id.clone(),
        ok: !manifest.in_progress && missing.is_empty() && corrupt.is_empty(),
        missing,
        corrupt,
        in_progress: manifest.in_progress,
    });
}
