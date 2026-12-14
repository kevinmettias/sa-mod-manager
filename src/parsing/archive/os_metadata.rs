//! Removing what the operating system added to an extracted package (resource forks, folder metadata).

use super::{Path, AppError, fs, ErrorContext};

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
pub(super) fn remove_os_metadata(path: &Path, kind: fs::FileType) -> Result<(), AppError>
{
    if kind.is_dir()
    {
        return fs::remove_dir_all(path).with_context(|| format!("remove {}", path.display()));
    }
    return fs::remove_file(path).with_context(|| format!("remove {}", path.display()));
}
