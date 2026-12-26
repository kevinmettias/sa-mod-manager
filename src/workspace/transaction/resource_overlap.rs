//! Case-folded resource paths, containment overlap, and finding a live overlapping lock.

use super::{Path, fs, PathBuf, parse_lock, is_lock_file_stale};

/// Canonical, case-folded form of a path for overlap checks.
pub(crate) fn normalized_resource(path: &Path) -> String
{
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    return canonical
        .display()
        .to_string()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase();
}

/// True when one resource contains the other (or they are equal). Equality
/// alone is insufficient: a lock on a parent directory and one on a child
/// directory write the same files.
pub(crate) fn has_resource_overlap(left: &str, right: &str) -> bool
{
    return left == right
        || left.starts_with(&format!("{right}/"))
        || right.starts_with(&format!("{left}/"));
}

/// The session that has locked a resource.
#[derive(Clone, Debug)]
pub(crate) struct LockHolder
{
    pub(crate) resource: PathBuf,
    /// The install the session is of.
    pub(crate) game_root: PathBuf,
    pub(crate) session_id: String,
}

/// A live lock in `lock_dir` whose resource overlaps `resource`.
pub(crate) fn overlapping_lock(
    lock_dir: &Path,
    resource: &Path,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    session_state: &dyn Fn(&Path, &str) -> Option<String>,
) -> Option<LockHolder>
{
    let entries = fs::read_dir(lock_dir).ok()?;
    let current = normalized_resource(resource);
    for entry in entries.flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("lock")
        {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let record = parse_lock(&text);
        let Some(other_resource) = record.resource.as_deref() else {
            continue;
        };
        let Some(other_game_root) = record.game_root.as_deref() else {
            continue;
        };
        if !has_resource_overlap(&current, &normalized_resource(other_resource))
        {
            continue;
        }
        if is_lock_file_stale(&path, &record, other_game_root, session_state)
        {
            continue;
        }
        return Some(LockHolder {
            resource: other_resource.to_path_buf(),
            game_root: other_game_root.to_path_buf(),
            session_id: record.session_id,
        });
    }
    return None;
}
