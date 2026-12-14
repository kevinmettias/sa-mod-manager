//! How package sources and target roots relate: equal, overlapping, one inside the other, or one package file.

use super::{normalize_path, Path, PackageEntry};

/// Whether `path` is `root` or lies under it, by whole path segments and
/// without regard to case or slash direction. `.` and the empty root hold
/// everything.
pub(super) fn is_path_within(path: &str, root: &str) -> bool
{
    let root = normalize_path(root).to_ascii_lowercase();
    if root.is_empty() || root == "."
    {
        return true;
    }
    let path = normalize_path(path).to_ascii_lowercase();
    return path == root || path.starts_with(&format!("{root}/"));
}

/// True when two package-relative sources cover any of the same files: equal
/// paths, a parent/child pair, or either source naming the whole package.
pub(super) fn has_source_overlap(left: &str, right: &str) -> bool
{
    let left = normalize_path(left).trim_end_matches('/').to_ascii_lowercase();
    let right = normalize_path(right).trim_end_matches('/').to_ascii_lowercase();
    let root_covers_everything = |source: &str| source.is_empty() || source == ".";
    if root_covers_everything(&left) || root_covers_everything(&right)
    {
        return true;
    }
    return left == right
        || left.starts_with(&format!("{right}/"))
        || right.starts_with(&format!("{left}/"));
}

pub(super) fn is_same_source_root(left: &str, right: &str) -> bool
{
    let left = normalize_path(left).trim_end_matches('/').to_ascii_lowercase();
    let right = normalize_path(right).trim_end_matches('/').to_ascii_lowercase();
    return left == right;
}

/// True when `parent` names a folder that contains `child` and is not equal to
/// it. The package root (".") contains every other source.
pub(super) fn is_strictly_contained_by_source(parent: &str, child: &str) -> bool
{
    let parent = normalize_path(parent).trim_end_matches('/').to_ascii_lowercase();
    let child = normalize_path(child).trim_end_matches('/').to_ascii_lowercase();
    if parent == child
    {
        return false;
    }
    if parent == "." || parent.is_empty()
    {
        return !child.is_empty() && child != ".";
    }
    return child.starts_with(&format!("{parent}/"));
}

pub(super) fn is_same_target_root(left: &Path, right: &Path) -> bool
{
    let left = normalize_path(&left.display().to_string()).to_ascii_lowercase();
    let right = normalize_path(&right.display().to_string()).to_ascii_lowercase();
    return left == right;
}

pub(super) fn is_source_file(source: &str, entries: &[PackageEntry]) -> bool
{
    let source = normalize_path(source);
    return entries
        .iter()
        .any(|entry| !entry.is_dir && normalize_path(&entry.path) == source);
}
