use crate::prelude::{
    AppError, ConstraintReport, Path, ProfileOrderRule, load_profile_for_edit, write_profile_json,
};
use crate::planning::LoadOrderConstraint;
use crate::workspace::{MatchableMod, match_mods};
use super::load_order::{
    LOAD_ORDER_STATUS_MISSING, LOAD_ORDER_STATUS_SAME_MOD, report_for_constraint,
};

/// Edges from the profile's user-authored rules. Tokens resolve through the
/// same matcher as catalog/readme/LOOT sources (id, display name, install
/// roots), so a rule can name what the user sees in the manager. An empty
/// match is reported rather than silently dropped.
pub(crate) fn add_profile_rule_constraints(
    rules: &[ProfileOrderRule],
    matchable: &[MatchableMod],
    constraints: &mut Vec<LoadOrderConstraint>,
    reports: &mut Vec<ConstraintReport>,
)
{
    for (index, rule) in rules.iter().enumerate()
    {
        let before = rule.before.trim();
        let after = rule.after.trim();
        if before.is_empty() || after.is_empty()
        {
            continue;
        }
        let report_id = format!("user-rule:{index}:{before}->{after}");
        let before_ids = match_mods(matchable, before);
        let after_ids = match_mods(matchable, after);
        if before_ids.is_empty() || after_ids.is_empty()
        {
            reports.push(ConstraintReport {
                id: report_id,
                before: before.to_string(),
                after: after.to_string(),
                source: "user".to_string(),
                reason: format!("user rule: {before} before {after}"),
                evidence: "profile load_order_rules".to_string(),
                status: LOAD_ORDER_STATUS_MISSING.to_string(),
            });
            continue;
        }
        for before_id in &before_ids
        {
            for after_id in &after_ids
            {
                let constraint = LoadOrderConstraint {
                    id: format!("{report_id}:{before_id}:{after_id}"),
                    before: before_id.clone(),
                    after: after_id.clone(),
                    reason: format!("user rule: {before} before {after}"),
                    evidence: "profile load_order_rules".to_string(),
                    source: "user".to_string(),
                };
                let status = if before_id == after_id
                {
                    LOAD_ORDER_STATUS_SAME_MOD
                }
                else
                {
                    ""
                };
                reports.push(report_for_constraint(&constraint, status));
                constraints.push(constraint);
            }
        }
    }
}

/// Add to (or clear) the profile's scoped ordering rules and return the
/// stored set. Duplicate rules are kept once, case-insensitively.
pub(crate) fn update_profile_order_rules(
    game_root: &Path,
    profile_name: &str,
    clear: bool,
    additions: &[(String, String)],
) -> Result<Vec<ProfileOrderRule>, AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    if clear
    {
        profile.load_order_rules.clear();
    }
    for (before, after) in additions
    {
        let rule = ProfileOrderRule {
            before: before.clone(),
            after: after.clone(),
        };
        let duplicate = profile.load_order_rules.iter().any(|existing| {
            return existing.before.eq_ignore_ascii_case(&rule.before)
                && existing.after.eq_ignore_ascii_case(&rule.after);
        });
        if !duplicate
        {
            profile.load_order_rules.push(rule);
        }
    }
    let rules = profile.load_order_rules.clone();
    write_profile_json(game_root, &profile)?;
    return Ok(rules);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::planning::solve_load_order;
    use crate::workspace::load_order::normalize_match_text;

    fn matchable(ids: &[&str]) -> Vec<MatchableMod>
    {
        return ids
            .iter()
            .map(|id| MatchableMod {
                id: id.to_string(),
                haystack: normalize_match_text(id),
            })
            .collect();
    }

    #[test]
    fn a_user_rule_orders_the_named_mods()
    {
        let rules = vec![ProfileOrderRule {
            before: "high".to_string(),
            after: "low".to_string(),
        }];
        let mods = matchable(&["low", "middle", "high"]);
        let mut constraints = Vec::new();
        let mut reports = Vec::new();
        add_profile_rule_constraints(&rules, &mods, &mut constraints, &mut reports);
        assert_eq!(constraints.len(), 1);
        let ordered = vec!["low".to_string(), "middle".to_string(), "high".to_string()];
        let solution = solve_load_order(&ordered, &constraints);
        assert_eq!(
            solution.order,
            vec!["middle".to_string(), "high".to_string(), "low".to_string()]
        );
    }

    #[test]
    fn an_unmatched_user_rule_is_reported()
    {
        let rules = vec![ProfileOrderRule {
            before: "absent".to_string(),
            after: "low".to_string(),
        }];
        let mods = matchable(&["low"]);
        let mut constraints = Vec::new();
        let mut reports = Vec::new();
        add_profile_rule_constraints(&rules, &mods, &mut constraints, &mut reports);
        assert!(constraints.is_empty());
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].status, LOAD_ORDER_STATUS_MISSING);
        assert_eq!(reports[0].source, "user");
    }
}
