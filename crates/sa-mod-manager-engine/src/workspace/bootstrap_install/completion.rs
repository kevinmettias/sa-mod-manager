//! Completing an earlier install. A mod may have more loader files than when it
//! was installed, or some of them were deleted since: only those are put in,
//! and the record keeps what it knows of the others.

use super::super::bootstrap_plan::PlannedBootstrapFile;
use super::super::transaction::Journal;
use super::{BootstrapManifest, BootstrapManifestFile, normalized_path, write_manifest};
use crate::prelude::{AppError, Path, PathBuf, fs};

/// The record of a finished install of this mod, when there is one.
pub(super) fn earlier_install(game_root: &Path, manifest_path: &Path, id: &str) -> Result<Option<BootstrapManifest>, AppError>
{
    let Some(manifest) = Journal::new(manifest_path.to_path_buf()).read::<BootstrapManifest>("bootstrap manifest")? else
    {
        return Ok(None);
    };
    if manifest.in_progress
    {
        return Err(AppError::Usage(format!(
            "the last bootstrap install of `{id}` did not finish; run `bootstrap-uninstall {id}` first"
        )));
    }
    ensure_record_is_of(game_root, &manifest)?;
    return Ok(Some(manifest));
}

/// The record stores absolute paths and lives in the game folder's own state,
/// so a copied or moved game folder carries the original's record. Acting on it
/// would change another folder's files: every file it names must be in this
/// game root, or the record is left as it is.
pub(super) fn ensure_record_is_of(game_root: &Path, manifest: &BootstrapManifest) -> Result<(), AppError>
{
    for file in &manifest.files
    {
        if crate::prelude::ensure_destination_allowed(game_root, Path::new(&file.destination)).is_err()
        {
            return Err(AppError::Usage(format!(
                "bootstrap install `{}` records {} outside {}; it belongs to another game folder (copied or moved?) and is left as it is",
                manifest.mod_id,
                file.destination,
                game_root.display()
            )));
        }
    }
    return Ok(());
}

fn is_same_place(file: &BootstrapManifestFile, destination: &Path) -> bool
{
    return normalized_path(Path::new(&file.destination)) == normalized_path(destination);
}

/// What an install still has to do: everything when there is no record, and
/// otherwise the files that it does not name or that are gone.
pub(super) fn left_to_install(earlier: Option<&BootstrapManifest>, mut planned: Vec<PlannedBootstrapFile>) -> Vec<PlannedBootstrapFile>
{
    let Some(earlier) = earlier else
    {
        return planned;
    };
    planned.retain(|file| {
        let is_recorded = earlier.files.iter().any(|recorded| return is_same_place(recorded, &file.destination));
        return !is_recorded || !file.destination.exists();
    });
    return planned;
}

/// The files of the earlier record together with those put in now. A file that
/// was put back keeps the original which the first install replaced.
pub(super) fn with_earlier_files(earlier: Option<&BootstrapManifest>, added: Vec<BootstrapManifestFile>) -> Vec<BootstrapManifestFile>
{
    let mut files = earlier.map(|earlier| return earlier.files.clone()).unwrap_or_default();
    for file in added
    {
        match files.iter_mut().find(|recorded| return is_same_place(recorded, Path::new(&file.destination)))
        {
            Some(recorded) if recorded.backup.is_some() => recorded.sha256 = file.sha256,
            Some(recorded) => *recorded = file,
            None => files.push(file),
        }
    }
    return files;
}

/// Leave the record as it was before an attempt that failed and was undone.
pub(super) fn forget_attempt(manifest_path: &Path, earlier: Option<BootstrapManifest>, backups: &[Option<PathBuf>])
{
    // The attempt is undone already, and its own error is what gets told.
    let _ = match earlier
    {
        Some(earlier) => write_manifest(manifest_path, earlier),
        None => fs::remove_file(manifest_path).map_err(AppError::from),
    };
    for backup in backups.iter().flatten()
    {
        let _ = fs::remove_file(backup);
    }
    // Only an empty folder goes: the backups of an earlier install stay.
    if let Some(folder) = backups.iter().flatten().next().and_then(|backup| return backup.parent())
    {
        let _ = fs::remove_dir(folder);
    }
}
