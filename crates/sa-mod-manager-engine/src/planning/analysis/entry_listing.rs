//! Lists a package's entries from a folder or an archive listing, the folders those entries imply, and whether a path lies under a source folder.

use crate::prelude::{
    AppError, ArchiveEntryFields, BTreeSet, PackageEntry, Path, Tool, archive_password, find_seven_zip, fs,
    list_archive_entries_native, list_archive_failed_error_detail, missing_7zip_error_for_package, normalize_path,
};

/// The package's entries, without what the operating system added to it
/// (`__MACOSX/` resource forks, Finder and Explorer folder metadata): planned,
/// they became install roots of their own.
pub(super) fn package_entries(package: &Path) -> Result<Vec<PackageEntry>, AppError>
{
    let entries = if package.is_dir()
    {
        list_folder_entries(package)?
    }
    else
    {
        list_archive_entries(package)?
    };
    return Ok(entries
        .into_iter()
        .filter(|entry| !crate::reporting::is_os_metadata_path(&entry.path))
        .collect());
}

pub(super) fn list_folder_entries(root: &Path) -> Result<Vec<PackageEntry>, AppError>
{
    let mut entries = Vec::new();
    list_folder_entries_inner(root, root, &mut entries)?;
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(entries);
}

/// Cap on how many entries we enumerate from one archive listing. Matches the
/// extraction entry cap: a listing bigger than what we would ever extract is
/// hostile, and building the entry vector unbounded would let it dictate memory.
pub(super) const MAX_LISTED_ENTRIES: usize = 500_000;

pub(super) fn list_archive_entries(package: &Path) -> Result<Vec<PackageEntry>, AppError>
{
    if let Some(entries) = list_archive_entries_native(package)?
    {
        return Ok(entries);
    }
    let mut entries = Vec::new();
    let mut fields = ArchiveEntryFields::default();

    // Parse the `7z l -slt` output as it streams, so we never buffer the whole
    // listing (which is O(entries)) — only one line plus the entry list we build,
    // and that list is bounded by MAX_LISTED_ENTRIES.
    stream_archive_listing(package, |line| {
        parse_archive_listing_line(line, &mut fields, &mut entries);
        if entries.len() > MAX_LISTED_ENTRIES
        {
            return Err(list_archive_failed_error_detail(
                package,
                b"archive lists more entries than the manager will enumerate",
            ));
        }
        Ok(())
    })?;

    fields.flush_into(&mut entries);

    entries.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(entries);
}

pub(super) fn stream_archive_listing(
    package: &Path,
    mut on_line: impl FnMut(&str) -> Result<(), AppError>,
) -> Result<(), AppError>
{
    use std::io::BufRead;

    let seven_zip = find_seven_zip().ok_or_else(|| missing_7zip_error_for_package(package))?;
    let mut child = Tool::new(seven_zip)
        .env("LC_ALL", "C") // prefer stable tool output regardless of system locale
        .arg("l")
        .arg("-slt")
        .arg("-sccUTF-8")
        .arg(format!("-p{}", archive_password().unwrap_or_default()))
        .arg("--")
        .arg(package)
        .spawn()?;
    if let Some(stdout) = child.stdout.take()
    {
        let mut reader = std::io::BufReader::new(stdout);
        // unbounded-loop: allow: read_until returns 0 at EOF
        loop
        {
            let mut raw = Vec::new();
            let read = reader.read_until(b'\n', &mut raw)?;
            if read == 0
            {
                break;
            }
            // 7-Zip prints filenames in the console code page, so a legacy
            // archive can emit non-UTF-8 bytes that `lines()` rejects outright.
            // Decode lossily: a mangled name is still a name we can classify.
            let line = String::from_utf8_lossy(&raw);
            let line = line.strip_prefix('\u{feff}').unwrap_or(&line);
            on_line(line.trim_end_matches(['\r', '\n']))?;
        }
    }
    // `wait_with_output` drains the remaining (small) stderr so a genuine 7-Zip
    // failure reports its own reason instead of a bare generic message.
    let output = child.wait_with_output()?;
    if !output.status.success()
    {
        return Err(list_archive_failed_error_detail(package, &output.stderr));
    }
    return Ok(());
}

pub(super) fn parse_archive_listing_line(
    line: &str,
    fields: &mut ArchiveEntryFields,
    entries: &mut Vec<PackageEntry>,
)
{
    // `7z l -slt` first describes the archive itself (its `Path =` is the path
    // it was given, relative when the caller passed a relative path); entries
    // follow the `----------` separator. The preflight parser skips the header
    // the same way.
    if line.starts_with("----------")
    {
        fields.past_header = true;
        return;
    }
    if !fields.past_header
    {
        return;
    }
    if let Some(value) = strip_listing_key(line, "Path = ")
    {
        fields.flush_into(entries);
        fields.path = Some(value.trim().replace('\\', "/"));
        fields.size = 0;
        fields.is_dir = false;
    }
    else if let Some(value) = strip_listing_key(line, "Size = ")
    {
        fields.size = value.trim().parse().unwrap_or(0);
    }
    else if let Some(value) = strip_listing_key(line, "Folder = ")
    {
        // 7-Zip marks directory entries with `Folder = +`, independent of the
        // localized attribute string.
        if value.trim() == "+"
        {
            fields.is_dir = true;
        }
    }
    else if let Some(value) = strip_listing_key(line, "Attributes = ")
    {
        if value.contains('D')
        {
            fields.is_dir = true;
        }
    }
}

/// Strip a 7-Zip `-slt` property key case-insensitively, tolerant of encoding
/// quirks, so listing parsing does not depend on the exact key casing.
pub(super) fn strip_listing_key<'a>(line: &'a str, key: &str) -> Option<&'a str>
{
    let head = line.get(..key.len())?;
    return if head.eq_ignore_ascii_case(key)
    {
        Some(&line[key.len()..])
    }
    else
    {
        None
    };
}

/// Every folder in the package, including folders implied only by a file's
/// path (a zip need not store directory entries).
pub(super) fn package_folder_paths(entries: &[PackageEntry]) -> BTreeSet<String>
{
    let mut folders = BTreeSet::new();
    for entry in entries
    {
        let path = normalize_path(&entry.path);
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let folder_count = if entry.is_dir
        {
            parts.len()
        }
        else
        {
            parts.len().saturating_sub(1)
        };
        for end in 1..=folder_count
        {
            let Some(prefix) = parts.get(..end) else {
                break;
            };
            folders.insert(prefix.join("/"));
        }
    }
    return folders;
}

pub(super) fn is_path_under_source(path: &str, source: &str) -> bool
{
    let path = path.to_ascii_lowercase();
    let source = source.to_ascii_lowercase();
    return path == source || path.starts_with(&format!("{source}/"));
}

pub(super) fn list_folder_entries_inner(
    root: &Path,
    dir: &Path,
    entries: &mut Vec<PackageEntry>,
) -> Result<(), AppError>
{
    for entry in fs::read_dir(dir)?
    {
        let entry = entry?;
        // Recording every entry is the loop's job; only a directory needs to be
        // descended into, and `entry.path()` gives that path without a binding.
        push_folder_entry(root, &entry, entries)?;
        let metadata = entry.metadata()?;
        if metadata.is_dir()
        {
            list_folder_entries_inner(root, &entry.path(), entries)?;
        }
    }
    return Ok(());
}

pub(super) fn push_folder_entry(
    root: &Path,
    entry: &fs::DirEntry,
    entries: &mut Vec<PackageEntry>,
) -> Result<(), AppError>
{
    let path = entry.path();
    let metadata = entry.metadata()?;
    let package_entry = package_entry_from_folder(root, &path, &metadata);
    entries.push(package_entry);
    return Ok(());
}

pub(super) fn package_entry_from_folder(root: &Path, path: &Path, metadata: &fs::Metadata) -> PackageEntry
{
    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    let size = if metadata.is_file() {
        metadata.len()
    } else {
        0
    };
    return PackageEntry {
        path: rel,
        size,
        is_dir: metadata.is_dir(),
    };
}
