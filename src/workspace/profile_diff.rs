use crate::prelude::*;

mod report_rows;
mod membership;
mod relative_order;
mod order_rules;
mod text_rendering;

pub(crate) use self::report_rows::{
    DiffModEntry, EnabledChange, LoadOrderChange, OrderRuleChange, RelativeOrderChange,
};
use self::membership::{mods_by_id, sorted_summaries, summary_line};
use self::relative_order::{common_enabled_ids, rank_map, relative_order_changes};
use self::order_rules::order_rule_changes;
pub(crate) use self::text_rendering::render_profile_diff;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProfileDiffReport
{
    pub(crate) left: String,
    pub(crate) right: String,
    pub(crate) left_mods: usize,
    pub(crate) right_mods: usize,
    pub(crate) left_enabled: usize,
    pub(crate) right_enabled: usize,
    pub(crate) only_left: Vec<DiffModEntry>,
    pub(crate) only_right: Vec<DiffModEntry>,
    pub(crate) enabled_changes: Vec<EnabledChange>,
    pub(crate) load_order_changes: Vec<LoadOrderChange>,
    pub(crate) relative_order_changes: Vec<RelativeOrderChange>,
    pub(crate) order_rule_changes: Vec<OrderRuleChange>,
}

impl ProfileDiffReport
{
    pub(crate) fn has_differences(&self) -> bool
    {
        return !self.only_left.is_empty()
            || !self.only_right.is_empty()
            || !self.enabled_changes.is_empty()
            || !self.load_order_changes.is_empty()
            || !self.relative_order_changes.is_empty()
            || !self.order_rule_changes.is_empty();
    }
}

/// Compare two profiles by mod id: membership, enabled state, raw load order,
/// the rank among mods both profiles enable, relative order flips, and
/// profile-scoped ordering rules.
pub(crate) fn collect_profile_diff(
    game_root: &Path,
    left_name: &str,
    right_name: &str,
) -> Result<ProfileDiffReport, AppError>
{
    let left = load_profile_for_edit(game_root, left_name)?;
    let right = load_profile_for_edit(game_root, right_name)?;
    let left_by_id = mods_by_id(&left);
    let right_by_id = mods_by_id(&right);

    let only_left = left_by_id
        .values()
        .filter(|entry| !right_by_id.contains_key(entry.id.as_str()))
        .map(|entry| summary_line(entry))
        .collect();
    let only_right = right_by_id
        .values()
        .filter(|entry| !left_by_id.contains_key(entry.id.as_str()))
        .map(|entry| summary_line(entry))
        .collect();

    let mut enabled_changes = Vec::new();
    let mut load_order_changes = Vec::new();
    for (id, left_entry) in &left_by_id
    {
        let Some(right_entry) = right_by_id.get(id) else
        {
            continue;
        };
        if left_entry.enabled != right_entry.enabled
        {
            enabled_changes.push(EnabledChange {
                id: id.to_string(),
                left: left_entry.enabled,
                right: right_entry.enabled,
            });
        }
        // A disabled mod's number never decides a load order; report it only
        // when one side actually loads it.
        // condition-shape: allow: the operands state the one rule load-order reporting follows; a name would restate the rule
        if left_entry.load_order != right_entry.load_order
            && (left_entry.enabled || right_entry.enabled)
        {
            load_order_changes.push(LoadOrderChange {
                id: id.to_string(),
                left: left_entry.load_order,
                right: right_entry.load_order,
                left_rank: None,
                right_rank: None,
            });
        }
    }
    enabled_changes.sort_by(|left, right| left.id.cmp(&right.id));
    load_order_changes.sort_by(|left, right| left.id.cmp(&right.id));

    let common_enabled = common_enabled_ids(&left_by_id, &right_by_id);
    let left_rank = rank_map(&common_enabled, &left_by_id);
    let right_rank = rank_map(&common_enabled, &right_by_id);
    for change in &mut load_order_changes
    {
        change.left_rank = left_rank.get(change.id.as_str()).copied();
        change.right_rank = right_rank.get(change.id.as_str()).copied();
    }

    let relative_order_changes = relative_order_changes(&common_enabled, &left_by_id, &right_by_id);
    let order_rule_changes = order_rule_changes(&left, &right);
    return Ok(ProfileDiffReport {
        left: left_name.to_string(),
        right: right_name.to_string(),
        left_mods: left.mods.len(),
        right_mods: right.mods.len(),
        left_enabled: left.mods.iter().filter(|entry| entry.enabled).count(),
        right_enabled: right.mods.iter().filter(|entry| entry.enabled).count(),
        only_left: sorted_summaries(only_left),
        only_right: sorted_summaries(only_right),
        enabled_changes,
        load_order_changes,
        relative_order_changes,
        order_rule_changes,
    });
}

#[cfg(test)]
mod tests;
