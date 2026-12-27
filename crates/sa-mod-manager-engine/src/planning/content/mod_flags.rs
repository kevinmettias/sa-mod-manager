//! Per-mod content flags: the categories a mod touches and whether it wins or loses a conflict.

use super::{BTreeSet, ContentCategory, ContentIndex, BTreeMap};

/// What one mod contributes, distilled from the content index: the categories it
/// touches, whether it overwrites lower-priority mods, and whether any of its
/// files are overwritten by higher-priority ones. This drives the flags column
/// in the load-order list (MO2's content/conflict icons).
#[derive(Clone, Default)]
pub struct ModContentFlags
{
    pub categories: BTreeSet<ContentCategory>,
    pub overwrites_others: bool,
    pub overwritten: bool,
    pub file_count: usize,
}

/// Reduce a content index to per-mod flags keyed by mod id. Only mods that
/// appear in the index (enabled and readable) get an entry. Which copy wins is
/// what a run deploys: a winner the user chose beats the load order, and where
/// claims disagree no copy is deployed, so nobody wins.
pub fn per_mod_flags(index: &ContentIndex) -> BTreeMap<String, ModContentFlags>
{
    let mut map: BTreeMap<String, ModContentFlags> = BTreeMap::new();
    for entry in &index.entries
    {
        let winner = entry.deployed_winner();
        for id in &entry.providers
        {
            let flags = map.entry(id.clone()).or_default();
            flags.categories.insert(entry.category.clone());
            flags.file_count = flags.file_count.saturating_add(1);
            if !entry.is_conflict()
            {
                continue;
            }
            if winner == Some(id.as_str())
            {
                flags.overwrites_others = true;
            }
            else
            {
                flags.overwritten = true;
            }
        }
    }
    return map;
}
