//! ModLoader priority rendering through the package-declared `modloader_ini`
//! plugin operation.

use std::collections::BTreeMap;

pub(crate) const MODLOADER_PRIORITY_MIN: i32 = 1;
pub(crate) const MODLOADER_PRIORITY_PAIR_DIVISOR_I32: i32 = 2;
pub(crate) const MODLOADER_PRIORITY_PAIR_DIVISOR_I64: i64 = 2;

pub(crate) fn spread_priority(rank: usize, count: usize, limit: i32) -> i32
{
    let limit = limit.max(MODLOADER_PRIORITY_PAIR_DIVISOR_I32);
    if count <= 1
    {
        return (limit / MODLOADER_PRIORITY_PAIR_DIVISOR_I32).clamp(1, limit);
    }
    let rank = i64::try_from(rank).unwrap_or(i64::MAX);
    let denom = i64::try_from(count.saturating_sub(1)).unwrap_or(i64::MAX);
    let numer = rank.saturating_mul(i64::from(limit).saturating_sub(1));
    let step = numer
        .saturating_add(denom / MODLOADER_PRIORITY_PAIR_DIVISOR_I64)
        .checked_div(denom)
        .unwrap_or(0);
    let value = i32::try_from(step).unwrap_or(i32::MAX).saturating_add(1);
    return value.clamp(1, limit);
}

pub(crate) fn render_modloader_priority_ini(
    existing: Option<&str>,
    profile: &str,
    limit: i32,
    folder_priorities: &BTreeMap<String, i32>,
) -> Option<String>
{
    let priorities = serde_json::to_value(folder_priorities).ok()?;
    let mut payload = serde_json::json!({
        "existing": existing,
        "profile": profile,
        "limit": limit,
        "folder_priorities": priorities,
    });
    let response = super::invoke_modloader_ini("render_priority_ini", &mut payload)?;
    return response
        .get("rendered")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
}
