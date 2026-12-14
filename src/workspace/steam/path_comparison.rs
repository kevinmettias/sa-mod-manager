//! Comparing paths the way Windows and Steam spell them: ignoring case and separators.

use crate::prelude::Path;

/// Paths as the registry and Steam write them differ in separators and
/// casing; compare one canonical spelling.
pub(super) fn comparable_path(path: &str) -> String
{
    return path
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase();
}

pub(super) fn is_same_path(left: &Path, right: &Path) -> bool
{
    return left
        .to_string_lossy()
        .eq_ignore_ascii_case(&right.to_string_lossy());
}

/// Whether `path` is `folder` or lies inside it, comparing each folder name
/// without regard to case.
pub(super) fn has_ignoring_case_prefix(path: &Path, folder: &Path) -> bool
{
    let fold = |path: &Path| -> Vec<String> {
        return path
            .components()
            .map(|component| component.as_os_str().to_string_lossy().to_lowercase())
            .collect();
    };
    let path = fold(path);
    let folder = fold(folder);
    return path.len() >= folder.len() && path[..folder.len()] == folder[..];
}
