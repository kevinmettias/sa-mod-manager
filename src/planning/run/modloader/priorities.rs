//! The loader's priority numbers for a profile's folders: from load-order rank, then the profile's pinned overrides.

use super::super::super::content::{LoaderFolders, effective_install_roots, spread_priority};
use super::{ProfileModEntry, AppError, BTreeSet, read_mod_config_json, is_mod_config_deployable, solve_folder_order, BTreeMap, ModConfigJson, ProfileRootOverride};

/// Assign each mod in the loader's folder a priority from its rank in the
/// (already load-order-sorted) profile: later mods get higher priority so they
/// win, matching how later mods overwrite in the manager's own materialize order.
/// Mods with no target in a folder of the loader's contribute nothing.
pub(in crate::planning::run) fn modloader_folder_priorities(
    entries: &[ProfileModEntry],
    ini_limit: i32,
    loader_folders: &LoaderFolders,
) -> Result<FolderPriorities, AppError>
{
    let mut mods_folders: Vec<BTreeSet<String>> = Vec::new();
    for entry in entries
    {
        // The profile entry decides whether the mod runs; mod.json's own flag
        // can still be true for a mod the user disabled only in this profile.
        if !entry.enabled
        {
            continue;
        }
        let config = read_mod_config_json(&entry.config)?;
        // A mod the run skips (disabled in its mod.json, or held for review)
        // gets no priority: ranked, its folder loaded wherever it already sat.
        if !is_mod_config_deployable(&config)
        {
            continue;
        }
        let folders = modloader_folders_of(&config, &entry.root_overrides, loader_folders);
        if !folders.is_empty()
        {
            mods_folders.push(folders);
        }
    }

    let ordered_folders = solve_folder_order(loader_folders.game_root(), &mods_folders)?;
    let count = ordered_folders.len();
    // The loader clamps every priority to its limit; more folders than the
    // limit allows need a higher one, or neighbours tie (the render raises it).
    let limit = ini_limit.max(i32::try_from(count).unwrap_or(i32::MAX));
    let mut folder_priorities = BTreeMap::new();
    for (rank, folder) in ordered_folders.iter().enumerate()
    {
        let spread_priority_value = spread_priority(rank, count, limit);
        folder_priorities.insert(folder.clone(), spread_priority_value);
    }
    return Ok(FolderPriorities {
        priorities: folder_priorities,
        limit,
    });
}

/// Layer a profile's loader priority overrides on its load-order
/// priorities. A positive value pins that folder's priority, and raises the
/// limit when it is higher: clamped, a pin above the limit landed where the
/// load order's last folder already sat, the two tied, and the loader's
/// folder-name tie-break decided instead of the pin. Zero or less disables the
/// folder in the loader though its files stay installed.
pub(in crate::planning::run) fn apply_folder_overrides(
    folders: &mut FolderPriorities,
    overrides: &BTreeMap<String, i32>,
    ignore_folders: &mut Vec<String>,
)
{
    for (folder, priority) in overrides
    {
        let present = folders
            .priorities
            .keys()
            .find(|existing| existing.eq_ignore_ascii_case(folder))
            .cloned();
        if *priority > 0
        {
            // A pin for a folder the profile does not run changes nothing.
            let Some(key) = present else {
                continue;
            };
            folders.limit = folders.limit.max(*priority);
            folders.priorities.insert(key, *priority);
            continue;
        }
        let ignored = match present
        {
            Some(key) =>
            {
                folders.priorities.remove(&key);
                key
            }
            None => folder.clone(),
        };
        let listed = ignore_folders.iter().any(|existing| existing.eq_ignore_ascii_case(&ignored));
        if !listed
        {
            ignore_folders.push(ignored);
        }
    }
}

/// The loader priority of each of a profile's folders, and the
/// `PriorityLimit` that keeps them distinct: the ini's own, or the folder
/// count when there are more folders than it allows.
pub(in crate::planning::run) struct FolderPriorities
{
    pub(in crate::planning::run) priorities: BTreeMap<String, i32>,
    pub(in crate::planning::run) limit: i32,
}

/// The folders below the loader's own that a mod config installs into, after
/// the profile's per-root overrides are applied.
pub(crate) fn modloader_folders_of(
    config: &ModConfigJson,
    overrides: &BTreeMap<String, ProfileRootOverride>,
    loader_folders: &LoaderFolders,
) -> BTreeSet<String>
{
    let roots = effective_install_roots(&config.install_roots, overrides);
    return roots
        .iter()
        .filter_map(|root| return loader_folders.mod_folder(&root.target))
        .collect();
}
