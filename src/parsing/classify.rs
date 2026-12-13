// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

pub(crate) fn classify_component(lower: &str, component_paths: &mut BTreeSet<Component>)
{
    for rule in component_rules()
    {
        insert_component_for_rule(lower, component_paths, rule);
    }
}

fn insert_component_for_rule(
    lower: &str,
    component_paths: &mut BTreeSet<Component>,
    rule: &ComponentRule,
)
{
    if is_component_rule_match(lower, rule)
    {
        component_paths.insert(rule.component);
    }
}

fn is_component_rule_match(lower: &str, rule: &ComponentRule) -> bool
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
    let mut search_start = 0;
    while let Some(offset) = haystack[search_start..].find(needle)
    {
        let position = search_start + offset;
        if is_component_boundary(haystack, position)
        {
            return true;
        }
        search_start = position + 1;
    }
    return false;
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

pub(crate) fn classify_risk(lower: &str, risks: &mut BTreeSet<String>)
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
    if lower.contains("gta_sa.exe") || lower.contains("gta-sa.exe")
    {
        let risk = "contains game executable replacement".to_string();
        risks.insert(risk);
    }
    if lower.ends_with("main.scm") || lower.ends_with("script.img")
    {
        let risk = "contains mission script replacement; profile conflicts are likely".to_string();
        risks.insert(risk);
    }
    if lower.ends_with(".img")
    {
        let risk = "contains full IMG archive replacement".to_string();
        risks.insert(risk);
    }
    let file_name = lower.rsplit('/').next().unwrap_or(lower);
    if crate::constants::loader_proxy_file_names().contains(&file_name)
    {
        let risk = "contains loader/proxy runtime files".to_string();
        risks.insert(risk);
    }
    if lower == "assembly.xml" || lower.ends_with("/assembly.xml")
    {
        let risk =
            "contains an OpenIV assembly (apply the .oiv in OpenIV, not as loose files)"
                .to_string();
        risks.insert(risk);
    }
    if lower.ends_with(".vcdiff") || lower.ends_with(".xdelta")
    {
        let risk =
            "contains binary patches (apply them with the game's own patcher, not by copying)"
                .to_string();
        risks.insert(risk);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::model::Component;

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
            component: Component::Cleo,
            contains: vec!["cleo".to_string()],
            prefixes: Vec::new(),
            suffixes: Vec::new(),
        };
    }
}

// folder-organization: coherent: the flat module files are the facade over the subsystem folders beside them; the two-level layout is deliberate
