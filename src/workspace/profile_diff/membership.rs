//! Index each profile's mods by id and summarize the mods only one profile carries.

use super::{ProfileJson, BTreeMap, ProfileModEntry, DiffModEntry};

pub(super) fn mods_by_id(profile: &ProfileJson) -> BTreeMap<&str, &ProfileModEntry>
{
    let mut by_id = BTreeMap::new();
    for entry in &profile.mods
    {
        by_id.insert(entry.id.as_str(), entry);
    }
    return by_id;
}

pub(super) fn summary_line(entry: &ProfileModEntry) -> DiffModEntry
{
    return DiffModEntry {
        id: entry.id.clone(),
        enabled: entry.enabled,
        load_order: entry.load_order,
    };
}

pub(super) fn sorted_summaries(mut entries: Vec<DiffModEntry>) -> Vec<DiffModEntry>
{
    entries.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    return entries;
}
