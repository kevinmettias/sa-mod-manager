//! Grouping one category's entries into labeled sections for its viewer.

use super::{ContentCategory, ContentEntry, BTreeMap, modloader_folder};

/// Split entries (already filtered to one category) into labeled sections for a
/// tailored viewer. ModLoader groups by its sandboxed `modloader/<name>` folder
/// — the way ModLoader actually isolates mods; every other category groups by
/// the mod that ultimately wins those files. Groups and their rows keep a stable
/// (target-sorted) order for a predictable display.
pub(crate) fn group_entries<'a>(
    category: ContentCategory,
    entries: &[&'a ContentEntry],
) -> Vec<(String, Vec<&'a ContentEntry>)>
{
    let mut groups: BTreeMap<String, Vec<&'a ContentEntry>> = BTreeMap::new();
    for entry in entries
    {
        let key = if category == ContentCategory::ModLoader {
            modloader_folder(&entry.target)
        } else {
            entry.winner().to_string()
        };
        groups.entry(key).or_default().push(entry);
    }
    return groups.into_iter().collect();
}
