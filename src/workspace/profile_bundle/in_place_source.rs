//! Recognizing a bundle config's in-place source folder (a dev link or adopted folder) that lies outside every manager library.

use super::{PathBuf, Path};

/// A wrap check compares adjacent path components.
pub(super) const PATH_PAIR_WINDOW: usize = 2;

/// The in-place source a bundle config names (a dev link or adopted folder),
/// when that folder still exists. A file is not one: a library mod's `package`
/// is its download archive, which a run cannot read as a source tree. Nor is a
/// folder in any install's library: another install's library belongs to that
/// install, whose updates and removals would change this one.
pub(super) fn bundled_source_path(
    object: &serde_json::Map<String, serde_json::Value>,
) -> Option<PathBuf>
{
    for key in ["source_root", "package"]
    {
        let Some(value) = object.get(key).and_then(serde_json::Value::as_str) else {
            continue;
        };
        let path = PathBuf::from(value);
        if path.is_dir() && !is_in_a_manager_library(&path)
        {
            return Some(path);
        }
    }
    return None;
}

pub(super) fn is_in_a_manager_library(path: &Path) -> bool
{
    let names: Vec<String> = path
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_ascii_lowercase())
        .collect();
    return names
        .windows(PATH_PAIR_WINDOW)
        .any(|pair| pair[0] == ".sa-mod-manager" && pair[1] == "library");
}
