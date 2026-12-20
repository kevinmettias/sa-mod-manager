//! `.cleo` plugins sent to the folder the CLEO that will run loads them from.

use super::{InstallOperation, normalize_path, is_same_target_root, Path, PackageEntry};
use crate::workspace::{CleoLayout, cleo_layout};

/// Send `.cleo` plugins where the CLEO that will run loads them.
/// `CLEO/cleo_plugins` is CLEO 5's plugin folder; CLEO 4 reads plugins from
/// `CLEO/` only, and CLEO 5 still reads `CLEO/` as its legacy location.
/// A package that ships CLEO itself (`CLEO.asi`) replaces the game's CLEO, so
/// its own layout decides: a plugin it keeps directly in its `cleo/` folder,
/// CLEO 4's layout, goes to `CLEO/`; one in `cleo/cleo_plugins` stays there.
/// Any other package follows the game's CLEO: on an older one, a root bound
/// for `cleo_plugins` goes to `CLEO/`. A game with CLEO 5, or with no CLEO
/// yet, keeps CLEO 5's layout.
pub(super) fn place_cleo_plugins_for_runtime(placement: &CleoPluginPlacement<'_>, operations: &mut [InstallOperation], warnings: &mut Vec<String>)
{
    let Some(layout) = cleo_layout(placement.game_root) else
    {
        return;
    };
    let cleo = &layout.folder;
    let plugins = &layout.plugins;
    let ships_cleo = placement.entries.iter().any(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        let name = path.rsplit('/').next().unwrap_or_default();
        return !entry.is_dir
            && layout
                .asi_names
                .iter()
                .any(|asi| asi.eq_ignore_ascii_case(name));
    });
    let bound_for_plugins = operations
        .iter_mut()
        .filter(|operation| is_same_target_root(&operation.target_root, plugins));
    if ships_cleo
    {
        for operation in bound_for_plugins.filter(|operation| is_cleo4_layout_plugin(&operation.source_root, &layout))
        {
            operation.target_root.clone_from(cleo);
        }
        return;
    }
    if !crate::workspace::is_legacy_cleo_runtime(placement.game_root)
    {
        return;
    }
    let mut moved = 0usize;
    for operation in bound_for_plugins
    {
        operation.target_root.clone_from(cleo);
        moved = moved.saturating_add(1);
    }
    if moved > 0
    {
        let cleo_target = cleo.strip_prefix(&layout.game_root).unwrap_or(cleo).display();
        let plugins_target = plugins.strip_prefix(&layout.game_root).unwrap_or(plugins).display();
        warnings.push(format!(
            "this game runs CLEO 4, which loads plugins from {cleo_target}/ only: {moved} plugin root(s) install there instead of {plugins_target}"
        ));
    }
}

/// The game a plan installs into and the package's own files, which say
/// whether it ships CLEO itself.
pub(super) struct CleoPluginPlacement<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) entries: &'a [PackageEntry],
}

/// Whether a root bound for the plugin folder holds plugins kept directly in
/// a `cleo/` folder, the CLEO 4 layout: one such plugin, or the `cleo/`
/// folder itself when every file in it is a plugin.
pub(super) fn is_cleo4_layout_plugin(source: &str, layout: &CleoLayout) -> bool
{
    let source = normalize_path(source).to_ascii_lowercase();
    let mut parts = source.rsplit('/');
    let name = parts.next().unwrap_or_default();
    let parent = parts.next().unwrap_or_default();
    let cleo_folder = layout
        .folder
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let is_plugin = layout.cleo5_plugin_extension.as_deref().is_some_and(|extension| {
        Path::new(name)
            .extension()
            .is_some_and(|value| value.eq_ignore_ascii_case(extension))
    });
    return name == cleo_folder || (is_plugin && parent == cleo_folder);
}
