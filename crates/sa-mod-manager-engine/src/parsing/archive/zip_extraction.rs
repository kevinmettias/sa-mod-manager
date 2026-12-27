//! Extracting a native zip to a folder, entry by entry across parallel workers.

use std::io::Read;
// this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use super::{log_warn, Path, AppError, open_zip, zip_entry_error, zip_entry_name, validate_archive_entry_paths, ExtractBudget, fs, enclosed_entry_path, io};

pub(super) fn validate_native_zip_entries(package: &Path) -> Result<(), AppError>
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

/// Cap on concurrent zip-extraction workers; disk I/O saturates before high
/// thread counts, so we stay modest.
pub(super) const MAX_EXTRACT_WORKERS: usize = 8;

pub(super) const MODE_TYPE_MASK: u32 = 0o170000;

pub(super) const MODE_SYMLINK: u32 = 0o120000;

pub(super) fn extract_zip_to_directory(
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

pub(super) fn extraction_worker_count(entry_count: usize) -> usize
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

pub(super) fn extract_zip_worker(context: ZipExtractContext<'_>, state: &ZipExtractWorkerState)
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

pub(super) fn record_first_error(slot: &Mutex<Option<AppError>>, err: AppError)
{
    let mut guard = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.is_none()
    {
        *guard = Some(err);
    }
}

#[derive(Clone, Copy)]
pub(super) struct ZipExtractContext<'a>
{
    pub(super) package: &'a Path,
    pub(super) target: &'a Path,
    pub(super) budget: &'a ExtractBudget,
}

pub(super) struct ZipExtractWorkerState
{
    pub(super) count: usize,
    pub(super) next: AtomicUsize,
    pub(super) first_error: Mutex<Option<AppError>>,
}

pub(super) fn extract_zip_entry(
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

pub(super) fn is_symlink_mode(mode: Option<u32>) -> bool
{
    return mode.map(|value| value & MODE_TYPE_MASK == MODE_SYMLINK)
        .unwrap_or(false);
}
