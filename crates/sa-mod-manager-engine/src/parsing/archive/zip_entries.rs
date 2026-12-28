//! Opening a native zip and listing, naming and finding its entries.

use super::{Path, PackageEntry, AppError, archive_backend, ArchiveBackend, fs, MAX_EXTRACT_ENTRIES, too_many_entries_error};

pub(crate) fn list_archive_entries_native(
    package: &Path,
) -> Result<Option<Vec<PackageEntry>>, AppError>
{
    if archive_backend(package) != ArchiveBackend::NativeZip
    {
        return Ok(None);
    }
    let file = fs::File::open(package)?;
    let mut archive = match zip::ZipArchive::new(file)
    {
        Ok(archive) => archive,
        // A zip feature the native reader does not implement (an uncommon
        // compression method): the caller falls back to the 7-Zip listing.
        Err(zip::result::ZipError::UnsupportedArchive(_)) => return Ok(None),
        Err(err) => return Err(unreadable_zip(package, &err)),
    };
    // A zip central directory can claim any number of entries; bound how many we
    // enumerate so a hostile archive cannot grow this vector without limit.
    if archive.len() > MAX_EXTRACT_ENTRIES
    {
        return Err(too_many_entries_error(package));
    }
    let mut entries = Vec::new();
    for idx in 0..archive.len()
    {
        let file = match archive.by_index(idx)
        {
            Ok(file) => file,
            Err(zip::result::ZipError::UnsupportedArchive(_)) => return Ok(None),
            Err(err) => return Err(zip_entry_error(package, &err)),
        };
        let path = zip_entry_name(&file).replace('\\', "/");
        if path.is_empty()
        {
            continue;
        }
        entries.push(PackageEntry {
            path,
            size: file.size(),
            is_dir: file.is_dir(),
        });
    }
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(Some(entries));
}

pub(super) fn zip_entry_error(package: &Path, err: &zip::result::ZipError) -> AppError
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

/// The index of the zip entry the listing reports as `listed_path`. Listings
/// normalize separators to `/`, but some writers (Windows PowerShell 5.1
/// `Compress-Archive`) store `\`, and `ZipArchive::by_name` matches the raw
/// stored name exactly; without this a listed file could not be read. A name
/// beyond ASCII is listed as [`zip_entry_name`] reads it, which can differ
/// from the reader's own decoding, so it is matched the same way.
pub(super) fn zip_entry_index<Reader: std::io::Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<Reader>,
    listed_path: &str,
) -> Option<usize>
{
    if !listed_path.is_ascii()
    {
        return (0..archive.len()).find(|&index| {
            archive
                .by_index_raw(index)
                .is_ok_and(|entry| zip_entry_name(&entry).replace('\\', "/") == listed_path)
        });
    }
    if let Some(index) = archive.index_for_name(listed_path)
    {
        return Some(index);
    }
    return (0..archive.len()).find(|&index| {
        archive
            .name_for_index(index)
            .is_some_and(|name| name.replace('\\', "/") == listed_path)
    });
}

pub(super) fn open_zip(package: &Path) -> Result<zip::ZipArchive<fs::File>, AppError>
{
    let file = fs::File::open(package)?;
    return zip::ZipArchive::new(file).map_err(|err| return unreadable_zip(package, &err));
}

/// Why a zip cannot be opened. Its table of files stands at the end, so one without
/// it was cut off, or is something else under this name.
fn unreadable_zip(package: &Path, err: &zip::result::ZipError) -> AppError
{
    let name = package.display();
    return AppError::Tool(match err
    {
        zip::result::ZipError::InvalidArchive(_) =>
        {
            format!("{name} is damaged, or was not downloaded completely; download it again ({err})")
        }
        _ => format!("failed to read zip {name}: {err}"),
    });
}

/// The name a native zip entry stands for, as Windows' own tools read it. A
/// name flagged UTF-8, given in Info-ZIP's Unicode path field (the reader
/// puts it in the raw name), or simply valid UTF-8 is UTF-8: Linux's zip and
/// macOS's Archive Utility write UTF-8 without setting the flag. Any other
/// name is in the code page of the machine that wrote it, which Explorer and
/// 7-Zip read as this system's OEM code page (866 on a Russian system), not
/// the CP437 the zip reader assumes.
pub(super) fn zip_entry_name(entry: &zip::read::ZipFile<'_>) -> String
{
    let raw = entry.name_raw();
    if let Ok(text) = std::str::from_utf8(raw)
    {
        return text.to_string();
    }
    return crate::parsing::decode_code_page(raw, crate::parsing::OEM_CODE_PAGE)
        .unwrap_or_else(|| entry.name().to_string());
}
