use crate::prelude::*;

mod version_store;
mod capture;
mod restore;
mod pruning;

use self::version_store::{library_root, read_index, versions_root, write_index};
pub(crate) use self::version_store::list_mod_versions;
pub(crate) use self::capture::capture_current_version;
pub(crate) use self::restore::restore_mod_version;
pub(crate) use self::pruning::prune_versions;

/// One captured version of a mod's library source plus the config/import
/// metadata that belonged to it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ModVersionEntry
{
    pub(crate) key: String,
    pub(crate) captured_unix: u64,
    pub(crate) reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) release_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_tree_sha256: Option<String>,
    /// The digest of the snapshot this entry captured, computed from the
    /// per-file hashes as it was written. Restore verifies it before replacing
    /// the live source, so a damaged snapshot cannot be restored silently.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) snapshot_tree_sha256: Option<String>,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ModVersionIndex
{
    pub(crate) version: u32,
    pub(crate) mod_id: String,
    pub(crate) entries: Vec<ModVersionEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ModRollbackReport
{
    pub(crate) mod_id: String,
    pub(crate) restored_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) captured_current: Option<String>,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
}

#[cfg(test)]
mod tests;
