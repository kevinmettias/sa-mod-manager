//! Profile-scoped ordering rules present in one profile but not the other.

use super::{ProfileJson, OrderRuleChange, BTreeSet, ProfileOrderRule};

pub(super) fn order_rule_changes(left: &ProfileJson, right: &ProfileJson) -> Vec<OrderRuleChange>
{
    let mut keys: BTreeSet<(String, String)> = BTreeSet::new();
    for rule in left.load_order_rules.iter().chain(&right.load_order_rules)
    {
        keys.insert((rule.before.clone(), rule.after.clone()));
    }
    let mut changes = Vec::new();
    for (before, after) in keys
    {
        let left_has = is_rule_present(&left.load_order_rules, &before, &after);
        let right_has = is_rule_present(&right.load_order_rules, &before, &after);
        if left_has != right_has
        {
            changes.push(OrderRuleChange {
                before,
                after,
                left: left_has,
                right: right_has,
            });
        }
    }
    return changes;
}

pub(super) fn is_rule_present(rules: &[ProfileOrderRule], before: &str, after: &str) -> bool
{
    return rules
        .iter()
        .any(|rule| rule.before == before && rule.after == after);
}
