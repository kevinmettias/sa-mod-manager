//! Makes sibling folders that hold the same payload, file for file, an option group each.

use super::{PackageEntry, GameAdapterId, EntryClassificationState, BTreeMap, BTreeSet, normalize_path, is_conditional_folder_name, MIN_EFFECTIVE, is_documentation_path, is_uninstall_path};

/// Sibling folders holding the same payload, file for file (`Chrome/wheels.dff`
/// beside `Black/wheels.dff`), are versions of one thing whatever their names.
/// San Andreas loads mod files by name (`ModLoader`, CLEO), so installed together
/// both copies load and which one the game shows is chance: each becomes an
/// option group, skipped until included. Documentation, uninstall trees and
/// data files `ModLoader` merges are no payload, and a conditional add-on stays
/// optional on its own. Other games tell content apart by folder too (two GTA V
/// `dlcpacks/<name>/dlc.rpf` are two add-ons), so the rule is San Andreas's.
pub(in crate::planning::analysis) fn mark_identical_payload_siblings(
    entries: &[PackageEntry],
    adapter: Option<GameAdapterId>,
    state: &mut EntryClassificationState,
)
{
    if adapter != Some(GameAdapterId::GtaSa)
    {
        return;
    }
    // Each folder's payload, relative to the folder.
    let mut payloads: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        if !is_name_matched_payload(&path)
        {
            continue;
        }
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        for depth in 1..parts.len()
        {
            let (Some(folder), Some(rest)) = (parts.get(..depth), parts.get(depth..)) else {
                continue;
            };
            let relative = rest.join("/").to_ascii_lowercase();
            payloads.entry(folder.join("/")).or_default().insert(relative);
        }
    }
    let mut versions: BTreeMap<(String, BTreeSet<String>), Vec<String>> = BTreeMap::new();
    for (folder, payload) in payloads
    {
        let (parent, name) = folder.rsplit_once('/').unwrap_or(("", folder.as_str()));
        if is_conditional_folder_name(&name.to_ascii_lowercase())
        {
            continue;
        }
        versions.entry((parent.to_string(), payload)).or_default().push(folder.clone());
    }
    // Folders another rule already offers as a choice keep that rule's hint.
    let alternatives: Vec<String> = versions
        .into_values()
        .filter(|folders| folders.len() >= MIN_EFFECTIVE)
        .flatten()
        .filter(|folder| !state.option_roots.contains(folder))
        .collect();
    if alternatives.is_empty()
    {
        return;
    }
    state.option_roots.extend(alternatives);
    state.context_hints.insert(
        "sibling folders hold the same files; they are versions of one mod — include one".to_string(),
    );
}

/// Whether a package file is payload San Andreas loads by its name: not
/// documentation, not an uninstall tree, not a data file `ModLoader` merges.
pub(in crate::planning::analysis) fn is_name_matched_payload(path: &str) -> bool
{
    return !is_documentation_path(path)
        && !is_uninstall_path(path)
        && !crate::planning::is_mergeable_game_resource_file(path);
}
