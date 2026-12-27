//! Ordering rules the profile's own load order breaks.

use super::{PreflightOutcome, Path, BTreeMap};

/// Name each ordering rule the profile's load order breaks. The solver
/// honours a user rule, a mod's `priority_above` and the catalog's ordering
/// only in the order `load-order --apply` writes; a run deploys the profile's
/// own order, so a rule stored without that step decides nothing.
pub(super) fn push_broken_order_rules(outcome: &mut PreflightOutcome, game_root: &Path, profile_name: &str)
{
    let Ok(report) = super::super::plan_load_order(game_root, profile_name) else {
        return;
    };
    let position: BTreeMap<&str, i32> = report
        .order
        .iter()
        .map(|ordered| (ordered.id.as_str(), ordered.current_order))
        .collect();
    let honoured = report
        .constraints
        .iter()
        .filter(|constraint| constraint.status == super::super::load_order::LOAD_ORDER_STATUS_APPLIED);
    for constraint in honoured
    {
        let before = position.get(constraint.before.as_str());
        let after = position.get(constraint.after.as_str());
        let is_broken = before.zip(after).is_some_and(|(before, after)| before > after);
        if !is_broken
        {
            continue;
        }
        outcome.warnings.push(format!(
            "the load order puts `{}` after `{}`, against {}; a run deploys the profile's own order, so `load-order {profile_name} --apply` is what makes the rule count",
            constraint.before, constraint.after, constraint.reason
        ));
    }
}
