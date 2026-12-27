//! The compatibility catalog's priority rules turned into ordering constraints.

use crate::planning::LoadOrderConstraint;
use super::{Path, MatchableMod, ConstraintReport, match_mods, LOAD_ORDER_STATUS_MISSING, report_for_constraint};

pub(super) const LOAD_ORDER_CONSTRAINT_CATALOG: &str = "catalog";

pub(super) fn add_catalog_constraints(
    game_root: &Path,
    matchable: &[MatchableMod],
    constraints: &mut Vec<LoadOrderConstraint>,
    reports: &mut Vec<ConstraintReport>,
)
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(game_identity) = context.game_identity() else
    {
        return;
    };
    for rule in super::super::priority_constraints()
    {
        if !rule.is_applicable_to(&game_identity)
        {
            continue;
        }
        let above = match_mods(matchable, &rule.above);
        let below = match_mods(matchable, &rule.below);
        if above.is_empty() || below.is_empty()
        {
            reports.push(ConstraintReport {
                id: rule.id.clone(),
                before: rule.below.clone(),
                after: rule.above.clone(),
                source: LOAD_ORDER_CONSTRAINT_CATALOG.to_string(),
                reason: format!("{} above {}", rule.above, rule.below),
                evidence: rule.id.clone(),
                status: LOAD_ORDER_STATUS_MISSING.to_string(),
            });
            continue;
        }
        for above_id in &above
        {
            for below_id in &below
            {
                let constraint = LoadOrderConstraint {
                    id: format!("{}:{below_id}->{above_id}", rule.id),
                    before: below_id.clone(),
                    after: above_id.clone(),
                    reason: format!("{} above {}", rule.above, rule.below),
                    evidence: rule.id.clone(),
                    source: LOAD_ORDER_CONSTRAINT_CATALOG.to_string(),
                };
                let report_for_constraint_value = report_for_constraint(&constraint, "");
                reports.push(report_for_constraint_value);
                constraints.push(constraint);
            }
        }
    }
}
