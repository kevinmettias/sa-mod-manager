// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// How many sample paths an error message lists.
const SAMPLE_LIMIT: usize = 5;

pub(crate) fn path_from_package_root(source_root: &str) -> Result<PathBuf, AppError>
{
    let normalized = normalize_path(source_root);
    if normalized == "."
    {
        return Ok(PathBuf::new());
    }
    let mut out = PathBuf::new();
    for part in normalized.split('/')
    {
        if part.is_empty() || part == "."
        {
            continue;
        }
        if part == ".." || part.contains(':')
        {
            return Err(AppError::Usage(format!(
                "unsafe source root: {source_root}"
            )));
        }
        // A device name or a trailing dot or space is a name Windows reads
        // differently from how an extended-length path creates it: the game
        // cannot open such a folder, nor Explorer remove it.
        if let Some(hazard) = super::archive::entry_name_hazard(part)
        {
            return Err(AppError::Usage(format!(
                "unsafe path {source_root}: {hazard}"
            )));
        }
        out.push(part);
    }
    return Ok(out);
}

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
#[cfg(windows)]
pub(crate) fn is_reparse_point(metadata: &fs::Metadata) -> bool
{
    use std::os::windows::fs::MetadataExt;
    return metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0;
}

#[cfg(not(windows))]
pub(crate) fn is_reparse_point(metadata: &fs::Metadata) -> bool
{
    return metadata.file_type().is_symlink();
}

/// Every symlink/junction/reparse point under `root` (including `root` itself).
/// Traversal stops at a reparse point rather than following it.
pub(crate) fn find_reparse_points(root: &Path) -> Result<Vec<PathBuf>, AppError>
{
    let metadata = match fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(AppError::from(err).context(format!("inspect {}", root.display()))),
    };
    if is_reparse_point(&metadata)
    {
        return Ok(vec![root.to_path_buf()]);
    }
    let mut found = Vec::new();
    if metadata.is_dir()
    {
        collect_reparse_points(root, &mut found)?;
    }
    return Ok(found);
}

fn collect_reparse_points(root: &Path, found: &mut Vec<PathBuf>) -> Result<(), AppError>
{
    let entries = fs::read_dir(root)
        .with_context(|| format!("read directory {}", root.display()))?;
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let path = entry.path();
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(_) => continue,
        };
        if is_reparse_point(&metadata)
        {
            found.push(path);
            continue;
        }
        if metadata.is_dir()
        {
            collect_reparse_points(&path, found)?;
        }
    }
    return Ok(());
}

/// Refuse a source tree containing links, so a mod folder cannot make a copy
/// read from (or write through) a path outside its own tree.
pub(crate) fn ensure_no_reparse_points(root: &Path) -> Result<(), AppError>
{
    let found = find_reparse_points(root)?;
    if found.is_empty()
    {
        return Ok(());
    }
    return Err(AppError::Usage(format!(
        "{} contains {} symlink/junction/reparse point(s); refusing to copy an escaping tree: {}",
        root.display(),
        found.len(),
        found
            .iter()
            .take(SAMPLE_LIMIT)
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    )));
}

pub(crate) fn ensure_destination_allowed(game_root: &Path, dest: &Path) -> Result<(), AppError>
{
    let game_root = game_root.canonicalize()?;
    let parent = dest
        .parent()
        .ok_or_else(|| AppError::Usage(format!("destination has no parent: {}", dest.display())))?;
    let existing_parent = nearest_existing_parent(parent)?;
    let canonical_parent = existing_parent.canonicalize()?;
    if !canonical_parent.starts_with(&game_root)
    {
        return Err(AppError::Usage(format!(
            "destination escapes game root: {}",
            dest.display()
        )));
    }
    return Ok(());
}

fn nearest_existing_parent(path: &Path) -> Result<PathBuf, AppError>
{
    let mut current = path.to_path_buf();
    while !current.exists()
    {
        if !current.pop()
        {
            return Err(AppError::Usage(format!(
                "no existing parent for {}",
                path.display()
            )));
        }
    }
    return Ok(current);
}

pub(crate) fn backup_relative_for_destination(
    game_root: &Path,
    destination: &Path,
) -> Result<PathBuf, AppError>
{
    let relative_path = destination.strip_prefix(game_root).map_err(|err| {
        AppError::Usage(format!(
            "destination is not below game root: {} ({err})",
            destination.display()
        ))
    })?;
    return Ok(relative_path.to_path_buf());
}

#[cfg(test)]
mod tests
{
    use super::*;




    #[test]
    fn a_game_path_naming_a_device_or_ending_in_a_dot_is_refused()
    {
        // A root or patch target is checked with this rule when it is set
        // and again when a run deploys it. It refused only `..` and drives:
        // `AUX` or `plugins.` were accepted, and the run created a folder
        // Windows names a device, or strips the dot from, which the game
        // cannot open and Explorer cannot delete. An archive entry with such
        // a name was already refused.
        for unsafe_path in a_game_path_naming_a_device_or_ending_in_a_dot_is_refused_cases()
        {
            assert!(path_from_package_root(unsafe_path).is_err(), "{unsafe_path} is refused");
        }
        for safe_path in a_game_path_naming_a_device_or_ending_in_a_dot_is_refused_cases_2()
        {
            assert!(path_from_package_root(safe_path).is_ok(), "{safe_path} is accepted");
        }
    }


    /// Cases for `a_game_path_naming_a_device_or_ending_in_a_dot_is_refused`, declared apart from the logic that reads them.
    fn a_game_path_naming_a_device_or_ending_in_a_dot_is_refused_cases() -> Vec<&'static str>
    {
        return vec!["AUX", "modloader/aux.ini", "COM1/x.asi", "plugins.", "my mod /x.asi"];
    }

    /// Cases for `a_game_path_naming_a_device_or_ending_in_a_dot_is_refused`, declared apart from the logic that reads them.
    fn a_game_path_naming_a_device_or_ending_in_a_dot_is_refused_cases_2() -> Vec<&'static str>
    {
        return vec![".", "modloader/aux_data/x.asi", "data/handling.cfg", "./cleo"];
    }
}
