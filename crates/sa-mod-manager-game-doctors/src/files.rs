//! Recursive file collection for the game doctor checks.

use sa_mod_manager_file_system::sandbox_fs as fs;
use std::path::{Path, PathBuf};

pub(crate) fn collect_files_recursive(root: &Path) -> Result<Vec<PathBuf>, std::io::Error>
{
    if fs::is_file(&root)
    {
        return Ok(vec![root.to_path_buf()]);
    }
    let mut files = Vec::new();
    collect_files_recursive_inner(root, &mut files)?;
    files.sort();
    return Ok(files);
}

fn collect_files_recursive_inner(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), std::io::Error>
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

pub(crate) fn count_files(root: &Path) -> usize
{
    return collect_files_recursive(root)
        .map(|files| files.len())
        .unwrap_or(0);
}

/// The last part of a path, for a line that has no room for all of it.
pub(crate) fn file_name(path: &Path) -> String
{
    return path.file_name().map(|name| return name.to_string_lossy().into_owned()).unwrap_or_default();
}
