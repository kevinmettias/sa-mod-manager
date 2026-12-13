
fn extract_with_seven_zip(
    package: &Path,
    target: &Path,
    budget: &ExtractBudget,
) -> Result<(), AppError>
{
    let seven_zip = find_seven_zip().ok_or_else(|| missing_7zip_error_for_package(package))?;
    // The external extractor gives no per-entry hook, so the containment and
    // zip-bomb guarantees the native path enforces inline are made here from the
    // archive listing *before* `7z x` writes anything: reject path-traversal
    // entries and charge declared sizes against the shared budget so a classic
    // decompression bomb is refused before it ever reaches disk.
    seven_zip_preflight(&seven_zip, package, budget)?;
    fs::create_dir_all(target)?;
    let output = Tool::new(&seven_zip)
        .env("LC_ALL", "C") // prefer stable, English tool messages regardless of system locale
        .arg("x")
        .arg("-y")
        .arg(format!("-o{}", target.display()))
        .arg(format!("-p{}", archive_password().unwrap_or_default()))
        .arg("--")
        .arg(package)
        .output()?;
    if !output.status.success()
    {
        return Err(seven_zip_extract_error(package, &output.stderr));
    }
    reject_reparse_points(target)?;
    return Ok(());
}

/// List a `.7z`/`.rar` before extraction, enforcing the same guarantees the
/// native zip path enforces per entry: reject any entry whose path escapes the
/// target, and charge the declared uncompressed sizes and entry count against
/// the shared budget so an over-limit archive (the classic bomb) is refused
/// before `7z x` writes a single byte.
fn seven_zip_preflight(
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
fn collect_listing_name(line: &str, names: &mut Vec<String>)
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
fn is_listing_folder_mark(line: &str) -> bool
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

/// Names Windows treats as devices, never files.
const WINDOWS_RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6",
    "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7",
    "LPT8", "LPT9",
];

fn parse_seven_zip_listing_line(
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

fn ensure_contained_entry(entry_path: &str, package: &Path) -> Result<(), AppError>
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

fn seven_zip_extract_error(package: &Path, stderr: &[u8]) -> AppError
{
    let text = String::from_utf8_lossy(stderr);
    let lower = text.to_ascii_lowercase();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if lower.contains("wrong password") || lower.contains("password") || lower.contains("encrypted")
    {
        let guidance = if archive_password().is_some()
        {
            "the supplied password did not open it; check --password-file or --password-env"
        }
        else
        {
            "re-run with --password-file <path> or --password-env <VAR> (the password is never stored)"
        };
        return AppError::Tool(format!(
            "7-Zip could not extract {}: it is password-protected ({guidance})",
            package.display()
        ));
    }
    // Keep 7-Zip's own reason instead of collapsing every failure to a generic
    // line, so a genuinely corrupt archive is diagnosable.
    return AppError::Tool(format!(
        "7-Zip failed to extract {}{}",
        package.display(),
        stderr_snippet(&text)
    ));
}

/// 7-Zip has no per-entry hook for symlinks/reparse points. After extraction,
/// reject and remove any link entry so a hostile archive cannot make later
/// manager writes escape the game folder.
fn reject_reparse_points(root: &Path) -> Result<(), AppError>
{
    let found = find_reparse_points(root)?;
    if found.is_empty()
    {
        return Ok(());
    }
    for path in &found
    {
        if path.is_dir()
        {
            let _ = fs::remove_dir_all(path);
        }
        else
        {
            let _ = fs::remove_file(path);
        }
    }
    return Err(AppError::Tool(format!(
        "archive extracted {} reparse point(s) (symlink/junction); removed them and refused the package: {}",
        found.len(),
        found
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    )));
}

fn validate_native_zip_entries(package: &Path) -> Result<(), AppError>
{
    let mut archive = open_zip(package)?;
    let count = archive.len();
    let mut names = Vec::new();
    for index in 0..count
    {
        let entry = archive
            .by_index(index)
            .map_err(|err| zip_entry_error(package, &err))?;
        names.push(entry.name().to_string());
    }
    return validate_archive_entry_paths(package, names.iter().map(String::as_str));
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
fn validate_archive_entry_paths<'a>(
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

/// Strip a 7-Zip `-slt` property key case-insensitively (tolerant of casing and
/// leading-byte quirks) so listing parsing does not hinge on exact key casing.
fn strip_listing_key<'a>(line: &'a str, key: &str) -> Option<&'a str>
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

/// Upper bounds on a single package's extraction, shared across nested archives
/// so an archive-in-archive cannot multiply past these limits.
const MAX_EXTRACT_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const MAX_EXTRACT_ENTRIES: usize = 500_000;
/// Cap on concurrent zip-extraction workers; disk I/O saturates before high
/// thread counts, so we stay modest.
const MAX_EXTRACT_WORKERS: usize = 8;
const MAX_NESTED_DEPTH: usize = 3;
const NESTED_ARCHIVE_EXTENSIONS: [&str; 3] = ["zip", "7z", "rar"];
#[cfg(test)]
const PARALLEL_ZIP_TEST_FILE_COUNT: usize = 40;
#[cfg(test)]
const PARALLEL_ZIP_TEST_DIRECTORY_MODULUS: usize = 3;

/// Atomic so it can be shared (`&self`) across parallel extraction workers; the
/// cap is enforced globally even though per-entry byte limits read approximately.
pub(crate) struct ExtractBudget
{
    remaining_bytes: AtomicU64,
    remaining_entries: AtomicUsize,
}
