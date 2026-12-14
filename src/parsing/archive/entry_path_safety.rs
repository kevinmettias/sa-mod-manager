//! Rejecting entry names Windows cannot hold safely: reserved devices, case collisions and paths that escape the target.

use super::{Path, AppError, BTreeMap, PathBuf};

/// Names Windows treats as devices, never files.
pub(super) const WINDOWS_RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6",
    "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7",
    "LPT8", "LPT9",
];

pub(super) fn ensure_contained_entry(entry_path: &str, package: &Path) -> Result<(), AppError>
{
    let normalized = entry_path.replace('\\', "/");
    let drive_qualified = normalized
        .as_bytes()
        .get(1)
        .is_some_and(|&byte| byte == b':');
    let looks_absolute =
        normalized.starts_with('/') || Path::new(&normalized).is_absolute() || drive_qualified;
    let has_parent_escape = normalized.split('/').any(|component| component == "..");
    if looks_absolute || has_parent_escape
    {
        return Err(AppError::Tool(format!(
            "{} contains an unsafe entry path '{entry_path}' that would extract outside the package; refusing to extract",
            package.display()
        )));
    }
    return Ok(());
}

/// Why a path is unsafe to materialize on Windows, if it is: an archive
/// entry, or a target a profile or patch names in the game folder.
pub(crate) fn entry_name_hazard(name: &str) -> Option<String>
{
    for component in name.replace('\\', "/").split('/')
    {
        if component.is_empty() || component == "."
        {
            continue;
        }
        if component.contains(':')
        {
            return Some(format!("`{component}` contains a colon (alternate data stream)"));
        }
        if component.ends_with(' ') || component.ends_with('.')
        {
            return Some(format!("`{component}` ends with a space or dot"));
        }
        let stem = component
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end_matches([' ', '.'])
            .to_ascii_uppercase();
        if WINDOWS_RESERVED_NAMES.contains(&stem.as_str())
        {
            return Some(format!("`{component}` uses reserved device name {stem}"));
        }
    }
    return None;
}

/// Reject reserved names and case-insensitive duplicates before extraction, so
/// two entries cannot silently overwrite each other on Windows or target a
/// device instead of a file.
pub(super) fn validate_archive_entry_paths<'a>(
    package: &Path,
    names: impl Iterator<Item = &'a str>,
) -> Result<(), AppError>
{
    // Each name already seen, case folded, and whether it named a folder.
    let mut seen: BTreeMap<String, bool> = BTreeMap::new();
    // What the operating system added is never extracted, so its names
    // (Finder's `Icon\r`, a fork's duplicate of a real name) are not checked.
    for name in names.filter(|name| !crate::reporting::is_os_metadata_path(name))
    {
        if let Some(reason) = entry_name_hazard(name)
        {
            return Err(AppError::Tool(format!(
                "{} has an unsafe entry `{name}`: {reason}; refusing to extract",
                package.display()
            )));
        }
        // The file the entry lands on: `.` and empty components are dropped
        // (`./b.txt` and `a//b.txt` are `b.txt` and `a/b.txt`), and case is
        // folded beyond ASCII, as NTFS folds `Ä`/`ä` and Cyrillic letters.
        let normalized = name.replace('\\', "/");
        let is_folder = normalized.ends_with('/');
        let key = normalized
            .split('/')
            .filter(|component| !component.is_empty() && *component != ".")
            .collect::<Vec<_>>()
            .join("/")
            .to_lowercase();
        if key.is_empty()
        {
            continue;
        }
        // Two spellings of one folder are one folder on Windows, and the
        // files inside are checked on their own; any other repeat would
        // overwrite a file.
        let earlier = seen.insert(key, is_folder);
        let both_folders = is_folder && earlier == Some(true);
        if earlier.is_some() && !both_folders
        {
            return Err(AppError::Tool(format!(
                "{} has case-colliding entries matching `{name}`; refusing to extract an ambiguous archive",
                package.display()
            )));
        }
    }
    return Ok(());
}

/// Where a zip entry named `name` extracts below the target, or `None` for a
/// name that would leave it (absolute, drive-qualified, `..`) or holds a NUL.
/// The archive's names were checked before extraction began; this guards
/// each write again, as the reader's own `enclosed_name` did.
pub(super) fn enclosed_entry_path(name: &str) -> Option<PathBuf>
{
    let normalized = name.replace('\\', "/");
    if normalized.contains('\0') || normalized.starts_with('/')
    {
        return None;
    }
    let mut path = PathBuf::new();
    for part in normalized.split('/').filter(|part| !part.is_empty() && *part != ".")
    {
        if part == ".." || part.contains(':')
        {
            return None;
        }
        path.push(part);
    }
    return Some(path);
}
