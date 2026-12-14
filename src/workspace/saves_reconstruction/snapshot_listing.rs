//! Save snapshot directories under the backup folder, summarized for the UI and CLI.

use crate::workspace::saves::SaveSnapshot;
use crate::prelude::{Path, Serialize, fs};

/// A snapshot directory as listed in the UI/CLI.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSnapshotSummary
{
    pub(crate) id: String,
    pub(crate) created_unix: u64,
    pub(crate) profile: String,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
    pub(crate) directory: String,
}

/// Snapshots under `backup_dir`, newest first.
pub(crate) fn list_save_snapshots(backup_dir: &Path) -> Vec<SaveSnapshotSummary>
{
    let Ok(entries) = fs::read_dir(backup_dir) else {
        return Vec::new();
    };
    let mut snapshots: Vec<SaveSnapshotSummary> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
        .filter_map(|entry| {
            let path = entry.path();
            let text = fs::read_to_string(path.join("snapshot.json")).ok()?;
            let snapshot: SaveSnapshot = serde_json::from_str(&text).ok()?;
            Some(SaveSnapshotSummary {
                id: snapshot.id,
                created_unix: snapshot.created_unix,
                profile: snapshot.profile,
                files: snapshot.files.len(),
                bytes: snapshot.total_bytes,
                directory: path.display().to_string(),
            })
        })
        .collect();
    snapshots.sort_by_key(|snapshot| std::cmp::Reverse(snapshot.created_unix));
    return snapshots;
}
