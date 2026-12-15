// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::{
    AppError, ConstraintReport, Path, ProfileOrderRule, load_profile_for_edit, write_profile_json,
};
use crate::planning::LoadOrderConstraint;
use crate::workspace::{MatchableMod, match_mods};
use super::load_order::{
    LOAD_ORDER_STATUS_MISSING, LOAD_ORDER_STATUS_SAME_MOD, report_for_constraint,
};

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
        let source = rule
            .source
            .clone()
            .unwrap_or_else(|| "user".to_string());
        let evidence = rule
            .evidence
            .clone()
            .unwrap_or_else(|| "profile load_order_rules".to_string());
        let reason = format!("{source} rule: {before} before {after}");
        let report_id = format!("{source}-rule:{index}:{before}->{after}");
        let before_ids = match_mods(matchable, before);
        let after_ids = match_mods(matchable, after);
        if before_ids.is_empty() || after_ids.is_empty()
        {
            reports.push(ConstraintReport {
                id: report_id,
                before: before.to_string(),
                after: after.to_string(),
                source,
                reason,
                evidence,
                status: LOAD_ORDER_STATUS_MISSING.to_string(),
            });
            continue;
        }
        for before_id in &before_ids
        {
            for after_id in &after_ids
            {
                let mut constraint_id = report_id.clone();
                constraint_id.push(':');
                constraint_id.push_str(before_id);
                constraint_id.push(':');
                constraint_id.push_str(after_id);
                let constraint = LoadOrderConstraint {
                    id: constraint_id,
                    before: before_id.clone(),
                    after: after_id.clone(),
                    reason: reason.clone(),
                    evidence: evidence.clone(),
                    source: source.clone(),
                };
                let status = same_mod_status(before_id, after_id);
                let report_for_constraint_value_3 = report_for_constraint(&constraint, status);
                reports.push(report_for_constraint_value_3);
                constraints.push(constraint);
            }
        }
    }
}

/// Edges from the profile's user-authored rules. Tokens resolve through the
/// same matcher as catalog/readme/LOOT sources (id, display name, install
/// roots), so a rule can name what the user sees in the manager. An empty
/// match is reported rather than silently dropped.
/// The report status for a rule whose two sides name the same mod.
fn same_mod_status(before: &str, after: &str) -> &'static str
{
    if before == after
    {
        return LOAD_ORDER_STATUS_SAME_MOD;
    }
    return "";
}

/// Persist the edges a LOOT import produced as profile rules, so a later
/// solve keeps the imported order instead of recomputing it away. A rule with
/// the same pair already present, either way round, is left alone (whichever
/// source stored it first): an import never turns a stored decision into a
/// cycle. The number added is returned.
pub(crate) fn persist_loot_rules(
    game_root: &Path,
    profile_name: &str,
    constraints: &[LoadOrderConstraint],
    evidence: &str,
) -> Result<usize, AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let mut added: usize = 0;
    for constraint in constraints
    {
        if constraint.before == constraint.after
        {
            continue;
        }
        let exists = profile.load_order_rules.iter().any(|existing| {
            return is_rule_ordering_pair(existing, &constraint.before, &constraint.after)
                || is_rule_ordering_pair(existing, &constraint.after, &constraint.before);
        });
        if exists
        {
            continue;
        }
        profile.load_order_rules.push(ProfileOrderRule {
            before: constraint.before.clone(),
            after: constraint.after.clone(),
            source: Some("loot".to_string()),
            evidence: Some(evidence.to_string()),
        });
        added = added.saturating_add(1);
    }
    if added > 0
    {
        write_profile_json(game_root, &profile)?;
    }
    return Ok(added);
}

/// Whether an order-rule update first removes every stored rule.
#[derive(Clone, Copy)]
pub(crate) enum RuleClear
{
    Clear,
    Keep,
}

impl RuleClear
{
    fn is_clearing(self) -> bool
    {
        return matches!(self, RuleClear::Clear);
    }
}

/// Add to (or clear) the profile's scoped ordering rules and return the
/// stored set. Duplicate rules are kept once, case-insensitively, and a new
/// rule replaces its reverse: the latest decision for a pair stands, where
/// keeping both made a cycle the solve refuses until every rule is cleared.
pub(crate) fn update_profile_order_rules(
    game_root: &Path,
    profile_name: &str,
    clear: RuleClear,
    additions: &[(String, String)],
) -> Result<Vec<ProfileOrderRule>, AppError>
{
    let clear = clear.is_clearing();
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let stored = profile.load_order_rules.clone();
    if clear
    {
        profile.load_order_rules.clear();
    }
    for (before, after) in additions
    {
        let rule = ProfileOrderRule {
            before: before.clone(),
            after: after.clone(),
            ..Default::default()
        };
        profile
            .load_order_rules
            .retain(|existing| !is_rule_ordering_pair(existing, &rule.after, &rule.before));
        let duplicate = profile
            .load_order_rules
            .iter()
            .any(|existing| is_rule_ordering_pair(existing, &rule.before, &rule.after));
        if !duplicate
        {
            profile.load_order_rules.push(rule);
        }
    }
    let rules = profile.load_order_rules.clone();
    refuse_a_new_cycle(game_root, profile_name, &stored, &rules)?;
    write_profile_json(game_root, &profile)?;
    return Ok(rules);
}

/// Refuse rules that close an ordering cycle the stored ones did not have.
/// Stored, such a rule made every later solve of the profile fail until all
/// of its rules were cleared. A cycle already stored is not this edit's to
/// refuse, and a profile the planner cannot read is left to the commands
/// that read it.
fn refuse_a_new_cycle(
    game_root: &Path,
    profile_name: &str,
    stored: &[ProfileOrderRule],
    rules: &[ProfileOrderRule],
) -> Result<(), AppError>
{
    let cycle_under = |candidate: &[ProfileOrderRule]| {
        return super::load_order::order_cycle_under_rules(game_root, profile_name, candidate).unwrap_or_default();
    };
    let cycle = cycle_under(rules);
    if cycle.is_empty()
    {
        return Ok(());
    }
    let already_cyclic = !cycle_under(stored).is_empty();
    if already_cyclic
    {
        return Ok(());
    }
    return Err(AppError::Usage(format!(
        "profile `{profile_name}`: that order rule would make {} each load before the next, which no order satisfies; nothing was stored. `load-order {profile_name}` lists the stored rules and `load-order {profile_name} --clear-rules` removes them",
        cycle.join(", ")
    )));
}

/// Whether a stored rule puts `before` ahead of `after`, case-insensitively.
fn is_rule_ordering_pair(rule: &ProfileOrderRule, before: &str, after: &str) -> bool
{
    return rule.before.eq_ignore_ascii_case(before) && rule.after.eq_ignore_ascii_case(after);
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use crate::planning::solve_load_order;
    use crate::prelude::{ProfileJson, unix_now};
    use crate::workspace::load_order::normalize_match_text;

    #[test]
    fn a_user_rule_orders_the_named_mods()
    {
        let rules = vec![ProfileOrderRule {
            before: "high".to_string(),
            after: "low".to_string(),
            ..Default::default()
        }];
        let mods = matchable_mod(&["low", "middle", "high"]);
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
    fn loot_edges_are_persisted_once_with_their_source()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-loot-rule-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profile = ProfileJson {
            name: "loot".to_string(),
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let constraint = LoadOrderConstraint {
            id: "loot:after:a:b:a->b".to_string(),
            before: "a".to_string(),
            after: "b".to_string(),
            reason: "LOOT rule".to_string(),
            evidence: "masterlist.yaml".to_string(),
            source: "loot".to_string(),
        };
        let constraints = vec![constraint.clone(), constraint];
        let added =
            persist_loot_rules(&root, "loot", &constraints, "masterlist.yaml").fixture("persist");
        assert_eq!(added, 1, "the duplicate edge is stored once");
        let stored = load_profile_for_edit(&root, "loot").fixture("read profile");
        assert_eq!(stored.load_order_rules.len(), 1);
        let rule = stored.load_order_rules.first().fixture("the stored rule");
        assert_eq!(
            rule.source.as_deref(),
            Some("loot")
        );
        assert_eq!(
            rule.evidence.as_deref(),
            Some("masterlist.yaml")
        );
        let repeat = vec![LoadOrderConstraint {
            id: "loot:after:a:b:a->b".to_string(),
            before: "a".to_string(),
            after: "b".to_string(),
            reason: "LOOT rule".to_string(),
            evidence: "masterlist.yaml".to_string(),
            source: "loot".to_string(),
        }];
        let again = persist_loot_rules(&root, "loot", &repeat, "x").fixture("persist again");
        assert_eq!(again, 0, "a stored pair is not added twice");
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_unmatched_user_rule_is_reported()
    {
        let rules = vec![ProfileOrderRule {
            before: "absent".to_string(),
            after: "low".to_string(),
            ..Default::default()
        }];
        let mods = matchable_mod(&["low"]);
        let mut constraints = Vec::new();
        let mut reports = Vec::new();
        add_profile_rule_constraints(&rules, &mods, &mut constraints, &mut reports);
        assert!(constraints.is_empty());
        assert_eq!(reports.len(), 1);
        let report = reports.first().fixture("the rule report");
        assert_eq!(report.status, LOAD_ORDER_STATUS_MISSING);
        assert_eq!(report.source, "user");
    }

    #[test]
    fn a_new_rule_for_a_pair_replaces_its_reverse_instead_of_forming_a_cycle()
    {
        // `load-order --rule two one` then `conflict-prefer <p> one two` stored
        // both directions; the solve then refused the profile with an
        // unsatisfiable cycle until every rule was cleared.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-reverse-rule-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profile = ProfileJson {
            name: "pair".to_string(),
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let first = [("two".to_string(), "one".to_string())];
        update_profile_order_rules(&root, "pair", RuleClear::Keep, &first).fixture("first rule");
        let latest = [("One".to_string(), "two".to_string())];
        let rules =
            update_profile_order_rules(&root, "pair", RuleClear::Keep, &latest).fixture("latest rule");
        let pairs: Vec<(&str, &str)> = rules
            .iter()
            .map(|rule| (rule.before.as_str(), rule.after.as_str()))
            .collect();
        assert_eq!(pairs, vec![("One", "two")], "the latest decision stands alone");
        let mods = matchable_mod(&["one", "two"]);
        let mut constraints = Vec::new();
        let mut reports = Vec::new();
        add_profile_rule_constraints(&rules, &mods, &mut constraints, &mut reports);
        let ordered = vec!["two".to_string(), "one".to_string()];
        let solution = solve_load_order(&ordered, &constraints);
        assert!(solution.cycle.is_empty(), "no cycle: {:?}", solution.cycle);
        assert_eq!(solution.order, vec!["one".to_string(), "two".to_string()]);
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_imported_loot_edge_never_reverses_a_stored_rule()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-loot-reverse-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profile = ProfileJson {
            name: "loot".to_string(),
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let user = [("a".to_string(), "b".to_string())];
        update_profile_order_rules(&root, "loot", RuleClear::Keep, &user).fixture("user rule");
        let reverse = vec![LoadOrderConstraint {
            id: "loot:after:b:a:b->a".to_string(),
            before: "B".to_string(),
            after: "a".to_string(),
            reason: "LOOT rule".to_string(),
            evidence: "masterlist.yaml".to_string(),
            source: "loot".to_string(),
        }];
        let added = persist_loot_rules(&root, "loot", &reverse, "masterlist.yaml").fixture("persist");
        assert_eq!(added, 0, "the user's stored direction for the pair stands");
        let stored = load_profile_for_edit(&root, "loot").fixture("read profile");
        assert_eq!(stored.load_order_rules.len(), 1);
        assert_eq!(stored.load_order_rules.first().fixture("the stored rule").before, "a");
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn matchable_mod(ids: &[&str]) -> Vec<MatchableMod>
    {
        return ids
            .iter()
            .map(|id| MatchableMod {
                id: id.to_string(),
                haystack: normalize_match_text(id),
                active: true,
            })
            .collect();
    }
}
