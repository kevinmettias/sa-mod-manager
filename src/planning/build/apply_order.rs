//! The order a plan's operations apply in: required before optional, then by target kind.

use super::{InstallPlan, TargetKind};

pub(super) const TARGET_ORDER_CLEO: u8 = 2;

pub(super) const TARGET_ORDER_CLEO_MODULES: u8 = 3;

pub(super) const TARGET_ORDER_CLEO_PLUGIN: u8 = 4;

pub(super) const TARGET_ORDER_CLEO_TEXT: u8 = 5;

pub(super) const TARGET_ORDER_CLEO_SAVES: u8 = 6;

pub(super) const TARGET_ORDER_SCRIPTS: u8 = 7;

pub(super) const TARGET_ORDER_ASI: u8 = 8;

pub(super) const TARGET_ORDER_DIRECT_MANAGED: u8 = 9;

/// Order a plan for apply: required operations before optional ones, then by
/// target kind. The sort is stable and has no further key, so operations that
/// tie keep the planner's order; that order puts an overlay after the tree it
/// overlays, and re-sorting by source name would let the tree win again.
 // literal: allow UI tuning threshold is local to this control
pub(crate) fn sort_operations_for_apply(plan: &mut InstallPlan)
{
    plan.operations.sort_by(|left, right| {
        left.optional
            .cmp(&right.optional)
            .then_with(|| target_order(&left.target_kind).cmp(&target_order(&right.target_kind)))
    });
}

pub(super) fn target_order(kind: &TargetKind) -> u8
{
    return match kind
    {
        TargetKind::Bootstrap => 0,
        TargetKind::ModLoader => 1,
        // CLEO scripts, then their modules/plugins/text/saves on top, before ASI.
        TargetKind::Cleo => TARGET_ORDER_CLEO,
        TargetKind::CleoModules => TARGET_ORDER_CLEO_MODULES,
        TargetKind::CleoPlugin => TARGET_ORDER_CLEO_PLUGIN,
        TargetKind::CleoText => TARGET_ORDER_CLEO_TEXT,
        TargetKind::CleoSaves => TARGET_ORDER_CLEO_SAVES,
        TargetKind::Scripts => TARGET_ORDER_SCRIPTS,
        TargetKind::Asi => TARGET_ORDER_ASI,
        TargetKind::DirectManaged | TargetKind::Custom(_) => TARGET_ORDER_DIRECT_MANAGED,
    };
}
