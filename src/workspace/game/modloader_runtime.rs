//! Package-driven ModLoader runtime paths: folder, ASI names, config and log.

use super::{Path, PathBuf};

pub(crate) struct ModloaderLayout
{
    pub(crate) folder: PathBuf,
    pub(crate) asi_names: Vec<String>,
    pub(crate) config_file: Option<PathBuf>,
    pub(crate) log: Option<PathBuf>,
}

pub(crate) fn modloader_layout(game_root: &Path) -> Option<ModloaderLayout>
{
    let context = crate::game::GameContext::resolve(game_root);
    let spec = context.infrastructure_spec()?;
    let runtime = spec.runtimes.iter().find(|runtime| runtime.kind == "modloader")?;
    let folder = game_root.join(&runtime.folder);
    let config_file = runtime.config_file.as_deref().map(|file| folder.join(file));
    let log = runtime.log_file.as_deref().map(|file| folder.join(file));
    let mut asi_names = vec![runtime.asi.clone()];
    let lower = runtime.asi.to_ascii_lowercase();
    if !asi_names.contains(&lower)
    {
        asi_names.push(lower);
    }
    return Some(ModloaderLayout {
        folder,
        asi_names,
        config_file,
        log,
    });
}
