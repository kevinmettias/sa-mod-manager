//! Checking a 7-Zip listing for unsafe paths and over-budget totals before anything is extracted.

use super::{Path, ExtractBudget, AppError, Tool, archive_password, io, validate_archive_entry_paths, list_archive_failed_error_detail, too_many_entries_error, archive_too_large_error, ensure_contained_entry};

/// Reject a listed archive entry whose path would extract outside the target —
/// absolute, drive-qualified (`C:\…`), or containing a `..` component. This is
/// the 7-Zip-path equivalent of the native backend's `enclosed_entry_path` guard.
pub(super) struct SevenZipListingTotals
{
    pub(super) bytes: u64,
    pub(super) entries: usize,
}

/// List a `.7z`/`.rar` before extraction, enforcing the same guarantees the
/// native zip path enforces per entry: reject any entry whose path escapes the
/// target, and charge the declared uncompressed sizes and entry count against
/// the shared budget so an over-limit archive (the classic bomb) is refused
/// before `7z x` writes a single byte.
pub(super) fn seven_zip_preflight(
    seven_zip: &Path,
    package: &Path,
    budget: &ExtractBudget,
) -> Result<(), AppError>
{
    use std::io::BufRead;

    let mut child = Tool::new(seven_zip)
        .env("LC_ALL", "C") // prefer stable tool output regardless of system locale
        .arg("l")
        .arg("-slt")
        .arg("-sccUTF-8")
        .arg(format!("-p{}", archive_password().unwrap_or_default()))
        .arg("--")
        .arg(package)
        .spawn()?;

    let mut declared = SevenZipListingTotals {
        bytes: 0,
        entries: 0,
    };
    let mut listing_names: Vec<String> = Vec::new();
    // 7-Zip prints an archive-level block first (whose `Path` is the archive's
    // own, often absolute, path); real entries follow the `----------` divider.
    let mut past_header = false;
    if let Some(stdout) = child.stdout.take()
    {
        let mut reader = io::BufReader::new(stdout);
        // unbounded-loop: allow: read_until returns 0 at EOF
        loop
        {
            let mut raw = Vec::new();
            let read = reader.read_until(b'\n', &mut raw)?;
            if read == 0
            {
                break;
            }
            // 7-Zip prints legacy-encoded filenames; decode lossily so one such
            // entry does not abort the whole preflight.
            let line = String::from_utf8_lossy(&raw);
            let line = line.strip_prefix('\u{feff}').unwrap_or(&line);
            let line = line.trim_end_matches(['\r', '\n']);
            if line.starts_with("----------")
            {
                past_header = true;
                continue;
            }
            if !past_header
            {
                continue;
            }
            collect_listing_name(line, &mut listing_names);
            parse_seven_zip_listing_line(line, package, budget, &mut declared)?;
        }
    }
    validate_archive_entry_paths(package, listing_names.iter().map(String::as_str))?;
    let output = child.wait_with_output()?;
    if !output.status.success()
    {
        return Err(list_archive_failed_error_detail(package, &output.stderr));
    }

    if declared.entries > budget.remaining_entries()
    {
        return Err(too_many_entries_error(package));
    }
    if declared.bytes > budget.remaining_bytes()
    {
        return Err(archive_too_large_error(package));
    }
    // Charge the declared totals so nested archives draw down the same budget,
    // mirroring the native path's per-entry accounting.
    budget.charge(declared.bytes, declared.entries);
    return Ok(());
}

/// Collect an entry's name from a `7z l -slt` line. A folder gets a trailing
/// `/`, as a zip names its folders, once its block states it is one, so two
/// spellings of a folder are told from two spellings of a file.
pub(super) fn collect_listing_name(line: &str, names: &mut Vec<String>)
{
    if let Some(value) = strip_listing_key(line, "Path = ")
    {
        names.push(value.trim().to_string());
        return;
    }
    if !is_listing_folder_mark(line)
    {
        return;
    }
    if let Some(name) = names.last_mut()
        && !name.ends_with('/')
    {
        name.push('/');
    }
}

/// `Folder = +` (zip, rar), or a `D` among the attribute letters (7z). The
/// letters end at the first space; a hex mode after it can hold a `D` digit.
pub(super) fn is_listing_folder_mark(line: &str) -> bool
{
    if let Some(value) = strip_listing_key(line, "Folder = ")
    {
        return value.trim() == "+";
    }
    let Some(value) = strip_listing_key(line, "Attributes = ") else
    {
        return false;
    };
    let letters = value.split(' ').next().unwrap_or_default();
    return letters.contains('D');
}

pub(super) fn parse_seven_zip_listing_line(
    line: &str,
    package: &Path,
    budget: &ExtractBudget,
    declared: &mut SevenZipListingTotals,
) -> Result<(), AppError>
{
    if let Some(value) = strip_listing_key(line, "Path = ")
    {
        declared.entries = declared.entries.saturating_add(1);
        if declared.entries > budget.remaining_entries()
        {
            return Err(too_many_entries_error(package));
        }
        ensure_contained_entry(value.trim(), package)?;
        return Ok(());
    }
    if let Some(value) = strip_listing_key(line, "Size = ")
        && let Ok(size) = value.trim().parse::<u64>()
    {
        declared.bytes = declared.bytes.saturating_add(size);
    }
    return Ok(());
}

/// Strip a 7-Zip `-slt` property key case-insensitively (tolerant of casing and
/// leading-byte quirks) so listing parsing does not hinge on exact key casing.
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
