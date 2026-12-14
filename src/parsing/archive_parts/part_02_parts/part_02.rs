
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

fn is_symlink_mode(mode: Option<u32>) -> bool
{
    return mode.map(|value| value & MODE_TYPE_MASK == MODE_SYMLINK)
        .unwrap_or(false);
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
    return decode_code_page(raw, OEM_CODE_PAGE).unwrap_or_else(|| entry.name().to_string());
}

/// `CP_OEMCP`: the system's OEM code page, the one DOS-era archivers wrote.
const OEM_CODE_PAGE: u32 = 1;

/// `raw` decoded from Windows code page `code_page`; `None` when the bytes
/// are not valid in it.
#[cfg(windows)]
fn decode_code_page(raw: &[u8], code_page: u32) -> Option<String>
{
    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn MultiByteToWideChar(
            code_page: u32,
            flags: u32,
            source: *const u8,
            source_length: i32,
            wide: *mut u16,
            wide_length: i32,
        ) -> i32;
    }

    let length = i32::try_from(raw.len()).ok()?;
    if length == 0
    {
        return Some(String::new());
    }
    // SAFETY: `raw` is a live slice of `length` bytes; a null output buffer of length 0 asks only for the needed size, and a failure returns 0, which is checked.
    let needed = unsafe { MultiByteToWideChar(code_page, MB_ERR_INVALID_CHARS, raw.as_ptr(), length, std::ptr::null_mut(), 0) };
    let capacity = usize::try_from(needed).ok().filter(|capacity| *capacity > 0)?;
    let mut wide = vec![0u16; capacity];
    // SAFETY: `wide` is a live buffer of exactly `needed` u16s, the size the first call reported for the same input; a failure returns 0, which is checked.
    let written = unsafe { MultiByteToWideChar(code_page, MB_ERR_INVALID_CHARS, raw.as_ptr(), length, wide.as_mut_ptr(), needed) };
    let written = usize::try_from(written).ok().filter(|written| *written > 0)?;
    wide.truncate(written);
    return String::from_utf16(&wide).ok();
}

/// Off Windows there is no system code page to read by; the caller keeps the
/// zip reader's own reading.
#[cfg(not(windows))]
fn decode_code_page(_raw: &[u8], _code_page: u32) -> Option<String>
{
    return None;
}

/// `MB_ERR_INVALID_CHARS`: fail on a byte the code page does not define.
#[cfg(windows)]
const MB_ERR_INVALID_CHARS: u32 = 0x8;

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

fn text_from_bytes(bytes: &[u8], max_bytes: usize) -> String
{
    let end = bytes.len().min(max_bytes);
    return decode_text_with_encoding(&bytes[..end]).text;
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
