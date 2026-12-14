//! `.cleo` plugins sent to the folder the CLEO that will run loads them from.

use super::{InstallOperation, normalize_path, is_same_target_root, Path, PackageEntry};

/// Send `.cleo` plugins where the CLEO that will run loads them.
/// `CLEO/cleo_plugins` is CLEO 5's plugin folder; CLEO 4 reads plugins from
/// `CLEO/` only, and CLEO 5 still reads `CLEO/` as its legacy location.
/// A package that ships CLEO itself (`cleo.asi`) replaces the game's CLEO, so
/// its own layout decides: a plugin it keeps directly in its `cleo/` folder,
/// CLEO 4's layout, goes to `CLEO/`; one in `cleo/cleo_plugins` stays there.
/// Any other package follows the game's CLEO: on an older one, a root bound
/// for `cleo_plugins` goes to `CLEO/`. A game with CLEO 5, or with no CLEO
/// yet, keeps CLEO 5's layout.
pub(super) fn place_cleo_plugins_for_runtime(placement: &CleoPluginPlacement<'_>, operations: &mut [InstallOperation], warnings: &mut Vec<String>)
{
    let cleo = placement.game_root.join("CLEO");
    let plugins = cleo.join("cleo_plugins");
    let ships_cleo = placement.entries.iter().any(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        return !entry.is_dir && path.rsplit('/').next() == Some("cleo.asi");
    });
    let bound_for_plugins = operations
        .iter_mut()
        .filter(|operation| is_same_target_root(&operation.target_root, &plugins));
    if ships_cleo
    {
        for operation in bound_for_plugins.filter(|operation| is_cleo4_layout_plugin(&operation.source_root))
        {
            operation.target_root.clone_from(&cleo);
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
        operation.target_root.clone_from(&cleo);
        moved = moved.saturating_add(1);
    }
    if moved > 0
    {
        warnings.push(format!(
            "this game runs CLEO 4, which loads plugins from CLEO/ only: {moved} plugin root(s) install there instead of CLEO/cleo_plugins"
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
pub(super) fn is_cleo4_layout_plugin(source: &str) -> bool
{
    let source = normalize_path(source).to_ascii_lowercase();
    let mut parts = source.rsplit('/');
    let name = parts.next().unwrap_or_default();
    let parent = parts.next().unwrap_or_default();
    let is_plugin = Path::new(name).extension().is_some_and(|extension| extension.eq_ignore_ascii_case("cleo"));
    return name == "cleo" || (is_plugin && parent == "cleo");
}
