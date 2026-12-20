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
    if kind == &TargetKind::BOOTSTRAP
    {
        return 0;
    }
    if kind == &TargetKind::MODLOADER
    {
        return 1;
    }
    // CLEO scripts, then their modules/plugins/text/saves on top, before ASI.
    if kind == &TargetKind::CLEO
    {
        return TARGET_ORDER_CLEO;
    }
    if kind == &TargetKind::CLEO_MODULES
    {
        return TARGET_ORDER_CLEO_MODULES;
    }
    if kind == &TargetKind::CLEO_PLUGIN
    {
        return TARGET_ORDER_CLEO_PLUGIN;
    }
    if kind == &TargetKind::CLEO_TEXT
    {
        return TARGET_ORDER_CLEO_TEXT;
    }
    if kind == &TargetKind::CLEO_SAVES
    {
        return TARGET_ORDER_CLEO_SAVES;
    }
    if kind == &TargetKind::SCRIPTS
    {
        return TARGET_ORDER_SCRIPTS;
    }
    if kind == &TargetKind::ASI
    {
        return TARGET_ORDER_ASI;
    }
    return TARGET_ORDER_DIRECT_MANAGED;
}
