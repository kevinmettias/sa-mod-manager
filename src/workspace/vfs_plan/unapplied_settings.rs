//! What a run applies on top of its copies that a VFS mount leaves out: the profile's line patches and its `ModLoader` order.

use super::{Path, state_directory, safe_name, read_profile_json};

/// What a run applies on top of the files it copies that a mount leaves out:
/// the profile's line patches and the ModLoader order it writes into
/// `modloader.ini`. A VFS launch shows the game the copies alone.
pub(crate) fn settings_a_mount_leaves_out(game_root: &Path, profile_name: &str) -> Vec<String>
{
    let mut notes = Vec::new();
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let patched = read_profile_json(&profile_path)
        .ok()
        .and_then(|profile| crate::planning::parse_profile_patches(&profile.extra).ok())
        .map(|patches| patches.len())
        .unwrap_or(0);
    if patched > 0
    {
        notes.push(format!(
            "{patched} file(s) the profile patches are not patched in a VFS launch; a run or an environment launch applies the patches"
        ));
    }
    let ordered = super::super::modloader_priority::profile_modloader_priorities(game_root, profile_name)
        .map(|priorities| priorities.by_folder.len())
        .unwrap_or(0);
    if ordered > 0
    {
        let loader_label = crate::model::ContentCategory::viewer_label(
            crate::model::ContentViewerKind::LoaderFolders,
            "Loader",
        );
        let loader_config = crate::workspace::modloader_layout(game_root)
            .and_then(|layout| layout.config_file)
            .map(|path| {
                return path
                    .strip_prefix(game_root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
            })
            .unwrap_or_else(|| format!("the {loader_label} config"));
        notes.push(format!(
            "{loader_label} orders the profile's {ordered} folder(s) by its own priorities in a VFS launch; a run writes the profile's order and pinned priorities into {loader_config}"
        ));
    }
    return notes;
}
