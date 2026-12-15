//! Manifest-based comparison of two revisions of one set, root by root.

use super::super::save_inspect::SaveMetadata;
use super::{Serialize, SaveFileManifest, SaveSetRevision, SaveRootManifest, AppError, BTreeMap, Path, read_save_set_index};

/// One changed save between two revisions.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveFileChange
{
    pub(crate) path: String,
    pub(crate) from_sha256: String,
    pub(crate) to_sha256: String,
    pub(crate) from_bytes: u64,
    pub(crate) to_bytes: u64,
}

/// Per-root changes between two revisions of one set.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveRootDiff
{
    pub(crate) label: String,
    pub(crate) added: Vec<SaveFileManifest>,
    pub(crate) removed: Vec<SaveFileManifest>,
    pub(crate) changed: Vec<SaveFileChange>,
    pub(crate) unchanged: usize,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct SaveDiffCounts
{
    pub(crate) added: usize,
    pub(crate) removed: usize,
    pub(crate) changed: usize,
    pub(crate) unchanged: usize,
}

/// What changed between two save revisions. Purely manifest-based: it does not
/// read save files or objects, and it works for imported runtime snapshots.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSetDiff
{
    pub(crate) save_set: String,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) roots: Vec<SaveRootDiff>,
    /// Semantic save metadata from each side, when both are GTA SA saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) from_save: Option<SaveMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) to_save: Option<SaveMetadata>,
    #[serde(flatten)]
    pub(crate) files: SaveDiffCounts,
}

/// Pair the roots of two revisions by label when both sides have complete,
/// unique labels; otherwise fall back to position. This mirrors materialize so
/// a reordered capture is compared against the matching root, not its index.
pub(super) fn revision_root_pairs<'revision>(
    left: &'revision SaveSetRevision,
    right: &'revision SaveSetRevision,
) -> Result<Vec<(&'revision SaveRootManifest, &'revision SaveRootManifest)>, AppError>
{
    if left.roots.len() != right.roots.len()
    {
        return Err(AppError::Usage(format!(
            "revisions have different root counts ({} and {}); they cannot be compared",
            left.roots.len(),
            right.roots.len()
        )));
    }
    let labelled = |revision: &'revision SaveSetRevision| {
        let mut by_label = BTreeMap::new();
        for manifest in &revision.roots
        {
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if manifest.label.trim().is_empty()
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                || by_label.insert(manifest.label.as_str(), manifest).is_some()
            {
                return None;
            }
        }
        return Some(by_label);
    };
    if let (Some(left_labels), Some(right_labels)) = (labelled(left), labelled(right))
        && left_labels.keys().eq(right_labels.keys())
    {
        // Both maps hold the same labels, so their values pair up in key order.
        return Ok(left_labels
            .values()
            .copied()
            .zip(right_labels.values().copied())
            .collect());
    }
    return Ok(left.roots.iter().zip(right.roots.iter()).collect());
}

/// Compare two revisions of a set (for example two mission attempts). Added,
/// removed and changed files are sorted by path.
pub(crate) fn diff_save_revisions(
    game_root: &Path,
    name: &str,
    from_id: &str,
    to_id: &str,
) -> Result<SaveSetDiff, AppError>
{
    let index = read_save_set_index(game_root, name)?;
    let find = |id: &str| {
        index
            .revisions
            .iter()
            .find(|revision| revision.id == id)
            .ok_or_else(|| {
                AppError::Usage(format!("save set `{name}` has no revision `{id}`"))
            })
    };
    let from = find(from_id)?;
    let to = find(to_id)?;
    let mut roots = Vec::new();
    let mut added_files = 0usize;
    let mut removed_files = 0usize;
    let mut changed_files = 0usize;
    let mut unchanged_files = 0usize;
    for (left, right) in revision_root_pairs(from, to)?
    {
        let mut before: BTreeMap<&str, &SaveFileManifest> = left
            .files
            .iter()
            .map(|file| (file.path.as_str(), file))
            .collect();
        let mut added = Vec::new();
        let mut changed = Vec::new();
        let mut unchanged = 0usize;
        for (path, file) in right
            .files
            .iter()
            .map(|file| (file.path.as_str(), file))
        {
            match before.remove(path)
            {
                Some(previous) if previous.sha256 != file.sha256 => {
                    changed.push(SaveFileChange {
                        path: path.to_string(),
                        from_sha256: previous.sha256.clone(),
                        to_sha256: file.sha256.clone(),
                        from_bytes: previous.bytes,
                        to_bytes: file.bytes,
                    });
                }
                Some(_) => unchanged = unchanged.saturating_add(1),
                None => added.push(file.clone()),
            }
        }
        let removed: Vec<SaveFileManifest> =
            before.values().map(|file| (*file).clone()).collect();
        added_files = added_files.saturating_add(added.len());
        removed_files = removed_files.saturating_add(removed.len());
        changed_files = changed_files.saturating_add(changed.len());
        unchanged_files = unchanged_files.saturating_add(unchanged);
        roots.push(SaveRootDiff {
            label: if right.label.trim().is_empty()
            {
                left.label.clone()
            }
            else
            {
                right.label.clone()
            },
            added,
            removed,
            changed,
            unchanged,
        });
    }
    return Ok(SaveSetDiff {
        save_set: name.to_string(),
        from: from.id.clone(),
        to: to.id.clone(),
        roots,
        from_save: from.save_metadata.clone(),
        to_save: to.save_metadata.clone(),
        files: SaveDiffCounts {
            added: added_files,
            removed: removed_files,
            changed: changed_files,
            unchanged: unchanged_files,
        },
    });
}
