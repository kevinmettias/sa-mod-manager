//! The priorities that put a run's mod folders in their order.

use crate::capabilities::package_store::LEAST_PRIORITY_LIMIT;
#[cfg(test)]
use super::LoaderRules;
#[cfg(test)]
use std::collections::BTreeMap;

/// The middle of a scale, and what rounds a division to the nearest step.
const HALVES: i32 = 2;

/// The priority of the folder at `rank` of `count`, spread evenly from 1 to
/// `limit` so that later ones win. A folder alone sits in the middle, where a
/// person can still put another above or below it.
pub(crate) fn spread_priority(rank: usize, count: usize, limit: i32) -> i32
{
    let limit = limit.max(LEAST_PRIORITY_LIMIT);
    if count <= 1
    {
        return (limit / HALVES).clamp(1, limit);
    }
    let rank = i64::try_from(rank).unwrap_or(i64::MAX);
    let denom = i64::try_from(count.saturating_sub(1)).unwrap_or(i64::MAX);
    let numer = rank.saturating_mul(i64::from(limit).saturating_sub(1));
    let half = denom.checked_div(i64::from(HALVES)).unwrap_or(0);
    let step = numer
        .saturating_add(half)
        .checked_div(denom)
        .unwrap_or(0);
    let value = i32::try_from(step).unwrap_or(i32::MAX).saturating_add(1);
    return value.clamp(1, limit);
}

#[cfg(test)]
impl LoaderRules
{
    /// `existing` with the folders set to their priorities in `profile`. `None`
    /// when it says the same already.
    pub(crate) fn render_priority_ini(
        &self,
        existing: Option<&str>,
        profile: &str,
        limit: i32,
        folder_priorities: &BTreeMap<String, i32>,
    ) -> Option<String>
    {
        let payload = serde_json::json!({
            "existing": existing,
            "profile": profile,
            "limit": limit,
            "folder_priorities": folder_priorities,
        });
        return super::folder_config::answered_text(self.ask("render_priority_ini", payload), "rendered");
    }
}
