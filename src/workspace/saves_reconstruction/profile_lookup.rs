//! The recorded provenance match that names the profile a save was made under.

use crate::prelude::{OsStr, Path, Serialize};
use super::save_history;

/// A recorded save→run provenance match.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveProfileRecord
{
    pub(crate) save: String,
    pub(crate) profile: String,
    pub(crate) journal: String,
    pub(crate) mtime_unix: u64,
    pub(crate) snapshot: Option<String>,
    pub(crate) mods_hash: Option<String>,
}

/// The provenance record for a save, newest match wins. `query` may be a save
/// file name, a path, or a recorded path suffix.
pub(crate) fn profile_for_save(game_root: &Path, query: &str) -> Option<SaveProfileRecord>
{
    let wanted = query.replace('\\', "/");
    let wanted_name = Path::new(&wanted)
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or(&wanted)
        .to_ascii_lowercase();
    let mut best: Option<SaveProfileRecord> = None;
    for value in save_history(game_root)
    {
        let Some(save) = value.get("save").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let save_normalized = save.replace('\\', "/");
        let save_name = Path::new(&save_normalized)
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or(&save_normalized)
            .to_ascii_lowercase();
        if save_name != wanted_name && !save_normalized.ends_with(&wanted)
        {
            continue;
        }
        let record = SaveProfileRecord {
            save: save.to_string(),
            profile: value
                .get("profile")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_string(),
            journal: value
                .get("journal")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_string(),
            mtime_unix: value
                .get("mtime_unix")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0),
            snapshot: value
                .get("snapshot")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
            mods_hash: value
                .get("mods_hash")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
        };
        if best
            .as_ref()
            .map(|current| record.mtime_unix >= current.mtime_unix)
            .unwrap_or(true)
        {
            best = Some(record);
        }
    }
    return best;
}
