//! Save snapshot directories under the backup folder, summarized for the UI and CLI.

use crate::capabilities::SaveMatcher;
use crate::workspace::saves::{SaveFile, SaveSnapshot, order_newest_first};
use crate::prelude::{AppError, BTreeMap, ResolvedSavePolicy, Path, PathBuf, Serialize, fs};
use super::snapshot_origin::is_snapshot_of_folder;

/// A snapshot directory as listed in the UI/CLI.
#[derive(Clone, Debug, Serialize)]
pub struct SaveSnapshotSummary
{
    pub id: String,
    pub created_unix: u64,
    pub profile: String,
    pub files: usize,
    pub bytes: u64,
    pub directory: String,
}

/// Snapshots of `save_root` under `backup_dir`, newest first. A backup folder
/// can hold the snapshots of several games, and a restore refuses those of
/// another folder. While the save folder is not known, all of them.
pub fn list_save_snapshots(backup_dir: &Path, save_root: Option<&Path>) -> Vec<SaveSnapshotSummary>
{
    return snapshots_of_folder(backup_dir, save_root)
        .into_iter()
        .map(|(path, snapshot)| {
            return SaveSnapshotSummary {
                id: snapshot.id,
                created_unix: snapshot.created_unix,
                profile: snapshot.profile,
                files: snapshot.files.len(),
                bytes: snapshot.total_bytes,
                directory: path.display().to_string(),
            };
        })
        .collect();
}

/// The save made last in each snapshot of the policy's save folder, by the id
/// of the snapshot. It says what a restore goes back to.
pub fn newest_saves_in_snapshots(game_root: &Path, policy: &ResolvedSavePolicy) -> Result<BTreeMap<String, SaveFile>, AppError>
{
    let mut newest = BTreeMap::new();
    let Some(spec) = &policy.package_saves else
    {
        return Ok(newest);
    };
    let matcher = SaveMatcher::resolve(spec)?;
    // The snapshots of one folder hold the same few names.
    let mut known: BTreeMap<String, bool> = BTreeMap::new();
    for (directory, snapshot) in snapshots_of_folder(&policy.backup_dir, policy.save_root.as_ref().map(PathBuf::as_path))
    {
        let mut saves = Vec::new();
        for file in snapshot.files
        {
            let name = file.name.rsplit(['/', '\\']).next().unwrap_or(&file.name).to_string();
            let is_save = match known.get(&name)
            {
                Some(is_save) => *is_save,
                None => matcher.matches_file_name(game_root, &name)?,
            };
            known.insert(name.clone(), is_save);
            if is_save
            {
                let path = directory.join(&file.name).display().to_string();
                saves.push(SaveFile { name, path, size: file.bytes, mtime_unix: file.mtime_unix, slot: None });
            }
        }
        order_newest_first(game_root, &mut saves);
        if let Some(save) = saves.into_iter().next()
        {
            newest.insert(snapshot.id, save);
        }
    }
    return Ok(newest);
}

/// The same snapshots with all their manifests say, and the folder each is in.
pub(crate) fn snapshots_of_folder(backup_dir: &Path, save_root: Option<&Path>) -> Vec<(PathBuf, SaveSnapshot)>
{
    let Ok(entries) = fs::read_dir(backup_dir) else {
        return Vec::new();
    };
    let mut snapshots: Vec<(PathBuf, SaveSnapshot)> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
        .filter_map(|entry| {
            let path = entry.path();
            let text = fs::read_to_string(path.join("snapshot.json")).ok()?;
            let snapshot: SaveSnapshot = serde_json::from_str(&text).ok()?;
            let is_of_folder = save_root.is_none_or(|save_root| return is_snapshot_of_folder(backup_dir, save_root, &snapshot));
            return is_of_folder.then_some((path, snapshot));
        })
        .collect();
    snapshots.sort_by_key(|(_, snapshot)| return std::cmp::Reverse(snapshot.created_unix));
    return snapshots;
}
