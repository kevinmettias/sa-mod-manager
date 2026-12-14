//! Readme `load after`/`load before` statements turned into ordering constraints.

use crate::planning::LoadOrderConstraint;
use super::{ReadmeOrderEntry, MatchableMod, ConstraintReport, match_mods, LOAD_ORDER_STATUS_MISSING, report_for_constraint, LOAD_ORDER_STATUS_SAME_MOD, Oriented};

pub(super) const LOAD_ORDER_CONSTRAINT_README: &str = "readme";

pub(super) struct ReadmeOrderContext<'a>
{
    pub(super) entry_id: &'a str,
    pub(super) orders: &'a [ReadmeOrderEntry],
    pub(super) matchable: &'a [MatchableMod],
}

pub(super) struct ReadmeOrderEdges
{
    pub(super) constraints: Vec<LoadOrderConstraint>,
    pub(super) reports: Vec<ConstraintReport>,
}

/// Readme ordering entries become solver edges in the direction the author
/// stated: `after` puts the named mod first, `before` puts this mod first.
pub(super) fn readme_order_edges(context: &ReadmeOrderContext<'_>) -> ReadmeOrderEdges
{
    let mut constraints = Vec::new();
    let mut reports = Vec::new();
    for order in context.orders
    {
        let Some(is_entry_load_after) = readme_order_direction(&order.kind) else {
            continue;
        };
        let matched = match_mods(context.matchable, &order.target);
        let report_id = format!("{}:readme_{}:{}", context.entry_id, order.kind, order.target);
        let reason = format!(
            "{} readme says load {} {}",
            context.entry_id, order.kind, order.target
        );
        if matched.is_empty()
        {
            let oriented = readme_order_pair(context.entry_id, &order.target, is_entry_load_after);
            reports.push(ConstraintReport {
                id: report_id,
                before: oriented.before,
                after: oriented.after,
                source: LOAD_ORDER_CONSTRAINT_README.to_string(),
                reason,
                evidence: order.evidence.clone(),
                status: LOAD_ORDER_STATUS_MISSING.to_string(),
            });
            continue;
        }
        for other in &matched
        {
            let oriented = readme_order_pair(context.entry_id, other, is_entry_load_after);
            let mut constraint_id = report_id.clone();
            constraint_id.push(':');
            constraint_id.push_str(other);
            let constraint = LoadOrderConstraint {
                id: constraint_id,
                before: oriented.before,
                after: oriented.after,
                reason: reason.clone(),
                evidence: order.evidence.clone(),
                source: LOAD_ORDER_CONSTRAINT_README.to_string(),
            };
            let report_for_constraint_value = report_for_constraint(&constraint, if other == context.entry_id {
                LOAD_ORDER_STATUS_SAME_MOD
            } else {
                ""
            });
            reports.push(report_for_constraint_value);
            constraints.push(constraint);
        }
    }
    return ReadmeOrderEdges { constraints, reports };
}

/// Which side of a readme ordering statement the entry takes.
#[derive(Clone, Copy)]
pub(super) enum RelativeOrder
{
    EntryAfter,
    EntryBefore,
}

impl RelativeOrder
{
    pub(super) fn is_entry_load_after(self) -> bool
    {
        return matches!(self, RelativeOrder::EntryAfter);
    }
}

/// `after` means the named mod loads first; `before` means this mod does.
pub(super) fn readme_order_direction(kind: &str) -> Option<RelativeOrder>
{
    return match kind
    {
        "after" => Some(RelativeOrder::EntryAfter),
        "before" => Some(RelativeOrder::EntryBefore),
        _ => None,
    };
}

pub(super) fn readme_order_pair(entry_id: &str, other: &str, order: RelativeOrder) -> Oriented
{
    if order.is_entry_load_after()
    {
        return Oriented { before: other.to_string(), after: entry_id.to_string() };
    }
    return Oriented { before: entry_id.to_string(), after: other.to_string() };
}
