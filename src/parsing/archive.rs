use std::io::Read;
use crate::prelude::*;

/// A clashing archive entry name is first suffixed with two; line previews cap
/// at 200 characters.
const FIRST_SUFFIX: u32 = 2;
const MAX_LINE_CHARS: usize = 200;
// this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

pub(crate) fn extract_archive_to_named_staging(
    package: &Path,
    game_root: &Path,
    package_id: &str,
) -> Result<PathBuf, AppError>
{
    // The id names one folder under staging/, which is deleted and refilled
    // below. It is read from a mod's mod.json, so a hand-edited `..` would
    // otherwise clear the whole state folder, and `../..` the game folder.
    let mut components = Path::new(package_id).components();
    let single_folder = matches!(components.next(), Some(std::path::Component::Normal(_)))
        && components.next().is_none();
    if !single_folder
    {
        return Err(AppError::Usage(format!(
            "mod id `{package_id}` is not a plain folder name; refusing to stage it"
        )));
    }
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
    extract_nested_archives(target, &mut budget)?;
    return strip_os_metadata(target);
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

fn find_inner_archives(root: &Path) -> Result<Vec<PathBuf>, AppError>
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

/// A scratch folder removed when it goes out of scope, whether or not the work
/// in it succeeded.
struct ScratchFolder(PathBuf);

impl Drop for ScratchFolder
{
    fn drop(&mut self)
    {
        if self.0.exists()
            && let Err(err) = fs::remove_dir_all(&self.0)
        {
            log_warn!("could not remove scratch {}: {err}", self.0.display());
        }
    }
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

/// Take out of a freshly extracted or copied package what the operating system
/// added to it (`__MACOSX/` resource forks, folder metadata). The analysis plans
/// no root for it, but a root that copies a whole folder would still deploy it,
/// whichever staging a run, an install or an import copies from.
pub(crate) fn strip_os_metadata(staged_source: &Path) -> Result<(), AppError>
{
    let mut folders = vec![staged_source.to_path_buf()];
    while let Some(folder) = folders.pop()
    {
        for entry in fs::read_dir(&folder)?
        {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;
            if crate::reporting::is_os_metadata_path(&entry.file_name().to_string_lossy())
            {
                remove_os_metadata(&path, kind)?;
                continue;
            }
            if kind.is_dir()
            {
                folders.push(path);
            }
        }
    }
    return Ok(());
}

/// Remove one OS metadata file or folder, naming the path in any error.
fn remove_os_metadata(path: &Path, kind: fs::FileType) -> Result<(), AppError>
{
    if kind.is_dir()
    {
        return fs::remove_dir_all(path).with_context(|| format!("remove {}", path.display()));
    }
    return fs::remove_file(path).with_context(|| format!("remove {}", path.display()));
}

/// The analysis of what deploying `report.package` copies. Extracting a
/// package archive also unpacks the archives it carries (`Mod v1.zip` holding
/// `Mod.7z`, see [`extract_nested_archives`]), so the package's own listing
/// describes one opaque archive and a plan built from it copies nothing. Such
/// a package is extracted the way a deployment extracts it, into scratch under
/// the game's state folder, and `analyze` describes that tree; the report keeps
/// the package's path and kind, so the plan's id and records name the package.
/// A folder is deployed as it is and a `.wrap` is laid out by its manifest, so
/// either keeps its own analysis, as does an archive that carries none.
pub(crate) fn deployed_package_report(
    report: PackageReport,
    analyze: impl FnOnce(&Path) -> Result<PackageReport, AppError>,
) -> Result<PackageReport, AppError>
{
    // scope: allow: the counter only makes generated names unique within this process and carries no other state
    static NEXT_SCRATCH: AtomicU64 = AtomicU64::new(0);
    let carries_archive = report
        .entries
        .iter()
        .any(|entry| !entry.is_dir && is_nested_archive_entry(&entry.path));
    // condition-shape: allow: the operands enumerate the ways this wait or claim ends; that enumeration is the definition of the case, and a predicate name would restate it
    if !carries_archive || report.package.is_dir() || matches!(report.kind, PackageKind::Wrap)
    {
        return Ok(report);
    }
    let scratch = ScratchFolder(state_directory(&report.game_root).join("tmp").join(format!(
        "unpacked-{}-{}",
        std::process::id(),
        // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
        NEXT_SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    if scratch.0.exists()
    {
        fs::remove_dir_all(&scratch.0)
            .with_context(|| format!("clear analysis scratch {}", scratch.0.display()))?;
    }
    fs::create_dir_all(&scratch.0)
        .with_context(|| format!("create analysis scratch {}", scratch.0.display()))?;
    extract_archive_to_directory(&report.package, &scratch.0)?;
    let mut deployed = analyze(&scratch.0)?;
    deployed.package = report.package;
    deployed.kind = report.kind;
    return Ok(deployed);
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
        let index = zip_entry_index(&mut archive, entry_path)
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
        names.push(zip_entry_name(&entry));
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
/// The extraction budget is displayed in whole GiB, and Unix mode bits are
/// tested against their type mask.
const BYTES_PER_GIB: u64 = 1024 * 1024 * 1024;
const MODE_TYPE_MASK: u32 = 0o170000;
const MODE_SYMLINK: u32 = 0o120000;

impl ExtractBudget
{
    fn take_entry(&self, package: &Path) -> Result<(), AppError>
    {
        return self.remaining_entries
            // atomic-ordering: allow: the budget counter is the shared state; it publishes no payload
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_sub(1)
            })
            .map(|_| ())
            .map_err(|err| too_many_entries_error(package).context(format!("update archive entry budget: {err:?}")));
    }

    pub(crate) fn take_bytes(&self, count: u64, package: &Path) -> Result<(), AppError>
    {
        return self.remaining_bytes
            // atomic-ordering: allow: the byte budget is only an atomic allowance counter
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_sub(count)
            })
            .map(|_| ())
            .map_err(|err| archive_too_large_error(package).context(format!("update archive byte budget: {err:?}")));
    }

    fn remaining_bytes(&self) -> u64
    {
        // atomic-ordering: allow: diagnostics read the counter without synchronizing other state
        return self.remaining_bytes.load(Ordering::Relaxed);
    }

    fn remaining_entries(&self) -> usize
    {
        // atomic-ordering: allow: diagnostics read the counter without synchronizing other state
        return self.remaining_entries.load(Ordering::Relaxed);
    }

    /// Draw down the budget by an already-validated amount (used by the 7-Zip
    /// path after its listing has been checked against the remaining budget).
    /// Saturating, since the caller has already refused anything over budget.
    fn charge(&self, bytes: u64, entries: usize)
    {
        self.remaining_bytes
            // atomic-ordering: allow: charging adjusts only the budget counter, with no payload
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                Some(value.saturating_sub(bytes))
            })
            .ok();
        self.remaining_entries
            // atomic-ordering: allow: charging adjusts only the entry counter, with no payload
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                Some(value.saturating_sub(entries))
            })
            .ok();
    }

    pub(crate) fn new() -> Self
    {
        return Self::with_limits(MAX_EXTRACT_BYTES, MAX_EXTRACT_ENTRIES);
    }

    fn with_limits(bytes: u64, entries: usize) -> Self
    {
        return Self {
            remaining_bytes: AtomicU64::new(bytes),
            remaining_entries: AtomicUsize::new(entries),
        };
    }
}

fn archive_too_large_error(package: &Path) -> AppError
{
    return AppError::Tool(format!(
        "{} expands past the {} GiB extraction limit; refusing to continue",
        package.display(),
        MAX_EXTRACT_BYTES / BYTES_PER_GIB
    ));
}

fn too_many_entries_error(package: &Path) -> AppError
{
    return AppError::Tool(format!(
        "{} exceeds the {}-entry extraction limit; refusing to continue",
        package.display(),
        MAX_EXTRACT_ENTRIES
    ));
}

/// Whether reading an entry from this package is an in-process zip read
/// (cheap) rather than an external 7-Zip extraction (one process per entry).
pub(crate) fn is_package_reads_in_process(package: &Path) -> bool
{
    return archive_backend(package) == ArchiveBackend::NativeZip;
}

fn archive_backend(package: &Path) -> ArchiveBackend
{
    return if is_native_zip_supported(package)
    {
        ArchiveBackend::NativeZip
    }
    else
    {
        ArchiveBackend::SevenZip
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArchiveBackend
{
    NativeZip,
    SevenZip,
}

fn is_native_zip_supported(package: &Path) -> bool
{
    // The native zip backend cannot decrypt. When a password is supplied, route
    // every zip through 7-Zip so encrypted entries can be read/extracted.
    if archive_password().is_some()
    {
        return false;
    }
    let is_zip = package_extension(package)
        .map(|ext| ext == "zip" || ext == "wrap")
        .unwrap_or(false);
    if !is_zip
    {
        return false;
    }
    // The native reader implements the common compression methods, not the
    // whole zip ecosystem (Deflate64, zstd, ...). When it refuses the archive
    // as unsupported, route every zip operation through 7-Zip so listing,
    // readme previews and extraction stay consistent.
    return !is_native_zip_rejecting(package);
}

fn package_extension(package: &Path) -> Option<String>
{
    return package
        .extension()
        .and_then(OsStr::to_str)
        .map(|ext| ext.to_ascii_lowercase());
}

const PROBE_ENTRY_LIMIT: usize = 32;
/// Whether the native zip reader refuses this archive as an unsupported zip
/// feature (as opposed to a missing file or a corrupt archive, which must keep
/// reporting their own error). The refusal surfaces when an entry reader is
/// created, so the probe builds readers for the first few entries; a zip using
/// an unusual compression method uses it for its compressed entries, which
/// appear in any real package long before this window ends.
fn is_native_zip_rejecting(package: &Path) -> bool
{
    let Ok(file) = fs::File::open(package) else {
        return false;
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return false;
    };
    let probe = archive.len().min(PROBE_ENTRY_LIMIT);
    for index in 0..probe
    {
        if matches!(
            archive.by_index(index),
            Err(zip::result::ZipError::UnsupportedArchive(_))
        )
        {
            return true;
        }
    }
    return false;
}

fn seven_zip_missing_message(package: &str) -> String
{
    return format!(
        "7-Zip was not found for {package}. Native .zip and .wrap packages work without 7-Zip; .7z and .rar need 7-Zip, 7zz, or 7za on PATH, or set SA_MOD_MANAGER_7Z to a portable 7-Zip executable."
    );
}

fn extract_zip_to_directory(
    package: &Path,
    target: &Path,
    budget: &ExtractBudget,
) -> Result<(), AppError>
{
    validate_native_zip_entries(package)?;
    fs::create_dir_all(target)?;
    let count = open_zip(package)?.len();

    let context = ZipExtractContext {
        package,
        target,
        budget,
    };
    let workers = extraction_worker_count(count);
    if workers <= 1
    {
        let mut archive = open_zip(package)?;
        for idx in 0..count
        {
            extract_zip_entry(&mut archive, idx, context)?;
        }
        return Ok(());
    }

    // Each worker opens its own archive handle (`ZipArchive` isn't `Sync`) and
    // pulls entry indices from a shared atomic dispenser. deflate decompression
    // is CPU-bound, so this scales extraction across cores.
    let state = ZipExtractWorkerState {
        count,
        next: AtomicUsize::new(0),
        first_error: Mutex::new(None),
    };
    std::thread::scope(|scope| {
        for _ in 0..workers
        {
            scope.spawn(|| {
                extract_zip_worker(context, &state);
            });
        }
    });
    return match state
        .first_error
        .into_inner()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
    {
        Some(err) => Err(err),
        None => Ok(()),
    };
}

fn extraction_worker_count(entry_count: usize) -> usize
{
    if entry_count <= 1
    {
        return 1;
    }
    let cpus = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1);
    return cpus.clamp(1, MAX_EXTRACT_WORKERS).min(entry_count);
}

fn extract_zip_worker(context: ZipExtractContext<'_>, state: &ZipExtractWorkerState)
{
    let mut archive = match open_zip(context.package) {
        Ok(archive) => archive,
        Err(err) => {
            record_first_error(&state.first_error, err);
            return;
        }
    };
    // unbounded-loop: allow: worker stops when another worker records an error or the shared index reaches the zip entry count
    loop
    {
        if state
            .first_error
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .is_some()
        {
            break;
        }
        // atomic-ordering: allow: worker index allocation needs uniqueness, not memory synchronization
        let idx = state.next.fetch_add(1, Ordering::Relaxed);
        if idx >= state.count
        {
            break;
        }
        if let Err(err) = extract_zip_entry(&mut archive, idx, context)
        {
            record_first_error(&state.first_error, err);
            break;
        }
    }
}

fn record_first_error(slot: &Mutex<Option<AppError>>, err: AppError)
{
    let mut guard = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.is_none()
    {
        *guard = Some(err);
    }
}

#[derive(Clone, Copy)]
struct ZipExtractContext<'a>
{
    package: &'a Path,
    target: &'a Path,
    budget: &'a ExtractBudget,
}

struct ZipExtractWorkerState
{
    count: usize,
    next: AtomicUsize,
    first_error: Mutex<Option<AppError>>,
}
fn read_folder_text_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<String>, AppError>
{
    let Some(bytes) = read_folder_bytes_file(package, entry_path, max_bytes)? else {
        return Ok(None);
    };
    return Ok(Some(text_from_bytes(&bytes, max_bytes)));
}

pub(crate) fn read_folder_bytes_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<Vec<u8>>, AppError>
{
    let rel = path_from_package_root(entry_path)?;
    let path = package.join(rel);
    if !path.exists() || !path.is_file()
    {
        return Ok(None);
    }
    // Read only up to the cap rather than the whole file, which may be large.
    let file = fs::File::open(&path)?;
    let mut bytes = Vec::new();
    file.take(max_bytes as u64).read_to_end(&mut bytes)?;
    return Ok(Some(bytes));
}

fn read_zip_text_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<String>, AppError>
{
    let Some(bytes) = read_zip_bytes_file(package, entry_path, max_bytes)? else {
        return Ok(None);
    };
    return Ok(Some(text_from_bytes(&bytes, max_bytes)));
}

fn read_zip_bytes_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<Vec<u8>>, AppError>
{
    let file = fs::File::open(package)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        AppError::Tool(format!("failed to read zip {}: {err}", package.display()))
    })?;
    let Some(index) = zip_entry_index(&mut archive, entry_path) else {
        return Ok(None);
    };
    let mut entry = match archive.by_index(index) {
        Ok(entry) => entry,
        Err(_) => return Ok(None),
    };
    if entry.is_dir()
    {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    let limit = max_bytes.saturating_add(1) as u64;
    entry.by_ref().take(limit).read_to_end(&mut bytes)?;
    return Ok(Some(bytes));
}

/// The index of the zip entry the listing reports as `listed_path`. Listings
/// normalize separators to `/`, but some writers (Windows PowerShell 5.1
/// `Compress-Archive`) store `\`, and `ZipArchive::by_name` matches the raw
/// stored name exactly; without this a listed file could not be read. A name
/// beyond ASCII is listed as [`zip_entry_name`] reads it, which can differ
/// from the reader's own decoding, so it is matched the same way.
fn zip_entry_index<Reader: std::io::Read + std::io::Seek>(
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

fn read_external_archive_text_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<String>, AppError>
{
    let Some(bytes) = read_external_archive_bytes_file(package, entry_path, max_bytes)? else {
        return Ok(None);
    };
    return Ok(Some(text_from_bytes(&bytes, max_bytes)));
}

fn read_external_archive_bytes_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<Vec<u8>>, AppError>
{
    let seven_zip = find_seven_zip().ok_or_else(|| missing_7zip_error_for_package(package))?;
    let mut child = Tool::new(seven_zip)
        .arg("e")
        .arg("-so")
        .arg(format!("-p{}", archive_password().unwrap_or_default()))
        // `--` ends switch parsing: `-=README=-.txt` is a name, not a switch.
        .arg("--")
        .arg(package)
        .arg(entry_path)
        .stderr_null()
        .spawn()?;

    // Read only up to the cap; closing the pipe and killing 7-Zip afterward means
    // we never buffer a whole (possibly multi-MB) extracted file just to keep a
    // small README window.
    let mut buffer = Vec::new();
    if let Some(mut stdout) = child.stdout.take()
    {
        stdout
            .by_ref()
            .take(max_bytes as u64)
            .read_to_end(&mut buffer)?;
    }
    if let Err(err) = child.kill()
    {
        log_warn!("could not stop 7-Zip preview process: {err}");
    }
    if let Err(err) = child.wait()
    {
        log_warn!("could not wait for 7-Zip preview process: {err}");
    }

    return if buffer.is_empty()
    {
        Ok(None)
    }
    else
    {
        Ok(Some(buffer))
    };
}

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

    use super::{ArchiveBackend, ExtractBudget, PARALLEL_ZIP_TEST_DIRECTORY_MODULUS, PARALLEL_ZIP_TEST_FILE_COUNT, archive_backend, collect_listing_name, ensure_contained_entry, entry_name_hazard, extract_archive_to_directory, extract_zip_to_directory, is_symlink_mode, list_archive_entries_native, missing_7zip_error_for_package, read_package_text_file, seven_zip_extract_error, validate_archive_entry_paths};
    use crate::prelude::*;

    #[test]
    fn extraction_leaves_out_what_the_operating_system_added()
    {
        // A permanent install, and a run of a mod with no library copy,
        // extract the archive to staging and copy from there; a whole-folder
        // root then deployed `__MACOSX/` resource forks (`._speed.cs`, which
        // CLEO loads as a script) and Finder's metadata into the game.
        let root = test_root("extract_os_metadata");
        let package = root.join("speedo.zip");
        write_zip_package(
            &package,
            &[
                ("CLEO/speed.cs", "script"),
                ("CLEO/.DS_Store", "finder"),
                ("__MACOSX/CLEO/._speed.cs", "fork"),
            ],
        );
        let target = root.join("out");

        extract_archive_to_directory(&package, &target).fixture("extract");

        assert!(target.join("CLEO").join("speed.cs").is_file());
        assert!(!target.join("__MACOSX").exists(), "no resource forks");
        assert!(!target.join("CLEO").join(".DS_Store").exists(), "no folder metadata");
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn a_folder_icon_from_a_mac_does_not_stop_the_extraction()
    {
        // A Mac folder with a custom icon holds a file named `Icon` plus a
        // carriage return, which Windows cannot create, and Finder adds its
        // resource fork under `__MACOSX/`. Extracting tried to create both and
        // the whole package failed; neither is mod content.
        let root = test_root("extract_mac_icon");
        let package = root.join("pack.zip");
        write_zip_package(
            &package,
            &[
                ("MyMod/CLEO/a.cs", "script"),
                ("MyMod/Icon\r", ""),
                ("__MACOSX/MyMod/._Icon\r", "fork"),
            ],
        );
        let target = root.join("out");

        extract_archive_to_directory(&package, &target).fixture("a Mac folder icon does not stop the extraction");

        assert!(target.join("MyMod").join("CLEO").join("a.cs").is_file());
        assert!(!target.join("__MACOSX").exists());
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn rejects_reserved_and_case_colliding_archive_names()
    {
        assert!(entry_name_hazard("CON.txt").is_some());
        assert!(entry_name_hazard("mods/NUL/file.txt").is_some());
        assert!(entry_name_hazard("stream:name").is_some());
        assert!(entry_name_hazard("trailing. ").is_some());
        assert!(entry_name_hazard("modloader/Test/file.txt").is_none());

        let root = test_root("unsafe_names");
        let reserved = root.join("reserved.zip");
        write_zip_package(&reserved, &[("CON.txt", "x")]);
        let err = extract_archive_to_directory(&reserved, &root.join("out-reserved"))
            .expect_err("reserved name is refused")
            .to_string();
        assert!(err.contains("reserved device name"));

        let colliding = root.join("colliding.zip");
        write_zip_package(&colliding, &[("A.txt", "one"), ("a.txt", "two")]);
        let err = extract_archive_to_directory(&colliding, &root.join("out-colliding"))
            .expect_err("case collision is refused")
            .to_string();
        assert!(err.contains("case-colliding"));
        remove_directory_if_exists(&root).fixture("remove fixture");
    }


    #[test]
    fn a_staging_id_naming_a_folder_above_staging_is_refused()
    {
        // A run extracts an archive-backed mod into `staging/<mod id>`, clearing
        // that folder first with a recursive delete. The id is read from the
        // mod's mod.json, and a hand-edited `..` cleared the whole state folder
        // (journals, backups, profiles); `../..` would clear the game folder.
        let root = test_root("staging_id");
        let journal = root.join(".sa-mod-manager").join("journals").join("run-p-1.journal");
        fs::create_dir_all(journal.parent().fixture("journals folder")).fixture("create the journals folder");
        fs::write(&journal, "version=1\n").fixture("write a journal");
        let package = root.join("mod.zip");
        write_zip_package(&package, &[("CLEO/x.cs", "x")]);

        for id in a_staging_id_naming_a_folder_above_staging_is_refused_cases()
        {
            assert!(
                crate::parsing::extract_archive_to_named_staging(&package, &root, id).is_err(),
                "`{id}` is refused"
            );
            assert!(journal.is_file(), "the state folder is kept after `{id}`");
        }
        let staged = crate::parsing::extract_archive_to_named_staging(&package, &root, "mod")
            .fixture("a plain id extracts");
        assert!(staged.join("CLEO").join("x.cs").is_file());
        remove_directory_if_exists(&root).fixture("remove fixture");
    }


    /// Cases for `a_staging_id_naming_a_folder_above_staging_is_refused`, declared apart from the logic that reads them.
    fn a_staging_id_naming_a_folder_above_staging_is_refused_cases() -> Vec<&'static str>
    {
        return vec!["..", "../..", "a/../..", "a/b", ""];
    }
    #[test]
    fn entries_that_reach_the_same_file_by_another_spelling_are_refused()
    {
        // `./b.txt` and `b.txt`, `a//b.txt` and `a/b.txt`, and `Ä.txt` and
        // `ä.txt` are one file on NTFS. Parallel workers extracting both
        // would truncate and write it through separate handles, leaving a mix
        // of the two that import then records as authoritative.
        let root = test_root("respelled_names");
        for (index, pair) in [
            [("./b.txt", "one"), ("b.txt", "two")],
            [("a//b.txt", "one"), ("a/b.txt", "two")],
            [("Ä.txt", "one"), ("ä.txt", "two")],
        ]
        .iter()
        .enumerate()
        {
            let package = root.join(format!("pair-{index}.zip"));
            write_zip_package(&package, pair);
            let err = extract_archive_to_directory(&package, &root.join(format!("out-{index}")))
                .expect_err("two spellings of one file are refused")
                .to_string();
            assert!(err.contains("case-colliding"), "{pair:?}: {err}");
        }
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn two_spellings_of_one_folder_extract_as_that_folder()
    {
        // A zip packed on Linux can hold `CLEO/` and `cleo/` as two folder
        // entries. Windows merges them into one folder, and the same files
        // without the folder entries extracted fine, but the folder entries
        // alone made the archive refused as ambiguous.
        let root = test_root("folder_spellings");
        let package = root.join("folders.zip");
        {
            let file = fs::File::create(&package).fixture("create the zip");
            let mut zip = zip::ZipWriter::new(file);
            let options = SimpleFileOptions::default();
            zip.add_directory("Mod/CLEO/", options).fixture("add CLEO/");
            zip.add_directory("Mod/cleo/", options).fixture("add cleo/");
            zip.start_file("Mod/CLEO/first.cs", options).fixture("start first.cs");
            zip.write_all(b"first").fixture("write first.cs");
            zip.start_file("Mod/cleo/second.cs", options).fixture("start second.cs");
            zip.write_all(b"second").fixture("write second.cs");
            zip.finish().fixture("finish the zip");
        }
        let target = root.join("out");

        extract_archive_to_directory(&package, &target).fixture("two spellings of a folder extract");

        let extracted = |name: &str| {
            return ["CLEO", "cleo"].iter().any(|folder| target.join("Mod").join(folder).join(name).is_file());
        };
        assert!(extracted("first.cs") && extracted("second.cs"), "both scripts are extracted");
        let clash = root.join("clash.zip");
        write_zip_package(&clash, &[("Mod/CLEO/", ""), ("Mod/cleo", "a file")]);
        let err = extract_archive_to_directory(&clash, &root.join("out-clash"))
            .expect_err("a file spelled like a folder is still refused")
            .to_string();
        assert!(err.contains("case-colliding"), "{err}");
        remove_directory_if_exists(&root).fixture("remove fixture");
    }



    #[test]
    fn a_seven_zip_listing_marks_its_folders()
    {
        // 7-Zip states a folder with `Folder = +` (zip, rar) or a `D` in the
        // attribute letters (7z). The listing's names are checked for two
        // spellings of one entry before extraction, so a folder must be told
        // from a file there too. A file's attribute value can carry a hex mode
        // with a `D` digit after the letters, which is not a folder mark.
        let mut names = Vec::new();
        for line in a_seven_zip_listing_marks_its_folders_cases()
        {
            collect_listing_name(line, &mut names);
        }

        assert_eq!(
            names,
            ["Mod/", "Mod\\CLEO/", "Mod\\cleo/", "Mod\\CLEO\\first.cs", "Mod\\cleo\\second.cs"],
        );
        let package = Path::new("folders.7z");
        assert!(validate_archive_entry_paths(package, names.iter().map(String::as_str)).is_ok());
    }


    /// Cases for `a_seven_zip_listing_marks_its_folders`, declared apart from the logic that reads them.
    fn a_seven_zip_listing_marks_its_folders_cases() -> Vec<&'static str>
    {
        return vec!["Path = Mod", "Attributes = D", "Path = Mod\\CLEO", "Folder = +", "Attributes = DvPUM 41A40000", "Path = Mod\\cleo", "Folder = +", "Path = Mod\\CLEO\\first.cs", "Folder = -", "Attributes =  81ED0000", "Path = Mod\\cleo\\second.cs", "Attributes = AvPM 81A40000",];
    }
    #[test]
    fn zip_archives_are_listed_read_and_extracted_without_external_tools()
    {
        let root = test_root("native_zip");
        let package = root.join("package.zip");
        write_zip_package(
            &package,
            &[
                ("README.txt", "Install with Mod Loader."),
                ("modloader/Test/file.txt", "payload"),
            ],
        );

        let entries = list_archive_entries_native(&package).fixture("the test fixture is created before this assertion reads it").fixture("the test fixture is created before this assertion reads it");
        let readme = read_package_text_file(&package, "README.txt", SAMPLE_READ_LIMIT)
            .fixture("the test fixture is created before this assertion reads it")
            .fixture("the test fixture is created before this assertion reads it");
        let target = root.join("extract");
        extract_archive_to_directory(&package, &target).fixture("the test fixture is created before this assertion reads it");

        assert!(entries.iter().any(|entry| entry.path == "README.txt"));
        assert!(readme.contains("Mod Loader"));
        assert_eq!(
            fs::read_to_string(target.join("modloader").join("Test").join("file.txt")).fixture("the test fixture is created before this assertion reads it"),
            "payload"
        );
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_zip_with_backslash_separators_can_be_read_by_its_listed_path()
    {
        // Windows PowerShell 5.1 Compress-Archive stores `Mod\README.txt`.
        // The listing normalizes that to `Mod/README.txt`; reading the file
        // by its listed path must find the entry, or install instructions and
        // plugin headers in subfolders are silently skipped.
        let root = test_root("zip_backslash_names");
        let package = root.join("package.zip");
        write_zip_package(&package, &[("Mod\\README.txt", "Install with Mod Loader.")]);

        let entries = list_archive_entries_native(&package).fixture("list").fixture("native zip");
        assert!(entries.iter().any(|entry| entry.path == "Mod/README.txt"));
        let readme = read_package_text_file(&package, "Mod/README.txt", SAMPLE_READ_LIMIT)
            .fixture("read")
            .fixture("the listed entry is readable");
        assert!(readme.contains("Mod Loader"));
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn a_7z_entry_named_like_a_switch_is_still_read()
    {
        // 7-Zip parses any argument starting with `-` as a switch. A root
        // readme named `-=README=-.txt` failed as "unsupported switch", and
        // with stderr discarded the readme was silently ignored.
        let Some(seven_zip) = crate::reporting::find_seven_zip() else {
            return;
        };
        let root = test_root("seven_zip_dash_entry");
        let content = root.join("content");
        fs::create_dir_all(&content).fixture("create fixture");
        fs::write(content.join("-=README=-.txt"), "Install with Mod Loader.").fixture("write fixture");
        let package = root.join("package.7z");
        let status = std::process::Command::new(&seven_zip)
            .current_dir(&content)
            .args(["a", "-t7z", "--"])
            .arg(&package)
            .arg("-=README=-.txt")
            .stdout(std::process::Stdio::null())
            .status()
            .fixture("run 7-Zip");
        assert!(status.success(), "build the fixture archive");

        let readme = read_package_text_file(&package, "-=README=-.txt", SAMPLE_READ_LIMIT)
            .fixture("read")
            .fixture("a dash-named entry is read, not parsed as a switch");
        assert!(readme.contains("Mod Loader"));
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn extraction_enforces_total_byte_budget()
    {
        let root = test_root("zip_byte_budget");
        let package = root.join("big.zip");
        let payload = "x".repeat(SAMPLE_PAYLOAD_BYTES);
        write_zip_package(&package, &[("data/file.bin", payload.as_str())]);

        let budget = ExtractBudget::with_limits(SAMPLE_BUDGET_BYTES, SAMPLE_BUDGET_ENTRIES);
        let err = extract_zip_to_directory(&package, &root.join("out"), &budget)
            .unwrap_err()
            .to_string();

        assert!(err.contains("extraction limit"));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn extraction_enforces_entry_count_budget()
    {
        let root = test_root("zip_entry_budget");
        let package = root.join("many.zip");
        write_zip_package(&package, &[("left.txt", "a"), ("right.txt", "b")]);

        let budget = ExtractBudget::with_limits(SAMPLE_LARGE_BUDGET_BYTES, 1);
        let err = extract_zip_to_directory(&package, &root.join("out"), &budget)
            .unwrap_err()
            .to_string();

        assert!(err.contains("extraction limit"));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn symlink_modes_are_detected_and_regular_modes_are_not()
    {
        // Extraction skips any entry whose unix mode marks it a symlink (S_IFLNK),
        // the bits real unix archivers set on link entries.
        assert!(is_symlink_mode(Some(MODE_SYMLINK)));
        assert!(!is_symlink_mode(Some(MODE_REGULAR))); // regular file
        assert!(!is_symlink_mode(Some(MODE_DIRECTORY))); // directory
        assert!(!is_symlink_mode(None)); // no unix mode recorded
    }




    #[test]
    fn seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths()
    {
        let package = Path::new("mod.7z");
        // Safe relative paths pass.
        for safe in seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths_cases()
        {
            assert!(ensure_contained_entry(safe, package).is_ok(), "{safe}");
        }
        // Traversal, absolute, and drive-qualified paths are refused.
        for unsafe_path in seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths_cases_2()
        {
            let err = ensure_contained_entry(unsafe_path, package)
                .unwrap_err()
                .to_string();
            assert!(err.contains("unsafe entry path"), "{unsafe_path}: {err}");
        }
    }



    /// Cases for `seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths`, declared apart from the logic that reads them.
    fn seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths_cases() -> Vec<&'static str>
    {
        return vec!["modloader/Test/file.txt", "CLEO/script.cs", "readme.txt", "a/b/c.dat",];
    }

    /// Cases for `seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths`, declared apart from the logic that reads them.
    fn seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths_cases_2() -> Vec<&'static str>
    {
        return vec!["../escape.txt", "modloader/../../escape.txt", "/etc/passwd", r"C:\Windows\system32\evil.dll", r"..\..\outside.txt",];
    }
    #[test]
    fn nested_archives_are_recursively_extracted_and_removed()
    {
        let root = test_root("zip_nested");
        let mut inner_bytes = Vec::new();
        {
            let mut inner = zip::ZipWriter::new(io::Cursor::new(&mut inner_bytes));
            inner
                .start_file("modloader/inner.txt", SimpleFileOptions::default())
                .fixture("the test fixture is created before this assertion reads it");
            inner.write_all(b"nested payload").fixture("the test fixture is created before this assertion reads it");
            inner.finish().fixture("the test fixture is created before this assertion reads it");
        }

        let package = root.join("outer.zip");
        {
            let file = fs::File::create(&package).fixture("the test fixture is created before this assertion reads it");
            let mut outer = zip::ZipWriter::new(file);
            outer
                .start_file("outer.txt", SimpleFileOptions::default())
                .fixture("the test fixture is created before this assertion reads it");
            outer.write_all(b"outer payload").fixture("the test fixture is created before this assertion reads it");
            outer
                .start_file("inner.zip", SimpleFileOptions::default())
                .fixture("the test fixture is created before this assertion reads it");
            outer.write_all(&inner_bytes).fixture("the test fixture is created before this assertion reads it");
            outer.finish().fixture("the test fixture is created before this assertion reads it");
        }

        let target = root.join("out");
        extract_archive_to_directory(&package, &target).fixture("the test fixture is created before this assertion reads it");

        assert!(target.join("outer.txt").exists());
        assert!(target.join("modloader").join("inner.txt").exists());
        assert!(!target.join("inner.zip").exists());
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn sibling_nested_archives_do_not_overwrite_each_other()
    {
        // `HD.zip` and `SD.zip` are alternatives with the same paths. Both
        // were extracted into one folder, so only the last one's file
        // survived and the choice between them was lost.
        let root = test_root("zip_nested_siblings");
        let hd = zip_bytes(&[("modloader/Car/vehicles.txd", b"hd")]);
        let sd = zip_bytes(&[("modloader/Car/vehicles.txd", b"sd")]);
        let package = root.join("outer.zip");
        let outer = zip_bytes(&[("HD.zip", &hd), ("SD.zip", &sd)]);
        fs::write(&package, outer).fixture("write package");

        let target = root.join("out");
        extract_archive_to_directory(&package, &target).fixture("extract");

        let car = |variant: &str| {
            return fs::read(target.join(variant).join("modloader").join("Car").join("vehicles.txd"))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|err| panic!("{variant} variant survives: {err}"));
        };
        assert_eq!(car("HD"), b"hd");
        assert_eq!(car("SD"), b"sd");
        assert!(!target.join("HD.zip").exists() && !target.join("SD.zip").exists());
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn a_nested_archive_never_overwrites_a_file_of_the_outer_package()
    {
        let root = test_root("zip_nested_overlap");
        let inner = zip_bytes(&[("readme.txt", b"inner readme"), ("modloader/m/a.dff", b"a")]);
        let package = root.join("outer.zip");
        let outer = zip_bytes(&[("readme.txt", b"outer readme"), ("Payload.zip", &inner)]);
        fs::write(&package, outer).fixture("write package");

        let target = root.join("out");
        extract_archive_to_directory(&package, &target).fixture("extract");

        assert_eq!(
            fs::read(target.join("readme.txt")).fixture("read outer readme"),
            b"outer readme",
            "the outer package's own file is untouched"
        );
        assert_eq!(
            fs::read(target.join("Payload").join("readme.txt")).fixture("read inner readme"),
            b"inner readme",
            "the colliding archive keeps its content in its own folder"
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn wrap_archives_use_native_zip_backend_case_insensitively()
    {
        assert_eq!(
            archive_backend(Path::new("package.WRAP")),
            ArchiveBackend::NativeZip
        );
        assert_eq!(
            archive_backend(Path::new("package.7z")),
            ArchiveBackend::SevenZip
        );
    }
    #[test]
    fn missing_7zip_message_explains_native_and_external_backends()
    {
        let message = missing_7zip_error_for_package(Path::new("mod.rar")).to_string();

        assert!(message.contains(".zip and .wrap"));
        assert!(message.contains(".7z and .rar"));
        assert!(message.contains("SA_MOD_MANAGER_7Z"));
    }

    #[test]
    fn parallel_zip_extraction_extracts_every_file_correctly()
    {
        let root = test_root("zip_parallel");
        let package = root.join("many.zip");
        // Enough files across nested dirs to fan out over multiple workers.
        let entries: Vec<(String, String)> = (0..PARALLEL_ZIP_TEST_FILE_COUNT)
            .map(|idx| {
                let name = if idx % PARALLEL_ZIP_TEST_DIRECTORY_MODULUS == 0 {

                    format!("data/file-{idx:02}.txt")
                } else {
                    format!("cleo/nested/file-{idx:02}.txt")
                };
                (name, format!("payload-{idx}"))
            })
            .collect();
        let entry_refs: Vec<(&str, &str)> = entries
            .iter()
            .map(|(name, content)| (name.as_str(), content.as_str()))
            .collect();
        write_zip_package(&package, &entry_refs);

        let target = root.join("out");
        extract_archive_to_directory(&package, &target).fixture("the test fixture is created before this assertion reads it");

        for (name, content) in &entries
        {
            assert_eq!(fs::read_to_string(target.join(name)).fixture("the test fixture is created before this assertion reads it"), *content);
        }
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn encrypted_archive_error_names_the_password_route()
    {
        let error = seven_zip_extract_error(
            Path::new("locked.zip"),
            b"ERROR: The archive is encrypted",
        )
        .to_string();
        assert!(error.contains("password-protected"), "{error}");
        assert!(error.contains("--password-file"), "{error}");
        assert!(error.contains("--password-env"), "{error}");
    }

    #[test]
    fn unsupported_zip_compression_routes_to_seven_zip()
    {
        let root = test_root("zip_method_fallback");
        let package = root.join("deflate64.zip");
        write_zip_with_method(&package, SAMPLE_ZIP_METHOD);
        assert_eq!(archive_backend(&package), ArchiveBackend::SevenZip);
        assert!(
            list_archive_entries_native(&package)
                .fixture("the test fixture is created before this assertion reads it")
                .is_none(),
            "the native listing yields to the 7-Zip backend"
        );
        let normal = root.join("normal.zip");
        write_zip_package(&normal, &[("a.txt", "x")]);
        assert_eq!(archive_backend(&normal), ArchiveBackend::NativeZip);
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

        /// A structurally valid single-entry zip whose compression method is
    /// unusual (9 = Deflate64), the shape the native reader refuses.
    fn write_zip_with_method(path: &Path, method: u16)
    {
        fn push_u16(bytes: &mut Vec<u8>, value: u16)
        {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        fn push_u32(bytes: &mut Vec<u8>, value: u32)
        {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let name = b"a";
        let mut bytes: Vec<u8> = Vec::new();
        push_u32(&mut bytes, ZIP_LOCAL_HEADER_SIGNATURE);
        push_u16(&mut bytes, ZIP_VERSION);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, method);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u16(&mut bytes, name.len() as u16);
        push_u16(&mut bytes, 0);
        bytes.extend_from_slice(name);
        let central_offset = bytes.len() as u32;
        push_u32(&mut bytes, ZIP_CENTRAL_HEADER_SIGNATURE);
        push_u16(&mut bytes, ZIP_VERSION);
        push_u16(&mut bytes, ZIP_VERSION);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, method);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u16(&mut bytes, name.len() as u16);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        bytes.extend_from_slice(name);
        let central_size = bytes.len() as u32 - central_offset;
        push_u32(&mut bytes, ZIP_END_SIGNATURE);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 1);
        push_u16(&mut bytes, 1);
        push_u32(&mut bytes, central_size);
        push_u32(&mut bytes, central_offset);
        push_u16(&mut bytes, 0);
        fs::write(path, bytes).fixture("the test fixture is created before this assertion reads it");
    }

    fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8>
    {
        let mut bytes = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(io::Cursor::new(&mut bytes));
            for (name, content) in entries
            {
                zip.start_file(*name, SimpleFileOptions::default()).fixture("start entry");
                zip.write_all(content).fixture("write entry");
            }
            zip.finish().fixture("finish zip");
        }
        return bytes;
    }

    #[test]
    fn a_russian_readme_saved_in_windows_1251_reads_as_russian()
    {
        // Russian modders save readmes from Notepad in Windows-1251. Every
        // legacy readme was read as Windows-1252, so `Установка` reached the
        // analysis and the readme view as `Óñòàíîâêà`. A Western readme with
        // an accented letter here and there still reads as Windows-1252.
        let root = test_root("readme_cp1251");
        let package = root.join("package");
        fs::create_dir_all(&package).fixture("create the package folder");
        let russian = "Установка: скопируйте папку «Машина» в modloader.";
        fs::write(package.join("readme.txt"), to_windows_1251(russian)).fixture("write the readme");
        let german = [b"Gr".as_slice(), &[GERMAN_SMALL_O_UMLAUT, GERMAN_SHARP_S], b"e: kopiere den Ordner."].concat();
        fs::write(package.join("liesmich.txt"), &german).fixture("write the German readme");

        let read = read_package_text_file(&package, "readme.txt", SAMPLE_READ_LIMIT).fixture("read the readme");
        assert_eq!(read.as_deref(), Some(russian));
        let read = read_package_text_file(&package, "liesmich.txt", SAMPLE_READ_LIMIT).fixture("read the German readme");
        assert_eq!(read.as_deref(), Some("Größe: kopiere den Ordner."));
        remove_directory_if_exists(&root).fixture("remove the fixture");
    }

    /// `text` in Windows-1251, for the ASCII and Russian letters and the
    /// guillemets the fixture uses.
    fn to_windows_1251(text: &str) -> Vec<u8>
    {
        return text
            .chars()
            .map(|character| match character
            {
                'А'..='я' => u8::try_from(u32::from(character).saturating_sub(u32::from('А')).saturating_add(CP1251_CAPITAL_A)).fixture("a Russian letter"),
                '«' => CP1251_LEFT_GUILLEMET,
                '»' => CP1251_RIGHT_GUILLEMET,
                _ => u8::try_from(character).fixture("an ASCII character"),
            })
            .collect();
    }

    /// Where Windows-1251 puts `А`; the Russian alphabet follows in order.
    const CP1251_CAPITAL_A: u32 = 0xC0;
    const CP1251_LEFT_GUILLEMET: u8 = 0xAB;
    const CP1251_RIGHT_GUILLEMET: u8 = 0xBB;
    /// `ö` and `ß` in Windows-1252.
    const GERMAN_SMALL_O_UMLAUT: u8 = 0xF6;
    const GERMAN_SHARP_S: u8 = 0xDF;

    #[test]
    fn a_zip_name_without_the_utf8_flag_extracts_under_the_name_it_stands_for()
    {
        // Linux's zip and macOS's Archive Utility store UTF-8 names without
        // the UTF-8 flag. The zip reader decodes every unflagged name as
        // CP437, so `Машина/` was listed, extracted and installed as
        // `╨£╨░╤ê╨╕╨╜╨░/`, and a readme naming the folder never matched it.
        let root = test_root("zip_unflagged_names");
        let package = root.join("names.zip");
        let name = "Машина/Инструкция.txt";
        write_zip_with_raw_names(&package, &[(name.as_bytes(), "readme")]);

        let entries = list_archive_entries_native(&package)
            .fixture("list the zip")
            .fixture("the native reader lists it");
        let listed: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
        assert!(listed.contains(&name), "listed as written: {listed:?}");
        let read = read_package_text_file(&package, name, SMALL_TEXT_LIMIT).fixture("read the entry");
        assert_eq!(read.as_deref(), Some("readme"), "the listed name reads the entry");
        let target = root.join("out");
        extract_archive_to_directory(&package, &target).fixture("extract the zip");
        let extracted = fs::read_to_string(target.join("Машина").join("Инструкция.txt"))
            .fixture("the entry extracts under its own name");
        assert_eq!(extracted, "readme");
        remove_directory_if_exists(&root).fixture("remove the fixture");
    }

    /// Write a zip whose entry names are `raw` bytes with the UTF-8 flag clear,
    /// as an archiver that does not mark its encoding writes them: the names
    /// are written as same-length ASCII placeholders, then replaced in place.
    fn write_zip_with_raw_names(path: &Path, entries: &[(&[u8], &str)])
    {
        let placeholders: Vec<String> = entries
            .iter()
            .enumerate()
            .map(|(index, (raw, _content))| format!("p{index:02}{}", "x".repeat(raw.len().saturating_sub(PLACEHOLDER_PREFIX_LENGTH))))
            .collect();
        let file = fs::File::create(path).fixture("create the zip");
        let mut zip = zip::ZipWriter::new(file);
        for ((_raw, content), placeholder) in entries.iter().zip(&placeholders)
        {
            zip.start_file(placeholder.as_str(), SimpleFileOptions::default()).fixture("start an entry");
            zip.write_all(content.as_bytes()).fixture("write an entry");
        }
        zip.finish().fixture("finish the zip");
        let mut bytes = fs::read(path).fixture("read the zip");
        for ((raw, _content), placeholder) in entries.iter().zip(&placeholders)
        {
            let needle = placeholder.as_bytes();
            let mut start = 0;
            while let Some(offset) = bytes[start..].windows(needle.len()).position(|window| window == needle)
            {
                let at = start + offset;
                bytes.splice(at..at + needle.len(), raw.iter().copied());
                start = at + raw.len();
            }
        }
        fs::write(path, bytes).fixture("write the renamed zip");
    }

    /// `p00`: the part of a placeholder name that numbers it.
    const PLACEHOLDER_PREFIX_LENGTH: usize = 3;
    /// Enough bytes to read the fixture's short text entries whole.
    const SMALL_TEXT_LIMIT: usize = 64;

    fn write_zip_package(path: &Path, entries: &[(&str, &str)])
    {
        let file = fs::File::create(path).fixture("the test fixture is created before this assertion reads it");
        let mut zip = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        for (name, text) in entries
        {
            zip.start_file(*name, options).fixture("the test fixture is created before this assertion reads it");
            zip.write_all(text.as_bytes()).fixture("the test fixture is created before this assertion reads it");
        }
        zip.finish().fixture("the test fixture is created before this assertion reads it");
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
        return root;
    }

    fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
    {
        if path.exists()
        {
            fs::remove_dir_all(path)?;
        }
        return Ok(());
    }
}
