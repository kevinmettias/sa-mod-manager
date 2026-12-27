//! Script-runtime plugins sent to the folder the runtime that will run loads them from.

use super::{InstallOperation, normalize_path, is_same_target_root, Path, PackageEntry};
use crate::workspace::{ScriptRuntimeLayout, installed_plugin_folder, legacy_generation, script_runtime_layout};

/// Send plugins where the script runtime that will run them loads them. A
/// package that ships the runtime itself replaces the game's, so its own layout
/// decides: plugins it keeps directly in the runtime's folder follow the
/// `legacy` generation, and any others stay where the package data places them.
/// Every other package follows the generation the game has: roots bound for the
/// plugin folder go to the one that generation loads from. A game with no such
/// runtime yet keeps the declared placement.
pub(super) fn place_script_plugins_for_runtime(placement: &ScriptPluginPlacement<'_>, operations: &mut [InstallOperation], warnings: &mut Vec<String>)
{
    let Some(layout) = script_runtime_layout(placement.game_root) else
    {
        return;
    };
    let plugins = &layout.plugins;
    let ships_runtime = placement.entries.iter().any(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        let name = path.rsplit('/').next().unwrap_or_default();
        return !entry.is_dir
            && layout
                .library_names
                .iter()
                .any(|library| library.eq_ignore_ascii_case(name));
    });
    let bound_for_plugins = operations
        .iter_mut()
        .filter(|operation| is_same_target_root(&operation.target_root, plugins));
    if ships_runtime
    {
        let Some(legacy) = legacy_generation(&layout) else
        {
            return;
        };
        for operation in bound_for_plugins.filter(|operation| is_legacy_layout_plugin(&operation.source_root, &layout))
        {
            operation.target_root.clone_from(&legacy.plugins);
        }
        return;
    }
    let Some(loaded_from) = installed_plugin_folder(&layout) else
    {
        return;
    };
    let mut moved = 0usize;
    for operation in bound_for_plugins
    {
        operation.target_root.clone_from(&loaded_from);
        moved = moved.saturating_add(1);
    }
    if moved > 0
    {
        let in_game = |folder: &Path| {
            return folder.strip_prefix(&layout.game_root).unwrap_or(folder).display().to_string();
        };
        warnings.push(format!(
            "this game's script runtime loads plugins from {}/ only: {moved} plugin root(s) install there instead of {}",
            in_game(&loaded_from),
            in_game(plugins)
        ));
    }
}

/// The game a plan installs into and the package's own files, which say
/// whether it ships the runtime itself.
pub(super) struct ScriptPluginPlacement<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) entries: &'a [PackageEntry],
}

/// Whether a root bound for the plugin folder holds plugins kept directly in a
/// folder named like the runtime's, as the `legacy` generation loads them: one
/// such plugin, or that folder itself when every file in it is a plugin.
fn is_legacy_layout_plugin(source: &str, layout: &ScriptRuntimeLayout) -> bool
{
    let source = normalize_path(source).to_ascii_lowercase();
    let mut parts = source.rsplit('/');
    let name = parts.next().unwrap_or_default();
    let parent = parts.next().unwrap_or_default();
    let runtime_folder = layout
        .folder
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let is_plugin = layout.plugin_extension.as_deref().is_some_and(|extension| {
        Path::new(name)
            .extension()
            .is_some_and(|value| value.eq_ignore_ascii_case(extension))
    });
    return name == runtime_folder || (is_plugin && parent == runtime_folder);
}
