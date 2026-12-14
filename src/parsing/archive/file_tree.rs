//! Recursive file collection and copying of a folder tree.

use super::{Path, AppError, fs, PathBuf, BTreeSet};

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

pub(super) fn collect_files_recursive_inner(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), AppError>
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
