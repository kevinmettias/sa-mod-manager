//! Which save folder a snapshot was taken from, and whether it may be restored into the current one.

use crate::prelude::{AppError, Path, fs};
use crate::workspace::saves::{SaveSnapshot, SnapshotScope};

/// Which snapshots a restore accepts. Only those of the current save folder
/// unless asked for otherwise: two games, or two editions of one, name their
/// saves alike and can share a backup folder.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) enum SnapshotOrigin
{
    #[default]
    CurrentFolder,
    /// The save folder moved, so its earlier snapshots name another one.
    AnyFolder,
}

impl SnapshotOrigin
{
    pub(crate) fn from_other_folder(value: bool) -> Self
    {
        return if value { Self::AnyFolder } else { Self::CurrentFolder };
    }

    /// Refuse a snapshot of a folder other than `save_root`, unless any folder
    /// is accepted.
    pub(super) fn ensure_accepts(
        self,
        backup_dir: &Path,
        save_root: &Path,
        snapshot: &SaveSnapshot,
    ) -> Result<(), AppError>
    {
        if matches!(self, Self::AnyFolder) || is_snapshot_of_folder(backup_dir, save_root, snapshot)
        {
            return Ok(());
        }
        return Err(AppError::Usage(format!(
            "snapshot {} is of the save folder {}, not of the current one, {}; restoring it could replace the saves of another game or edition. If the save folder moved, run `saves restore {} --yes --from-other-folder`",
            snapshot.id,
            snapshot.save_root.as_deref().unwrap_or("(not recorded)"),
            save_root.display(),
            snapshot.id
        )));
    }
}

/// Whether `snapshot` was taken from `save_root`. A snapshot recorded before
/// snapshots named their save folder counts as one of it, as it does for
/// retention.
pub(super) fn is_snapshot_of_folder(backup_dir: &Path, save_root: &Path, snapshot: &SaveSnapshot) -> bool
{
    let scope = SnapshotScope { backup_dir, profile: &snapshot.profile, save_root: Some(save_root) };
    if scope.is_holding(snapshot)
    {
        return true;
    }
    // One folder can be spelled two ways: through a junction, as a moved
    // Documents folder often is, or by its short name.
    let recorded = snapshot.save_root.as_deref().and_then(|recorded| return fs::canonicalize(recorded).ok());
    return recorded.is_some_and(|recorded| {
        return fs::canonicalize(save_root).is_ok_and(|current| return current == recorded);
    });
}
