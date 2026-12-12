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
        out.push(part);
    }
    return Ok(out);
}

#[cfg(windows)]
pub(crate) fn is_reparse_point(metadata: &fs::Metadata) -> bool
{
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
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
