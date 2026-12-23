//! Unpacking archives a package carries inside it, merged into their folder or kept apart when they would overwrite.

use super::{Path, ExtractBudget, AppError, BTreeMap, PathBuf, extract_archive_raw, fs, collect_files_recursive, package_extension, ErrorContext};

/// A clashing archive entry name is first suffixed with two; line previews cap
/// at 200 characters.
pub(super) const FIRST_SUFFIX: u32 = 2;

pub(super) fn extract_nested_archives(root: &Path, budget: &mut ExtractBudget) -> Result<(), AppError>
{
    // Each pass unpacks one layer of nesting and removes the consumed archive;
    // a following pass then finds anything the previous layer revealed.
    //
    // A lone inner archive (the common `Mod v1.zip` wrapping `Mod.7z`) is
    // merged into its parent directory. Merging is only safe when nothing is
    // overwritten: sibling archives are usually alternatives with the same
    // paths (`HD.zip`, `SD.zip`), and an inner file can share a name with one
    // of the outer package's own. So every archive is first extracted into a
    // private folder; it is merged up only when it is alone in its directory
    // and no file of it already exists there, and is otherwise kept in a
    // folder named after it, where option detection offers the choice.
    for _ in 0..MAX_NESTED_DEPTH
    {
        let inner = find_inner_archives(root)?;
        if inner.is_empty()
        {
            break;
        }
        let parent_of = |archive: &Path| {
            return archive
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| root.to_path_buf());
        };
        let mut per_parent: BTreeMap<PathBuf, usize> = BTreeMap::new();
        for archive in &inner
        {
            let count = per_parent.entry(parent_of(archive)).or_default();
            *count = count.saturating_add(1);
        }
        for archive in inner
        {
            let parent = parent_of(&archive);
            let stem = archive
                .file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
                .unwrap_or_else(|| "nested".to_string());
            let staging = unique_child(&parent, &format!(".nested-{stem}"));
            extract_archive_raw(&archive, &staging, budget)?;
            fs::remove_file(&archive)?;
            let lone = per_parent.get(&parent).copied().unwrap_or(0) == 1;
            if lone && !merge_would_overwrite(&staging, &parent)?
            {
                merge_directory_into(&staging, &parent)?;
            }
            else
            {
                let unique_child_value = unique_child(&parent, &stem);
                fs::rename(&staging, unique_child_value)?;
            }
        }
    }
    return Ok(());
}

pub(super) fn find_inner_archives(root: &Path) -> Result<Vec<PathBuf>, AppError>
{
    let mut archives = Vec::new();
    for file in collect_files_recursive(root)?
    {
        // A resource fork Finder wrote for an archive (`__MACOSX/._x.zip`)
        // carries the archive's name but is no archive.
        let relative = file.strip_prefix(root).unwrap_or(&file);
        if crate::reporting::is_os_metadata_path(&relative.to_string_lossy())
        {
            continue;
        }
        if let Some(ext) = package_extension(&file)
        {
            if NESTED_ARCHIVE_EXTENSIONS.contains(&ext.as_str())
            {
                archives.push(file);
            }
        }
    }
    return Ok(archives);
}

/// `parent/name`, or `parent/name-2`, `-3`... when that is taken.
pub(super) fn unique_child(parent: &Path, name: &str) -> PathBuf
{
    let mut candidate = parent.join(name);
    let mut suffix = FIRST_SUFFIX;
    while candidate.exists()
    {
        candidate = parent.join(format!("{name}-{suffix}"));
        suffix = suffix.saturating_add(1);
    }
    return candidate;
}

/// Whether a package entry path names an archive the manager can inspect.
pub(crate) fn is_nested_archive_entry(path: &str) -> bool
{
    return package_extension(Path::new(path))
        .map(|ext| NESTED_ARCHIVE_EXTENSIONS.contains(&ext.as_str()))
        .unwrap_or(false);
}

/// Whether moving `from`'s tree into `into` would replace anything: a file
/// meeting an existing entry, or a directory meeting an existing file.
pub(super) fn merge_would_overwrite(from: &Path, into: &Path) -> Result<bool, AppError>
{
    for entry in fs::read_dir(from)?
    {
        let entry = entry?;
        let destination = into.join(entry.file_name());
        if !destination.exists()
        {
            continue;
        }
        if entry.file_type()?.is_dir() && destination.is_dir()
        {
            if merge_would_overwrite(&entry.path(), &destination)?
            {
                return Ok(true);
            }
            continue;
        }
        return Ok(true);
    }
    return Ok(false);
}

/// Move `from`'s tree into `into` (checked first by [`merge_would_overwrite`])
/// and remove the emptied `from`.
pub(super) fn merge_directory_into(from: &Path, into: &Path) -> Result<(), AppError>
{
    fs::create_dir_all(into)?;
    for entry in fs::read_dir(from)?
    {
        let entry = entry?;
        let source = entry.path();
        let destination = into.join(entry.file_name());
        if entry.file_type()?.is_dir() && destination.is_dir()
        {
            merge_directory_into(&source, &destination)?;
        }
        else
        {
            fs::rename(&source, &destination)
                .with_context(|| format!("move {} to {}", source.display(), destination.display()))?;
        }
    }
    fs::remove_dir(from).with_context(|| format!("remove {}", from.display()))?;
    return Ok(());
}

pub(super) const MAX_NESTED_DEPTH: usize = 3;

// extension-vocabulary: allow: generic archive container formats the host unpacks itself
pub(super) const NESTED_ARCHIVE_EXTENSIONS: [&str; 3] = ["zip", "7z", "rar"];
