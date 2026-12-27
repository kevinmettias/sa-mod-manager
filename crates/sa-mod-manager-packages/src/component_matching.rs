//! Which files the component rules of the packages recognise.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

use crate::vocabulary::component_rules;

pub fn classify_component(lower: &str, component_paths: &mut BTreeSet<Component>)
{
    for rule in component_rules()
    {
        insert_component_for_rule(lower, component_paths, rule);
    }
}

/// The open placement strategy the loaded package selected for `role`.
// multi-match-resolution: component role strategy lookup
pub fn component_routing_strategy_for_role(role: &str) -> Option<TargetStrategy>
{
    let matching: Vec<&ComponentRule> = component_rules()
        .iter()
        .filter(|rule| return rule.role.as_deref() == Some(role))
        .collect();
    if matching.len() == 1
    {
        return matching.first().and_then(|rule| return rule.strategy.clone());
    }
    return None;
}

/// The component id the loaded package declared for `role`.
// multi-match-resolution: component role lookup
pub fn component_for_role(role: &str) -> Option<Component>
{
    let matching: Vec<&ComponentRule> = component_rules()
        .iter()
        .filter(|rule| return rule.role.as_deref() == Some(role))
        .collect();
    if matching.len() == 1
    {
        return matching.first().map(|rule| return rule.component.clone());
    }
    return None;
}

/// Whether any loaded package rule with `role` recognizes `lower`.
pub fn component_rule_matches_role(lower: &str, role: &str) -> bool
{
    return component_rules()
        .iter()
        .filter(|rule| rule.role.as_deref() == Some(role))
        .any(|rule| is_component_rule_match(lower, rule));
}

/// Whether `target` is a package route for a loader or plugin role, so readme
/// mirror/veto policy applies.
pub fn target_routes_through_loader(target: &TargetStrategy) -> bool
{
    return ["loader", "plugin"]
        .into_iter()
        .filter_map(component_routing_strategy_for_role)
        .any(|route| route == *target);
}

fn insert_component_for_rule(
    lower: &str,
    component_paths: &mut BTreeSet<Component>,
    rule: &ComponentRule,
)
{
    if is_component_rule_match(lower, rule)
    {
        component_paths.insert(rule.component.clone());
    }
}

pub fn is_component_rule_match(lower: &str, rule: &ComponentRule) -> bool
{
    return has_any_contains_match(lower, &rule.contains)
        || has_any_prefix_match(lower, &rule.prefixes)
        || has_any_suffix_match(lower, &rule.suffixes);
}

fn has_any_contains_match(lower: &str, needles: &[String]) -> bool
{
    return needles
        .iter()
        .any(|needle| has_content_at_component_boundary(lower, needle));
}

/// Whether `needle` occurs where a path segment or file stem begins. Plain
/// substring matching let `cleo` match inside `CustVehicleOther.xtbl` (the tail
/// of "vehicle"), reporting CLEO content on a package that has none; component
/// names live in their own folder or stem, so a match must not begin mid-word.
fn has_content_at_component_boundary(haystack: &str, needle: &str) -> bool
{
    if needle.is_empty()
    {
        return false;
    }
    return haystack
        .char_indices()
        .map(|(position, _)| position)
        .filter(|position| haystack.get(*position..).is_some_and(|rest| rest.starts_with(needle)))
        .any(|position| is_component_boundary(haystack, position));
}

fn is_component_boundary(haystack: &str, position: usize) -> bool
{
    if position == 0
    {
        return true;
    }
    let preceding = haystack[..position].chars().next_back();
    return !preceding
        .map(|character| character.is_ascii_alphanumeric())
        .unwrap_or(false);
}

fn has_any_prefix_match(lower: &str, prefixes: &[String]) -> bool
{
    return prefixes
        .iter()
        .any(|prefix| lower.starts_with(prefix.as_str()));
}

fn has_any_suffix_match(lower: &str, suffixes: &[String]) -> bool
{
    return suffixes
        .iter()
        .any(|suffix| lower.ends_with(suffix.as_str()));
}

// folder-organization: coherent: the flat module files are the facade over the subsystem folders beside them; the two-level layout is deliberate
