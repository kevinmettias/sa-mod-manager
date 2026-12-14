//! Where a file from an install root lands in its target: a folder root mirrors paths, a single-file root keeps the file name.

use super::{Path, RootShape, PathBuf};

/// The path a file occupies inside an install root's target: a folder root
/// mirrors the file's relative path, while a single-file root keeps its file
/// name in the target directory. `single_file` is decided once per root so the
/// copy hot loop does not re-stat the source for every file.
pub(crate) fn install_root_relative(file: &Path, source: &Path, shape: RootShape) -> PathBuf
{
    if shape.is_single_file()
    {
        return file.file_name().map(PathBuf::from).unwrap_or_default();
    }
    return file.strip_prefix(source).unwrap_or(file).to_path_buf();
}

pub(crate) fn install_root_destination(
    file: &Path,
    source: &Path,
    target_root: &Path,
    single_file: RootShape,
) -> PathBuf
{
    let install_root_relative_value = install_root_relative(file, source, single_file);
    return target_root.join(install_root_relative_value);
}
