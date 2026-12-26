//! The save snapshot a run takes of its own accord before the game starts.
//!
//! Which files are saves is settled before the run changes anything, and the
//! copy is made once the mods are in place: a refused run then costs no
//! retention, and a save plugin that cannot answer stops the run instead of
//! letting the game play on saves nothing protects.

use super::snapshot::{SnapshotFiles, files_to_snapshot, snapshot_files};
use super::{AppError, Path, ResolvedSavePolicy, SnapshotRequest, log_warn};

/// What a run's own snapshot will take.
pub(crate) struct RunSnapshot<'a>
{
    policy: &'a ResolvedSavePolicy,
    files: Option<SnapshotFiles>,
}

impl<'a> RunSnapshot<'a>
{
    /// Settle which live saves the snapshot takes. A save strategy that cannot
    /// say is an error. A folder the declared rules cannot read is logged, and
    /// the run goes on without a snapshot.
    pub(crate) fn settle(policy: &'a ResolvedSavePolicy) -> Result<Self, AppError>
    {
        if policy.mode == crate::prelude::SaveBackupMode::Off
        {
            return Ok(Self { policy, files: None });
        }
        // A configured folder the game has not made yet holds nothing to ask a
        // plugin about.
        if let Some(root) = policy.save_root.folder()?
            && !root.is_dir()
        {
            log_warn!("no save snapshot: the save folder {} does not exist", root.display());
            return Ok(Self { policy, files: None });
        }
        return match files_to_snapshot(policy)
        {
            Ok(files) => Ok(Self { policy, files }),
            Err(error) if policy.is_decided_by_plugin() => Err(error),
            Err(error) =>
            {
                log_warn!("save snapshot failed (continuing): {error}");
                Ok(Self { policy, files: None })
            }
        };
    }

    /// Take the snapshot. One that cannot be written (a full disk) is logged:
    /// the saves themselves are untouched.
    pub(crate) fn take(&self, game_root: &Path, profile_name: &str, reason: &str)
    {
        let Some(files) = &self.files else
        {
            return;
        };
        let request = SnapshotRequest { game_root, profile_name, policy: self.policy, reason, keep: None };
        if let Err(error) = snapshot_files(request, files)
        {
            log_warn!("save snapshot failed (continuing): {error}");
        }
    }
}
