//! What a session's captured progress changed relative to the revision it launched.

use super::super::save_sets::diff_save_revisions;
use super::{Serialize, Deserialize, Path, SaveSession};

/// What the session's capture changed relative to the revision it launched.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct SaveSessionDiff
{
    pub(crate) added: usize,
    pub(crate) removed: usize,
    pub(crate) changed: usize,
    pub(crate) unchanged: usize,
    /// Semantic GTA SA state before/after the session, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) from_save: Option<super::super::save_inspect::SaveMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) to_save: Option<super::super::save_inspect::SaveMetadata>,
}

/// The manifest diff between the revision a session launched and the revision
/// it captured. Absent when either revision is no longer available.
pub(super) fn captured_diff(
    game_root: &Path,
    session: &SaveSession,
    captured_revision: &str,
) -> Option<SaveSessionDiff>
{
    return diff_save_revisions(
        game_root,
        &session.save_set,
        &session.revision,
        captured_revision,
    )
    .ok()
    .map(|diff| SaveSessionDiff {
        added: diff.files.added,
        removed: diff.files.removed,
        changed: diff.files.changed,
        unchanged: diff.files.unchanged,
        from_save: diff.from_save,
        to_save: diff.to_save,
    });
}
