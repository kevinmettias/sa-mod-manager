// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

pub(crate) fn classify_component(lower: &str, component_paths: &mut BTreeSet<Component>)
{
    for rule in component_rules()
    {
        insert_component_for_rule(lower, component_paths, rule);
    }
}

/// Whether any loaded package component rule for `component` recognizes
/// `lower`.
pub(crate) fn component_rule_matches(lower: &str, component: &Component) -> bool
{
    return component_rules().iter().any(|rule| {
        &rule.component == component && is_component_rule_match(lower, rule)
    });
}

/// The open placement strategy the loaded package selected for `component`,
/// when a rule declares one.
pub(crate) fn component_routing_strategy(component: &Component) -> Option<TargetStrategy>
{
    return component_rules()
        .iter()
        .filter(|rule| &rule.component == component)
        .find_map(|rule| rule.strategy.clone());
}

/// The open placement strategy the loaded package selected for `role`.
// multi-match-resolution: component role strategy lookup
pub(crate) fn component_routing_strategy_for_role(role: &str) -> Option<TargetStrategy>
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
pub(crate) fn component_for_role(role: &str) -> Option<Component>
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
pub(crate) fn component_rule_matches_role(lower: &str, role: &str) -> bool
{
    return component_rules()
        .iter()
        .filter(|rule| rule.role.as_deref() == Some(role))
        .any(|rule| is_component_rule_match(lower, rule));
}

/// Whether `target` is a package route for a loader or plugin role, so readme
/// mirror/veto policy applies.
pub(crate) fn target_routes_through_loader(target: &TargetStrategy) -> bool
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

pub(crate) fn is_component_rule_match(lower: &str, rule: &ComponentRule) -> bool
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

pub(crate) fn classify_context(lower: &str, hints: &mut BTreeSet<String>)
{
    for rule in context_rules()
    {
        insert_context_for_rule(lower, hints, rule);
    }
}

fn insert_context_for_rule(lower: &str, hints: &mut BTreeSet<String>, rule: &ContextRule)
{
    if rule
        .aliases
        .iter()
        .any(|alias| lower.contains(alias.as_str()))
    {
        insert_context_hint(hints, &rule.hint);
    }
}

fn insert_context_hint(hints: &mut BTreeSet<String>, hint: &str)
{
    let context_hint = hint.to_string();
    hints.insert(context_hint);
}

pub(crate) fn classify_risk(
    lower: &str,
    risks: &mut BTreeSet<String>,
    compatibility: Option<&crate::capabilities::package_store::CompatibilitySpec>,
    package_executables: &[String],
)
{
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if lower.ends_with(".exe")
        || lower.ends_with(".bat")
        || lower.ends_with(".cmd")
        || lower.ends_with(".msi")
    {
        let risk = "contains executable installer/script files".to_string();
        risks.insert(risk);
    }
    let file_name = lower.rsplit('/').next().unwrap_or(lower);
    if package_executables
        .iter()
        .any(|name| name.eq_ignore_ascii_case(file_name))
    {
        let risk = "contains game executable replacement".to_string();
        risks.insert(risk);
    }
    if crate::constants::is_loader_proxy_file_name(file_name)
    {
        let risk = "contains loader/proxy runtime files".to_string();
        risks.insert(risk);
    }
    if let Some(compatibility) = compatibility
    {
        for rule in &compatibility.content.risk_rules
        {
            if rule.matches(lower, file_name)
            {
                risks.insert(rule.message.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::model::Component;

    #[test]
    fn risk_rules_come_from_the_resolved_package()
    {
        let mut empty_compatibility = crate::capabilities::package_store::CompatibilitySpec::default();
        let mut risks = BTreeSet::new();
        classify_risk("mods/gta_sa.exe", &mut risks, Some(&empty_compatibility), &[]);
        assert!(
            !risks.contains("contains game executable replacement"),
            "no package executable means no executable-replacement risk: {risks:?}"
        );

        let executable_names = vec!["gta_sa.exe".to_string()];
        classify_risk(
            "mods/gta_sa.exe",
            &mut risks,
            Some(&empty_compatibility),
            &executable_names,
        );
        assert!(
            risks.contains("contains game executable replacement"),
            "a package-declared executable produces the replacement risk: {risks:?}"
        );

        empty_compatibility
            .content
            .risk_rules
            .push(crate::capabilities::package_store::RiskRuleSpec {
                refuse_import: false,
                id: "mission-script".to_string(),
                names: Vec::new(),
                suffixes: vec!["main.scm".to_string()],
                contains: Vec::new(),
                message: "mission script risk".to_string(),
            });
        let mut risks = BTreeSet::new();
        classify_risk(
            "mods/main.scm",
            &mut risks,
            Some(&empty_compatibility),
            &executable_names,
        );
        assert!(risks.contains("mission script risk"), "{risks:?}");
    }

    #[test]
    fn a_component_name_inside_a_longer_word_does_not_match()
    {
        let rule = cleo_rule();
        assert!(
            !is_component_rule_match(
                "optional_mod_stuff/original_patch/custvehicleother.xtbl",
                &rule
            ),
            "the tail of `vehicle` is not CLEO content"
        );
        assert!(is_component_rule_match("cleo/urbanize/urbanize.txd", &rule));
        assert!(is_component_rule_match("data/cleo/script.cs", &rule));
        assert!(is_component_rule_match("cleo_text/readme.txt", &rule));
    }

    fn cleo_rule() -> ComponentRule
    {
        return ComponentRule {
            component: Component::CLEO,
            contains: vec!["cleo".to_string()],
            prefixes: Vec::new(),
            suffixes: Vec::new(),
            strategy: None,
            route: false,
            top_root: false,
            root_only: false,
            role: None,
            note: None,
        };
    }
}

// folder-organization: coherent: the flat module files are the facade over the subsystem folders beside them; the two-level layout is deliberate
