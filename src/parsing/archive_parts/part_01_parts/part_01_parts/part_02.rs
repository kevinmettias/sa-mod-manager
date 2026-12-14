/// Binary variant of [`read_package_text_file`] for formats that must not be
/// decoded as text (plugin headers, save metadata tables).
pub(crate) fn read_package_bytes_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<Vec<u8>>, AppError>
{
    if package.is_dir()
    {
        return read_folder_bytes_file(package, entry_path, max_bytes);
    }
    if archive_backend(package) == ArchiveBackend::NativeZip
    {
        return read_zip_bytes_file(package, entry_path, max_bytes);
    }
    return read_external_archive_bytes_file(package, entry_path, max_bytes);
}

/// Reject a listed archive entry whose path would extract outside the target —
/// absolute, drive-qualified (`C:\…`), or containing a `..` component. This is
/// the 7-Zip-path equivalent of the native backend's `enclosed_entry_path` guard.
struct SevenZipListingTotals
{
    bytes: u64,
    entries: usize,
}

pub(crate) fn missing_7zip_error_for_package(package: &Path) -> AppError
{
    return AppError::Tool(seven_zip_missing_message(&package.display().to_string()));
}

/// Build a "7-Zip failed to list" error, keeping 7-Zip's own reason (from its
/// stderr) so a corrupt archive is diagnosable instead of collapsing to a
/// generic line. Pass an empty slice when no stderr was captured.
pub(crate) fn list_archive_failed_error_detail(package: &Path, stderr: &[u8]) -> AppError
{
    return AppError::Tool(format!(
        "7-Zip failed to list {}{}",
        package.display(),
        stderr_snippet(&String::from_utf8_lossy(stderr))
    ));
}

/// A compact, single-line tail of a tool's stderr for use in an error message:
/// the last non-empty line, length-capped, so we keep the diagnostic without
/// dumping a multi-line banner.
fn stderr_snippet(text: &str) -> String
{
    return match text.lines().rev().find(|line| !line.trim().is_empty())
    {
        Some(line) => {
            let capped: String = line.trim().chars().take(MAX_LINE_CHARS).collect();
            format!(": {capped}")
        }
        None => String::new(),
    };
}

/// Copy everything `source` shows into `target`, a self-contained copy: a
/// folder reached through a junction or link is copied as a real folder
/// (the library, the trash and a save snapshot must not depend on a link
/// staying in place). Nothing is deleted, so following links is safe here.
pub(crate) fn copy_tree_contents(source: &Path, target: &Path) -> Result<(), AppError>
{
    fs::create_dir_all(target)?;
    let files = collect_files_following_links(source, &[])?;
    for file in files
    {
        let rel = file.strip_prefix(source).unwrap_or(&file);
        let dest = target.join(rel);
        if let Some(parent) = dest.parent()
        {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&file, &dest)?;
    }
    return Ok(());
}

pub(crate) fn collect_files_recursive(root: &Path) -> Result<Vec<PathBuf>, AppError>
{
    // An install root may name a single file (e.g. a root-level `.asi` such as
    // Spread Fix) rather than a directory. Treat it as a one-file tree instead
    // of letting `read_dir` fail with Windows' cryptic `os error 267`.
    if root.is_file()
    {
        return Ok(vec![root.to_path_buf()]);
    }
    let mut files = Vec::new();
    collect_files_recursive_inner(root, &mut files)?;
    files.sort();
    return Ok(files);
}

fn zip_entry_error(package: &Path, err: &zip::result::ZipError) -> AppError
{
    let text = err.to_string();
    if text.to_ascii_lowercase().contains("password")
    {
        return AppError::Tool(format!(
            "{} contains an encrypted entry, which is not supported: {text}",
            package.display()
        ));
    }
    return AppError::Tool(format!("failed to read zip entry: {text}"));
}

fn extract_archive_raw(
    package: &Path,
    target: &Path,
    budget: &mut ExtractBudget,
) -> Result<(), AppError>
{
    return match archive_backend(package)
    {
        ArchiveBackend::NativeZip => extract_zip_to_directory(package, target, budget),
        ArchiveBackend::SevenZip => extract_with_seven_zip(package, target, budget),
    };
}

/// Whether moving `from`'s tree into `into` would replace anything: a file
/// meeting an existing entry, or a directory meeting an existing file.
fn merge_would_overwrite(from: &Path, into: &Path) -> Result<bool, AppError>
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
fn merge_directory_into(from: &Path, into: &Path) -> Result<(), AppError>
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
