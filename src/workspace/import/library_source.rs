//! Stage a package's files beside a mod's library source and swap them in, keeping the previous source and control files until the import commits.

use super::{ensure_no_reparse_points, log_warn, Path, PathBuf, AppError, fs, copy_tree_contents, extract_archive_to_directory, safe_name, unix_now, ErrorContext, write_bytes_atomic};

pub(super) const MAX_IMPORT_STAGING_COLLISIONS: usize = 1000;

pub(super) fn stage_import_source(
    package: &Path,
    library_root: &Path,
    package_id: &str,
) -> Result<PathBuf, AppError>
{
    // A folder reaching outside itself through a link is refused, as a run
    // refuses it, not copied without what the link holds.
    if package.is_dir()
    {
        ensure_no_reparse_points(package)?;
    }
    let staged_source = unique_import_staging_path(library_root, package_id);
    fs::create_dir_all(&staged_source)?;

    let import_result = if package.is_dir() {
        copy_tree_contents(package, &staged_source)
    } else {
        extract_archive_to_directory(package, &staged_source)
    };

    if let Err(err) = import_result.and_then(|()| crate::parsing::strip_os_metadata(&staged_source))
    {
        remove_directory_if_exists(&staged_source)?;
        return Err(err);
    }

    return Ok(staged_source);
}

pub(super) fn unique_import_staging_path(library_root: &Path, package_id: &str) -> PathBuf
{
    let base = format!(".pending-source-{}-{}", safe_name(package_id), unix_now());
    for suffix in 0..MAX_IMPORT_STAGING_COLLISIONS
    {
        // literal: allow domain threshold is documented by the surrounding code
        let name = if suffix == 0 {
            base.clone()
        } else {
            format!("{base}-{suffix}")
        };
        let candidate = library_root.join(name);
        if !candidate.exists()
        {
            return candidate;
        }
    }
    return library_root.join(format!("{base}-fallback"));
}

/// Swap in a staged source with no control files to restore: a test helper
/// for the swap itself. Production callers use [`PendingSourceSwap`] so a
/// later failure can put the previous source and control files back.
#[cfg(test)]
pub(crate) fn replace_import_source(
    source_root: &Path,
    staged_source: &Path,
    package_id: &str,
) -> Result<(), AppError>
{
    PendingSourceSwap::begin(source_root, staged_source, package_id, &[])?.commit();
    return Ok(());
}

/// A library source swapped in by an import that has not finished. Until
/// `commit`, the previous source is kept aside and the import's control files
/// (import.json, mod.json) are remembered, so `abandon` returns the mod to
/// exactly its state before the import. Without this, a failure after the
/// swap (re-analysis, the manifest or mod.json write) left the new files
/// beside the old roots, and a run deployed them by roots that do not
/// describe them.
pub(crate) struct PendingSourceSwap
{
    pub(super) source_root: PathBuf,
    pub(super) replaced: Option<PathBuf>,
    pub(super) control_files: Vec<(PathBuf, Option<Vec<u8>>)>,
}

impl PendingSourceSwap
{
    pub(crate) fn begin(
        source_root: &Path,
        staged_source: &Path,
        package_id: &str,
        control_files: &[PathBuf],
    ) -> Result<Self, AppError>
    {
        let mut remembered = Vec::new();
        for path in control_files
        {
            if path.is_file()
            {
                let bytes = fs::read(path).with_context(|| format!("read {}", path.display()))?;
                remembered.push((path.clone(), Some(bytes)));
            }
            else if !path.exists()
            {
                remembered.push((path.clone(), None));
            }
        }
        let replaced_source = replacement_backup_path(source_root, package_id);
        if replaced_source.exists()
        {
            remove_directory_if_exists(&replaced_source)?;
        }
        let had_previous_source = source_root.exists();
        if had_previous_source
        {
            fs::rename(source_root, &replaced_source)?;
        }
        if let Err(err) = fs::rename(staged_source, source_root)
        {
            let previous_source = PreviousSourceState::from_exists(had_previous_source);
            restore_previous_source(source_root, &replaced_source, previous_source)?;
            return Err(AppError::Io(err));
        }
        return Ok(Self {
            source_root: source_root.to_path_buf(),
            replaced: had_previous_source.then_some(replaced_source),
            control_files: remembered,
        });
    }

    /// The import finished: the previous source is no longer needed. Failing
    /// to delete it leaves a `.replaced-source-*` directory gc sweeps.
    pub(crate) fn commit(self)
    {
        if let Some(replaced) = &self.replaced
            && let Err(err) = remove_directory_if_exists(replaced)
        {
            log_warn!("could not remove the replaced library source {}: {err}", replaced.display());
        }
    }

    /// Put back the previous source and control files.
    pub(crate) fn abandon(self) -> Result<(), AppError>
    {
        let previous_source = PreviousSourceState::from_exists(self.replaced.is_some());
        let replaced = self.replaced.clone().unwrap_or_default();
        restore_previous_source(&self.source_root, &replaced, previous_source)?;
        for (path, previous) in &self.control_files
        {
            match previous
            {
                Some(bytes) => {
                    if fs::read(path).ok().as_deref() != Some(bytes.as_slice())
                    {
                        write_bytes_atomic(path, bytes)?;
                    }
                }
                None => {
                    if path.is_file()
                    {
                        fs::remove_file(path)
                            .with_context(|| format!("remove {}", path.display()))?;
                    }
                }
            }
        }
        return Ok(());
    }
}

pub(super) fn replacement_backup_path(source_root: &Path, package_id: &str) -> PathBuf
{
    let parent = source_root.parent().unwrap_or_else(|| Path::new("."));
    return parent.join(format!(
        ".replaced-source-{}-{}",
        safe_name(package_id),
        unix_now()
    ));
}

pub(super) enum PreviousSourceState
{
    Present,
    Absent,
}

impl PreviousSourceState
{
    pub(super) fn from_exists(exists: bool) -> Self
    {
        return if exists { Self::Present } else { Self::Absent };
    }
}

pub(super) fn restore_previous_source(
    source_root: &Path,
    replaced_source: &Path,
    previous_source: PreviousSourceState,
) -> Result<(), AppError>
{
    if source_root.exists()
    {
        remove_directory_if_exists(source_root)?;
    }
    if matches!(previous_source, PreviousSourceState::Present) && replaced_source.exists()
    {
        fs::rename(replaced_source, source_root)?;
    }
    return Ok(());
}

pub(super) fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
{
    if path.exists()
    {
        fs::remove_dir_all(path)?;
    }
    return Ok(());
}
