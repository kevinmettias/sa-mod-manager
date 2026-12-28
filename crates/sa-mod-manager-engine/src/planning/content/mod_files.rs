//! The files one mod keeps in the library: what each is, and whether a run copies it.

use super::indexing::target_in_game;
use super::{AppError, ContentCategories, ContentCategory, IndexedMod, Path, PathBuf, collect_files_recursive, path_from_package_root};

/// A file of a mod.
#[derive(Clone, Debug)]
pub struct ModFile
{
    /// Where the mod keeps it, with `/` between the folders.
    pub path: String,
    pub bytes: u64,
    /// What it is in the game. `None` where no install root takes it: it stays in the
    /// library, as the texts about a mod do.
    pub kind: Option<ContentCategory>,
}

/// Every file of `kept`, in the order of the folders. What a file is follows from
/// where the first install root that takes it puts it.
pub fn files_of_mod(game_root: &Path, kept: &IndexedMod) -> Result<Vec<ModFile>, AppError>
{
    let categories = ContentCategories::of_game(game_root);
    let kind_of = |path: &Path| {
        return kept.roots.iter().find_map(|root| {
            let source = kept.source_root.join(part_named(path, &path_from_package_root(&root.source).ok()?)?);
            let target = target_in_game(kept, root, &source, &kept.source_root.join(path))?;
            return Some(categories.kind_at(&root.kind, &target));
        });
    };
    let mut files = Vec::new();
    for file in collect_files_recursive(&kept.source_root)?
    {
        let Ok(path) = file.strip_prefix(&kept.source_root) else
        {
            continue;
        };
        files.push(ModFile {
            path: path.to_string_lossy().replace('\\', "/"),
            bytes: file.metadata().map_or(0, |about| return about.len()),
            kind: kind_of(path),
        });
    }
    return Ok(files);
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
