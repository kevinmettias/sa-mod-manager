//! Plain-text rendering of a profile diff report for the CLI.

use super::{ProfileDiffReport, DiffModEntry};

pub(super) const RELATIVE_ORDER_SAMPLE_LIMIT: usize = 40;

/// Text rendering for the CLI. The JSON report carries every row; this view
/// caps the pair list because a large reshuffle can flip hundreds of pairs.
pub(crate) fn render_profile_diff(report: &ProfileDiffReport) -> String
{
    let mut rows = vec![
        format!("profile diff: {} -> {}", report.left, report.right),
        format!(
            "mods: {} ({} enabled) -> {} ({} enabled)",
            report.left_mods, report.left_enabled, report.right_mods, report.right_enabled
        ),
    ];
    if !report.has_differences()
    {
        rows.push("identical mod membership, enabled state and load order".to_string());
        return rows.join("\n");
    }
    let only_left = render_mod_entries("only in left", &report.only_left);
    rows.extend(only_left);
    let only_right = render_mod_entries("only in right", &report.only_right);
    rows.extend(only_right);
    if !report.enabled_changes.is_empty()
    {
        rows.push(format!("enabled state differs ({}):", report.enabled_changes.len()));
        for change in &report.enabled_changes
        {
            rows.push(format!(
                "  {}: left {}, right {}",
                change.id,
                on_off(change.left),
                on_off(change.right)
            ));
        }
    }
    if !report.load_order_changes.is_empty()
    {
        rows.push(format!("load order differs ({}):", report.load_order_changes.len()));
        for change in &report.load_order_changes
        {
            rows.push(format!(
                "  {}: {} -> {}{}",
                change.id,
                change.left,
                change.right,
                rank_suffix(change.left_rank, change.right_rank)
            ));
        }
    }
    if !report.relative_order_changes.is_empty()
    {
        rows.push(format!(
            "relative order flips ({}):",
            report.relative_order_changes.len()
        ));
        let limit = RELATIVE_ORDER_SAMPLE_LIMIT;
        for change in report.relative_order_changes.iter().take(limit)
        {
            rows.push(format!(
                "  {} / {}: left {}, right {}",
                change.first,
                change.second,
                before_after(change.left_first_before_second),
                before_after(change.right_first_before_second)
            ));
        }
        let remaining = report.relative_order_changes.len().saturating_sub(limit);
        if remaining > 0
        {
            rows.push(format!("  (+{remaining} more; use --json for all)"));
        }
    }
    if !report.order_rule_changes.is_empty()
    {
        rows.push(format!("order rules differ ({}):", report.order_rule_changes.len()));
        for change in &report.order_rule_changes
        {
            let place = match (change.left, change.right)
            {
                (true, false) => "only in left",
                (false, true) => "only in right",
                _ => "in both",
            };
            rows.push(format!(
                "  {} before {}: {place}",
                change.before, change.after
            ));
        }
    }
    return rows.join("\n");
}

pub(super) fn render_mod_entries(label: &str, entries: &[DiffModEntry]) -> Vec<String>
{
    if entries.is_empty()
    {
        return Vec::new();
    }
    let mut rows = vec![format!("{label} ({}):", entries.len())];
    for entry in entries
    {
        rows.push(format!(
            "  {}  order {}  {}",
            entry.id,
            entry.load_order,
            on_off(entry.enabled)
        ));
    }
    return rows;
}

pub(super) fn on_off(value: bool) -> &'static str
{
    return if value { "on" } else { "off" };
}

pub(super) fn rank_suffix(left: Option<usize>, right: Option<usize>) -> String
{
    return match (left, right)
    {
        (Some(left), Some(right)) => format!(" (rank {left} -> {right})"),
        _ => String::new(),
    };
}

pub(super) fn before_after(first_before_second: bool) -> &'static str
{
    return if first_before_second
    {
        "first before second"
    }
    else
    {
        "second before first"
    };
}
