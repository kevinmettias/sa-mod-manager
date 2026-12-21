//! The order a plan's operations apply in: required before optional, then by the package-declared destination order.

use super::{InstallPlan, PlanPlacement};

/// Order a plan for apply: required operations before optional ones, then by
/// the loaded package's declared destination order. The sort is stable and has
/// no further key, so operations that tie keep the planner's order; that order
/// puts an overlay after the tree it overlays, and re-sorting by source name
/// would let the tree win again.
pub(crate) fn sort_operations_for_apply(plan: &mut InstallPlan)
{
    let placement = PlanPlacement::resolve(&plan.game_root);
    plan.operations.sort_by(|left, right| {
        left.optional
            .cmp(&right.optional)
            .then_with(|| {
                placement
                    .target_order(&left.target_kind)
                    .cmp(&placement.target_order(&right.target_kind))
            })
    });
}
