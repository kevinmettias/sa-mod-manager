//! Pruning a profile's snapshots to its retention, oldest first, in the order snapshot recency defines.
//! Of the days before that the last snapshot of each stays for a while: it is what
//! the history of a profile without a save set is told from.

use crate::prelude::BTreeSet;
use super::{log_warn, ResolvedSavePolicy, AppError, SnapshotScope, Path, fs, PathBuf, SaveSnapshot};

/// Of how many days before the retention the last snapshot stays.
const DAYS_KEPT: usize = 30;
const SECONDS_PER_DAY: u64 = 86_400;

/// Prune `profile`'s snapshots to the policy's retention.
pub fn prune_save_snapshots(
    policy: &ResolvedSavePolicy,
    profile: &str,
) -> Result<(), AppError>
{
    // The folder tells this game's snapshots from another's in a shared backup
    // folder, so nothing is pruned while it cannot be looked up.
    let save_root = policy.save_root.folder()?;
    let scope = SnapshotScope { backup_dir: &policy.backup_dir, profile, save_root };
    return prune_snapshots(&scope, policy.retention, None);
}

/// How recent a snapshot is: its creation second, then the process and
/// sequence that end its id (`save-<profile>-<unix>-<pid>-<seq>`) compared as
/// numbers, so within one second `-10` is newer than `-9`; the id itself last.
/// The order retention compares snapshots in: creation time, then the process
/// and sequence numbers the id was minted with, then the id itself.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct SnapshotRecency
{
    pub(super) created_unix: u64,
    pub(super) process: u64,
    pub(super) sequence: u64,
    pub(super) id: String,
}

pub(super) fn snapshot_recency(created_unix: u64, id: &str) -> SnapshotRecency
{
    let mut tail = id.rsplit('-');
    let sequence = tail.next().and_then(|value| value.parse().ok()).unwrap_or(0);
    let process = tail.next().and_then(|value| value.parse().ok()).unwrap_or(0);
    return SnapshotRecency {
        created_unix,
        process,
        sequence,
        id: id.to_string(),
    };
}

/// Remove `profile`'s oldest snapshots beyond `retention`, except the last one of
/// each of the [`DAYS_KEPT`] days before.
///
/// Retention is a profile's policy, so it counts and removes only that
/// profile's snapshots of its save folder: a backup folder set in the
/// settings is shared by every game, each with a `default` profile. Only a directory holding a readable `snapshot.json`
/// is a snapshot at all: the backup directory is user-configurable and can
/// hold the user's own folders, and a directory whose manifest cannot be read
/// is never presumed disposable. `keep` is excluded entirely: it is neither
/// counted nor removed.
pub(super) fn prune_snapshots(
    scope: &SnapshotScope<'_>,
    retention: usize,
    keep: Option<&Path>,
) -> Result<(), AppError>
{
    let Ok(entries) = fs::read_dir(scope.backup_dir) else {
        return Ok(());
    };
    let keep = keep.map(|path| fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()));
    let mut snapshots: Vec<(u64, String, PathBuf)> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
        .filter_map(|entry| {
            let path = entry.path();
            let text = fs::read_to_string(path.join("snapshot.json")).ok()?;
            let snapshot = serde_json::from_str::<SaveSnapshot>(&text).ok()?;
            if !scope.is_holding(&snapshot)
            {
                return None;
            }
            if let Some(keep) = &keep
            {
                let canonical = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                if &canonical == keep
                {
                    return None;
                }
            }
            return Some((snapshot.created_unix, snapshot.id, path));
        })
        .collect();
    // Oldest first; the id breaks a same-second tie so the choice does not
    // depend on directory enumeration order.
    snapshots.sort_by_cached_key(|(created_unix, id, _)| snapshot_recency(*created_unix, id));
    let mut days = BTreeSet::new();
    let mut days_before = 0usize;
    for (age, (created_unix, _, path)) in snapshots.into_iter().rev().enumerate()
    {
        let is_last_of_its_day = days.insert(created_unix / SECONDS_PER_DAY);
        if age < retention
        {
            continue;
        }
        if is_last_of_its_day && days_before < DAYS_KEPT
        {
            days_before = days_before.saturating_add(1);
            continue;
        }
        if let Err(err) = fs::remove_dir_all(&path)
        {
            log_warn!("could not prune save snapshot {}: {err}", path.display());
        }
    }
    return Ok(());
}
