use crate::prelude::*;

mod batch_creation;
mod listing;
mod restore;
mod retention;

pub use self::batch_creation::{copy_paths_to_trash, move_paths_to_trash};
pub use self::listing::list_trash;
pub use self::restore::restore_trash;
pub use self::retention::{delete_trash_batch, empty_trash};
pub(crate) use self::retention::{prune_trash, prune_trash_kind};

pub(crate) fn trash_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("trash");
}

/// A file/folder moved out of the live state into the trash. `original` is
/// absolute; `trashed` is relative to the batch directory.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrashEntry
{
    pub original: String,
    pub trashed: String,
    pub kind: String,
    /// File entries carry their content hash so a damaged trash copy is
    /// refused instead of restored silently. Directories are tree entries and
    /// are not hashed here (environments can be tens of gigabytes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TrashManifest
{
    version: u32,
    created_unix: u64,
    /// Written before the first path is moved and cleared after the last, so
    /// a crash mid-batch leaves a record of every path it planned to move.
    #[serde(default)]
    in_progress: bool,
    #[serde(default)]
    entries: Vec<TrashEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TrashBatch
{
    pub name: String,
    pub path: String,
    pub created_unix: u64,
    /// The move never finished; the batch must not be emptied and is
    /// restorable with `trash restore`.
    pub in_progress: bool,
    pub entries: Vec<TrashEntry>,
    pub bytes: u64,
    /// A manifest that could not be read. Such a batch is never emptied or
    /// restored; it is reported so the user can inspect it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod moved_game_tests;
