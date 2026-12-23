//! Per-mod content flags: the categories a mod touches and whether it wins or loses a conflict.

use super::{BTreeSet, ContentCategory, ContentIndex, BTreeMap};

/// What one mod contributes, distilled from the content index: the categories it
/// touches, whether it overwrites lower-priority mods, and whether any of its
/// files are overwritten by higher-priority ones. This drives the flags column
/// in the load-order list (MO2's content/conflict icons).
#[derive(Clone, Default)]
pub(crate) struct ModContentFlags
{
    pub(crate) categories: BTreeSet<ContentCategory>,
    pub(crate) overwrites_others: bool,
    pub(crate) overwritten: bool,
    pub(crate) file_count: usize,
}

/// Reduce a content index to per-mod flags keyed by mod id. Only mods that
/// appear in the index (enabled and readable) get an entry.
pub(crate) fn per_mod_flags(index: &ContentIndex) -> BTreeMap<String, ModContentFlags>
{
    let mut map: BTreeMap<String, ModContentFlags> = BTreeMap::new();
    for entry in &index.entries
    {

        let last = entry.providers.len().saturating_sub(1);
        for (position, id) in entry.providers.iter().enumerate()
        {
            let flags = map.entry(id.clone()).or_default();
            flags.categories.insert(entry.category.clone());
            flags.file_count = flags.file_count.saturating_add(1);
            let conflict = ProviderConflict::from_positions(ProviderConflictPresence::from_count(entry.providers.len()), position, last);
            mark_provider_conflict(flags, conflict);
        }
    }
    return map;
}

pub(super) fn mark_provider_conflict(flags: &mut ModContentFlags, conflict: ProviderConflict)
{
    match conflict
    {
        ProviderConflict::None => {}
        ProviderConflict::Winner => flags.overwrites_others = true,
        ProviderConflict::Loser => flags.overwritten = true,
    }
}

pub(super) enum ProviderConflictPresence
{
    SingleProvider,
    MultipleProviders,
}

impl ProviderConflictPresence
{
    pub(super) fn from_count(provider_count: usize) -> Self
    {
        return if provider_count > 1
        {
            Self::MultipleProviders
        }
        else
        {
            Self::SingleProvider
        };
    }
}

pub(super) enum ProviderConflict
{
    None,
    Winner,
    Loser,
}

impl ProviderConflict
{
    pub(super) fn from_positions(presence: ProviderConflictPresence, position: usize, last: usize) -> Self
    {
        return match presence
        {
            ProviderConflictPresence::SingleProvider => Self::None,
            ProviderConflictPresence::MultipleProviders if position == last => Self::Winner,
            ProviderConflictPresence::MultipleProviders => Self::Loser,
        };
    }
}
