//! Per-mod content flags: the categories a mod touches and whether it wins or loses a conflict.

use super::{BTreeMap, BTreeSet, ContentCategory, ContentIndex};

/// What one mod contributes, distilled from the content index: what its files
/// are, whether it overwrites lower-priority mods, and whether any of its
/// files are overwritten by higher-priority ones. This drives the flags column
/// in the load-order list (MO2's content/conflict icons).
#[derive(Clone, Default)]
pub struct ModContentFlags
{
    /// What the files are, with the number of each, the most of them first. A
    /// file that a loader reads counts here as what it is.
    pub kinds: Vec<(ContentCategory, usize)>,
    /// The categories the files are listed under.
    pub categories: BTreeSet<ContentCategory>,
    pub overwrites_others: bool,
    pub overwritten: bool,
    pub file_count: usize,
}

impl ModContentFlags
{
    /// Whether a file of the mod is of this category, or listed under it.
    pub fn brings(&self, category: &ContentCategory) -> bool
    {
        return self.categories.contains(category) || self.kinds.iter().any(|(brought, _)| return brought == category);
    }

    fn count(&mut self, kind: &ContentCategory)
    {
        match self.kinds.iter_mut().find(|(known, _)| return known == kind)
        {
            Some((_, files)) => *files = files.saturating_add(1),
            None => self.kinds.push((kind.clone(), 1)),
        }
    }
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
        let kind = index.categories.kind_of(entry);
        for id in &entry.providers
        {
            let flags = map.entry(id.clone()).or_default();
            flags.count(&kind);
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
    for flags in map.values_mut()
    {
        flags.kinds.sort_by(|(one, few), (other, many)| return many.cmp(few).then_with(|| return one.cmp(other)));
    }
    return map;
}
