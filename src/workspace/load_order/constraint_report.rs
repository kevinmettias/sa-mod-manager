//! A constraint's report row, the statuses it can carry, and the report built from a solver constraint.

use crate::planning::LoadOrderConstraint;
use super::Serialize;

pub(crate) const LOAD_ORDER_STATUS_APPLIED: &str = "applied";

pub(super) const LOAD_ORDER_STATUS_IN_CYCLE: &str = "in-cycle";

pub(super) const LOAD_ORDER_STATUS_BLOCKED: &str = "blocked-by-cycle";

pub(crate) const LOAD_ORDER_STATUS_MISSING: &str = "missing-mod";

pub(crate) const LOAD_ORDER_STATUS_SAME_MOD: &str = "same-mod";

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ConstraintReport
{
    pub(crate) id: String,
    pub(crate) before: String,
    pub(crate) after: String,
    pub(crate) source: String,
    pub(crate) reason: String,
    pub(crate) evidence: String,
    pub(crate) status: String,
}

pub(crate) fn report_for_constraint(constraint: &LoadOrderConstraint, status: &str) -> ConstraintReport
{
    return ConstraintReport {
        id: constraint.id.clone(),
        before: constraint.before.clone(),
        after: constraint.after.clone(),
        source: constraint.source.clone(),
        reason: constraint.reason.clone(),
        evidence: constraint.evidence.clone(),
        status: status.to_string(),
    };
}
