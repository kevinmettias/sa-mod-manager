//! The other folders on this PC with the game that is open, such as another
//! edition of it. What the user made for one of them may serve the others.

use crate::game::discover_install_at;
use crate::prelude::{Path, PathBuf, fs};
use super::game_standings::game_folders;
use super::load_instances;

/// Those of them that have a `file` of this path in them. Only a folder with the
/// file is asked which game it holds: that is what takes time.
pub fn other_installs_with(game_root: &Path, file: &Path) -> Vec<PathBuf>
{
    let mut folders: Vec<PathBuf> = load_instances().into_iter().map(|instance| return PathBuf::from(instance.root)).collect();
    for library in game_folders(game_root)
    {
        let Ok(entries) = fs::read_dir(library) else
        {
            continue;
        };
        folders.extend(entries.filter_map(|entry| return Some(entry.ok()?.path())));
    }
    return with_the_same_game(game_root, file, folders, |folder| return discover_install_at(folder).map(|install| return install.adapter));
}

fn with_the_same_game<Game: PartialEq>(game_root: &Path, file: &Path, folders: Vec<PathBuf>, game_of: impl Fn(&Path) -> Option<Game>) -> Vec<PathBuf>
{
    let mut known: Vec<PathBuf> = game_root.canonicalize().into_iter().collect();
    let mut others = folders;
    others.retain(|folder| {
        let whole = folder.join(file).is_file().then(|| return folder.canonicalize().ok()).flatten();
        let is_new = whole.as_ref().is_some_and(|whole| return !known.contains(whole));
        known.extend(whole);
        return is_new;
    });
    if others.is_empty()
    {
        return others;
    }
    let open = game_of(game_root);
    others.retain(|folder| return open.is_some() && game_of(folder) == open);
    return others;
}

#[cfg(test)]
mod tests;
