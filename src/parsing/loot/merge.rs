//! Merging a later LOOT document (a userlist) into an earlier one (a masterlist).

use super::LootRules;

/// Merge another LOOT document into `target` the way LOOT combines a
/// masterlist and a userlist: a plugin rule unions its ordering lists (a later
/// document adds to an earlier one) and a later group assignment wins; group
/// rules union their `after` lists. An unlisted plugin still falls to the
/// default group at translation time.
pub(crate) fn merge_loot_rules(target: &mut LootRules, addition: LootRules)
{
    for rule in addition.plugins
    {
        let existing = target
            .plugins
            .iter_mut()
            .find(|candidate| candidate.name.eq_ignore_ascii_case(&rule.name));
        if let Some(existing) = existing
        {
            extend_unique(&mut existing.after, rule.after);
            extend_unique(&mut existing.before, rule.before);
            extend_unique(&mut existing.required, rule.required);
            if rule.group.is_some()
            {
                existing.group = rule.group;
            }
            continue;
        }
        target.plugins.push(rule);
    }
    for group in addition.groups
    {
        let existing = target
            .groups
            .iter_mut()
            .find(|candidate| candidate.name.eq_ignore_ascii_case(&group.name));
        if let Some(existing) = existing
        {
            extend_unique(&mut existing.after, group.after);
            continue;
        }
        target.groups.push(group);
    }
}

pub(super) fn extend_unique(target: &mut Vec<String>, addition: Vec<String>)
{
    for item in addition
    {
        if !target.iter().any(|known| known.eq_ignore_ascii_case(&item))
        {
            target.push(item);
        }
    }
}
