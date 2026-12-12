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
/// the 7-Zip-path equivalent of the native backend's `enclosed_name()` guard.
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
