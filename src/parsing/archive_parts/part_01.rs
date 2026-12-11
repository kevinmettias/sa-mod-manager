use crate::prelude::*;

/// A clashing archive entry name is first suffixed with two; line previews cap
/// at 200 characters.
const FIRST_SUFFIX: u32 = 2;
const MAX_LINE_CHARS: usize = 200;
use std::io::Read;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

pub(crate) fn extract_archive_to_named_staging(
    package: &Path,
    game_root: &Path,
    package_id: &str,
) -> Result<PathBuf, AppError>
{
    let target = state_directory(game_root).join("staging").join(package_id);
    // Reused, per-package staging path: clear any prior extraction first so stale
    // files from an earlier (possibly different) version of this package cannot
    // linger and mix into the fresh contents. Import uses unique dirs instead, so
    // only this named-staging path needs the reset.
    if target.exists()
    {
        fs::remove_dir_all(&target)
            .with_context(|| format!("clear staging directory {}", target.display()))?;
    }
    extract_archive_to_directory(package, &target)?;
    return Ok(target);
}

pub(crate) fn extract_archive_to_directory(package: &Path, target: &Path) -> Result<(), AppError>
{
    let mut budget = ExtractBudget::new();
    extract_archive_raw(package, target, &mut budget)?;
    // Unpack archives nested inside the package so their contents can be
    // classified and installed instead of being treated as opaque files.
    // Bounded by MAX_NESTED_DEPTH and the shared extraction budget.
    return extract_nested_archives(target, &mut budget);
}

fn extract_nested_archives(root: &Path, budget: &mut ExtractBudget) -> Result<(), AppError>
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
            *per_parent.entry(parent_of(archive)).or_default() += 1;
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

/// `parent/name`, or `parent/name-2`, `-3`... when that is taken.
fn unique_child(parent: &Path, name: &str) -> PathBuf
{
    let mut candidate = parent.join(name);
    let mut suffix = FIRST_SUFFIX;
    while candidate.exists()
    {
        candidate = parent.join(format!("{name}-{suffix}"));
        suffix += 1;
    }
    return candidate;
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

fn find_inner_archives(root: &Path) -> Result<Vec<PathBuf>, AppError>
{
    let mut archives = Vec::new();
    for file in collect_files_recursive(root)?
    {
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

/// Whether a package entry path names an archive the manager can inspect.
pub(crate) fn is_nested_archive_entry(path: &str) -> bool
{
    return package_extension(Path::new(path))
        .map(|ext| NESTED_ARCHIVE_EXTENSIONS.contains(&ext.as_str()))
        .unwrap_or(false);
}

/// Extract one archive entry to a standalone file so it can be listed again.
/// Used by deep analysis, which inspects nested archives without unpacking the
/// whole package; the destination stays inside a caller-owned temp directory.
pub(crate) fn extract_archive_entry_to_file(
    package: &Path,
    entry_path: &str,
    destination: &Path,
    budget: &ExtractBudget,
) -> Result<(), AppError>
{
    if package.is_dir()
    {
        let source = package.join(path_from_package_root(entry_path)?);
        let mut input = fs::File::open(&source)?;
        let mut out = fs::File::create(destination)?;
        let limit = budget.remaining_bytes().saturating_add(1);
        let written = io::copy(&mut std::io::Read::by_ref(&mut input).take(limit), &mut out)?;
        budget.take_bytes(written, package)?;
        return Ok(());
    }
    if is_native_zip_supported(package)
    {
        let mut archive = open_zip(package)?;
        let index = zip_entry_index(&archive, entry_path)
            .ok_or_else(|| zip_entry_error(package, &zip::result::ZipError::FileNotFound))?;
        let mut entry = archive
            .by_index(index)
            .map_err(|err| zip_entry_error(package, &err))?;
        let mut out = fs::File::create(destination)?;
        let limit = budget.remaining_bytes().saturating_add(1);
        let written = io::copy(&mut entry.by_ref().take(limit), &mut out)?;
        budget.take_bytes(written, package)?;
        return Ok(());
    }

    let seven_zip = find_seven_zip().ok_or_else(|| missing_7zip_error_for_package(package))?;
    let mut child = Tool::new(seven_zip)
        .arg("e")
        .arg("-so")
        .arg(format!("-p{}", archive_password().unwrap_or_default()))
        // `--` ends switch parsing: an archive or entry named `-=README=-.txt`
        // is a name, not an unsupported switch.
        .arg("--")
        .arg(package)
        .arg(entry_path)
        .spawn()?;
    let mut out = fs::File::create(destination)?;
    let limit = budget.remaining_bytes().saturating_add(1);
    let written = match child.stdout.take()
    {
        Some(stdout) => io::copy(&mut stdout.take(limit), &mut out)?,
        None => 0,
    };
    budget.take_bytes(written, package)?;
    let output = child.wait_with_output()?;
    if !output.status.success()
    {
        return Err(seven_zip_extract_error(package, &output.stderr));
    }
    return Ok(());
}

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
        Err(err) => {
            return Err(AppError::Tool(format!(
                "failed to read zip {}: {err}",
                package.display()
            )));
        }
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
        let path = file.name().replace('\\', "/");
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

/// Reject a listed archive entry whose path would extract outside the target —
/// absolute, drive-qualified (`C:\…`), or containing a `..` component. This is
/// the 7-Zip-path equivalent of the native backend's `enclosed_name()` guard.
struct SevenZipListingTotals
{
    bytes: u64,
    entries: usize,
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

pub(crate) fn read_package_text_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<String>, AppError>
{
    if package.is_dir()
    {
        return read_folder_text_file(package, entry_path, max_bytes);
    }
    if archive_backend(package) == ArchiveBackend::NativeZip
    {
        return read_zip_text_file(package, entry_path, max_bytes);
    }
    return read_external_archive_text_file(package, entry_path, max_bytes);
}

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

pub(crate) fn copy_tree_contents(source: &Path, target: &Path) -> Result<(), AppError>
{
    fs::create_dir_all(target)?;
    let files = collect_files_recursive(source)?;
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

/// Names Windows treats as devices, never files.
const WINDOWS_RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6",
    "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7",
    "LPT8", "LPT9",
];

/// Why an archive entry path is unsafe to materialize on Windows, if it is.
fn entry_name_hazard(name: &str) -> Option<String>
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
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for name in names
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
        let key = name
            .replace('\\', "/")
            .split('/')
            .filter(|component| !component.is_empty() && *component != ".")
            .collect::<Vec<_>>()
            .join("/")
            .to_lowercase();
        if key.is_empty()
        {
            continue;
        }
        if !seen.insert(key)
        {
            return Err(AppError::Tool(format!(
                "{} has case-colliding entries matching `{name}`; refusing to extract an ambiguous archive",
                package.display()
            )));
        }
    }
    return Ok(());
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
            if let Some(value) = strip_listing_key(line, "Path = ")
            {
                listing_names.push(value.trim().to_string());
            }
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

fn seven_zip_extract_error(package: &Path, stderr: &[u8]) -> AppError
{
    let text = String::from_utf8_lossy(stderr);
    let lower = text.to_ascii_lowercase();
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
