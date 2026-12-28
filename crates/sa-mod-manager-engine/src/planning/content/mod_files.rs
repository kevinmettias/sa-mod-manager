//! The files of one mod, in the library or still in its package: what each is,
//! and where a run puts it.

use super::indexing::target_in_game;
use super::{AppError, ContentCategories, ContentCategory, IndexedMod, PackageEntry, Path, PathBuf, collect_files_recursive, path_from_package_root};

/// A file of a mod.
#[derive(Clone, Debug)]
pub struct ModFile
{
    /// Where the mod keeps it, with `/` between the folders.
    pub path: String,
    pub bytes: u64,
    /// Where a run puts it in the game. `None` where no install root takes it: it
    /// stays in the library, as the texts about a mod do.
    pub target: Option<String>,
    /// What it is in the game, for a file that gets there.
    pub kind: Option<ContentCategory>,
}

/// Every file of `kept`, in the order of the folders. What a file is follows from
/// where the first install root that takes it puts it.
pub fn files_of_mod(game_root: &Path, kept: &IndexedMod) -> Result<Vec<ModFile>, AppError>
{
    let categories = ContentCategories::of_game(game_root);
    let mut files = Vec::new();
    for file in collect_files_recursive(&kept.source_root)?
    {
        let Ok(path) = file.strip_prefix(&kept.source_root) else
        {
            continue;
        };
        files.push(placed(kept, &categories, path, file.metadata().map_or(0, |about| return about.len())));
    }
    return Ok(files);
}

/// The files of a package that is not unpacked, as the library would keep them, in
/// the order of the folders. The `source_root` of `kept` is empty.
pub fn files_of_package(game_root: &Path, kept: &IndexedMod, entries: &[PackageEntry]) -> Vec<ModFile>
{
    let categories = ContentCategories::of_game(game_root);
    let mut files: Vec<ModFile> = entries
        .iter()
        .filter(|entry| return !entry.is_dir)
        .map(|entry| return placed(kept, &categories, Path::new(&entry.path), entry.size))
        .collect();
    files.sort_by_cached_key(|file| return file.path.to_lowercase());
    return files;
}

/// The file at `path` in the mod, and where the first install root that takes it puts it.
fn placed(kept: &IndexedMod, categories: &ContentCategories, path: &Path, bytes: u64) -> ModFile
{
    let place = kept.roots.iter().find_map(|root| {
        let source = kept.source_root.join(part_named(path, &path_from_package_root(&root.source).ok()?)?);
        let target = target_in_game(kept, root, &source, &kept.source_root.join(path))?;
        return Some((categories.kind_at(&root.kind, &target), target));
    });
    let (kind, target) = place.unzip();
    return ModFile { path: path.to_string_lossy().replace('\\', "/"), bytes, target, kind };
}

/// The beginning of `path` that is `named`, as the disk spells it: the settings of
/// a mod may name its folder in other letters, which Windows takes for the same.
fn part_named(path: &Path, named: &Path) -> Option<PathBuf>
{
    let folded = |part: std::path::Component<'_>| return part.as_os_str().to_string_lossy().to_lowercase();
    let mut parts = path.components();
    return named
        .components()
        .map(|wanted| return parts.next().filter(|part| return folded(*part) == folded(wanted)))
        .collect();
}
