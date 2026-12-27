//! Package-driven ModLoader runtime paths: folder, ASI names, config and log.

use super::{Path, PathBuf};
use crate::model::RuntimeCapability;

pub struct FolderLoaderLayout
{
    /// What the game's package calls the loader.
    pub name: String,
    pub folder: PathBuf,
    pub(crate) folder_relative: String,
    pub(crate) library_names: Vec<String>,
    pub(crate) infrastructure_files: Vec<String>,
    pub config_file: Option<PathBuf>,
    pub log: Option<PathBuf>,
}

/// What the game's package calls its priority loader, for a message.
pub fn loader_label(game_root: &Path) -> String
{
    return crate::planning::LoaderFolders::of_game(game_root).label().to_string();
}

pub fn folder_loader_layout(game_root: &Path) -> Option<FolderLoaderLayout>
{
    let context = crate::game::GameContext::resolve(game_root);
    let spec = context.infrastructure_spec()?;
    let runtime = spec.runtime_with(RuntimeCapability::FolderPriorities)?;
    let folder = game_root.join(&runtime.folder);
    let config_file = runtime.config_file.as_deref().map(|file| folder.join(file));
    let log = runtime.log_file.as_deref().map(|file| folder.join(file));
    let mut library_names = vec![runtime.library.clone()];
    let lower = runtime.library.to_ascii_lowercase();
    if !library_names.contains(&lower)
    {
        library_names.push(lower);
    }
    return Some(FolderLoaderLayout {
        name: runtime.name.clone(),
        folder,
        folder_relative: runtime.folder.clone(),
        library_names,
        infrastructure_files: runtime.infrastructure_files.clone(),
        config_file,
        log,
    });
}
