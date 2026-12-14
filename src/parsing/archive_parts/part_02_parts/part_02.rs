
fn open_zip(package: &Path) -> Result<zip::ZipArchive<fs::File>, AppError>
{
    let file = fs::File::open(package)?;
    return zip::ZipArchive::new(file)
        .map_err(|err| AppError::Tool(format!("failed to read zip {}: {err}", package.display())));
}

fn extract_zip_entry(
    archive: &mut zip::ZipArchive<fs::File>,
    idx: usize,
    context: ZipExtractContext<'_>,
) -> Result<(), AppError>
{
    context.budget.take_entry(context.package)?;
    let mut entry = archive
        .by_index(idx)
        .map_err(|err| zip_entry_error(context.package, &err))?;
    let raw_name = zip_entry_name(&entry);
    // What the operating system added (resource forks, Finder's folder icon,
    // whose name Windows cannot create) is no content: it is not extracted.
    if crate::reporting::is_os_metadata_path(&raw_name)
    {
        return Ok(());
    }
    let Some(enclosed) = enclosed_entry_path(&raw_name) else {
        // A traversal/absolute entry is dropped rather than extracted; surface
        // it so a partially-skipped archive isn't silently reported as complete.
        log_warn!("skipped unsafe zip entry path: {raw_name}");
        return Ok(());
    };
    // Skip symlink entries: materializing one would let a later entry write
    // through the link to a path outside the extraction target (zip-slip).
    if is_symlink_mode(entry.unix_mode())
    {
        log_warn!("skipped symlink zip entry: {raw_name}");
        return Ok(());
    }
    let dest = context.target.join(enclosed);
    if entry.is_dir()
    {
        fs::create_dir_all(dest)?;
        return Ok(());
    }
    if let Some(parent) = dest.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let mut out = fs::File::create(dest)?;
    // Bound the *actual* decompressed bytes (not the header-declared size) so a
    // zip bomb cannot exhaust the disk: read at most one byte past the budget,
    // then charge what was written, which fails once the limit is crossed.
    let limit = context.budget.remaining_bytes().saturating_add(1);
    let written = io::copy(&mut entry.by_ref().take(limit), &mut out)?;
    context.budget.take_bytes(written, context.package)?;
    return Ok(());
}

/// The name a native zip entry stands for, as Windows' own tools read it. A
/// name flagged UTF-8, given in Info-ZIP's Unicode path field (the reader
/// puts it in the raw name), or simply valid UTF-8 is UTF-8: Linux's zip and
/// macOS's Archive Utility write UTF-8 without setting the flag. Any other
/// name is in the code page of the machine that wrote it, which Explorer and
/// 7-Zip read as this system's OEM code page (866 on a Russian system), not
/// the CP437 the zip reader assumes.
fn zip_entry_name(entry: &zip::read::ZipFile<'_>) -> String
{
    let raw = entry.name_raw();
    if let Ok(text) = std::str::from_utf8(raw)
    {
        return text.to_string();
    }
    return crate::parsing::decode_code_page(raw, crate::parsing::OEM_CODE_PAGE)
        .unwrap_or_else(|| entry.name().to_string());
}

/// Where a zip entry named `name` extracts below the target, or `None` for a
/// name that would leave it (absolute, drive-qualified, `..`) or holds a NUL.
/// The archive's names were checked before extraction began; this guards
/// each write again, as the reader's own `enclosed_name` did.
fn enclosed_entry_path(name: &str) -> Option<PathBuf>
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

fn is_symlink_mode(mode: Option<u32>) -> bool
{
    return mode.map(|value| value & MODE_TYPE_MASK == MODE_SYMLINK)
        .unwrap_or(false);
}

fn text_from_bytes(bytes: &[u8], max_bytes: usize) -> String
{
    let end = bytes.len().min(max_bytes);
    return crate::parsing::decode_document_text(&bytes[..end]);
}

/// Every file under `root` as a program reading the tree sees it: a junction
/// or symbolic link is followed to its target, and its files are listed under
/// the link's own path. [`collect_files_recursive`] does not follow links,
/// which is what a walk that deletes or replaces files must do. A folder
/// already walked (a link back to an ancestor) is not walked again, a link
/// into one of `excluded` is not followed, and a dangling link is skipped.
pub(crate) fn collect_files_following_links(root: &Path, excluded: &[PathBuf]) -> Result<Vec<PathBuf>, AppError>
{
    // A single file is a one-file tree, as for `collect_files_recursive`.
    if root.is_file()
    {
        return Ok(vec![root.to_path_buf()]);
    }
    let mut walk = LinkFollowingWalk {
        excluded: excluded.iter().filter_map(|path| fs::canonicalize(path).ok()).collect(),
        visited: BTreeSet::new(),
        files: Vec::new(),
    };
    walk_following_links(root, &mut walk)?;
    walk.files.sort();
    return Ok(walk.files);
}

/// What a link-following walk has seen and found so far.
struct LinkFollowingWalk
{
    excluded: Vec<PathBuf>,
    visited: BTreeSet<PathBuf>,
    files: Vec<PathBuf>,
}

fn walk_following_links(dir: &Path, walk: &mut LinkFollowingWalk) -> Result<(), AppError>
{
    let Ok(canonical) = fs::canonicalize(dir) else {
        return Ok(());
    };
    let excluded = walk.excluded.iter().any(|folder| canonical.starts_with(folder));
    if excluded || !walk.visited.insert(canonical)
    {
        return Ok(());
    }
    for entry in fs::read_dir(dir)?
    {
        let path = entry?.path();
        // `fs::metadata` follows a link; a dangling one has none.
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if metadata.is_dir()
        {
            walk_following_links(&path, walk)?;
        }
        else if metadata.is_file()
        {
            walk.files.push(path);
        }
    }
    return Ok(());
}

fn collect_files_recursive_inner(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), AppError>
{
    for entry in fs::read_dir(dir)?
    {
        let entry = entry?;
        let path = entry.path();
        let metadata = entry.metadata()?;
        if metadata.is_dir()
        {
            collect_files_recursive_inner(&path, files)?;
        }
        else if metadata.is_file()
        {
            files.push(path);
        }
    }
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use zip::write::SimpleFileOptions;
    use crate::prelude::FixtureValue;
/// Fixture values: the archive under judgment is what these name.
const SAMPLE_READ_LIMIT: usize = 1024;
const SAMPLE_PAYLOAD_BYTES: usize = 64;
const SAMPLE_BUDGET_BYTES: u64 = 16;
const SAMPLE_BUDGET_ENTRIES: usize = 100;
const SAMPLE_LARGE_BUDGET_BYTES: u64 = 1 << 20;
const MODE_SYMLINK: u32 = 0o120777;
const MODE_REGULAR: u32 = 0o100644;
const MODE_DIRECTORY: u32 = 0o040755;
const SAMPLE_ZIP_METHOD: u16 = 9;
const ZIP_LOCAL_HEADER_SIGNATURE: u32 = 0x0403_4b50;
const ZIP_CENTRAL_HEADER_SIGNATURE: u32 = 0x0201_4b50;
const ZIP_END_SIGNATURE: u32 = 0x0605_4b50;
const ZIP_VERSION: u16 = 20;

    include!("../part_02_tests_01.rs");
}
