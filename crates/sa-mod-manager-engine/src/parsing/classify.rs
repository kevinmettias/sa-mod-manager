//! What a file name says about a package: hints for the reader and risks. The hints come from the packages and from the
//! person's own settings.

use crate::prelude::*;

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
    if crate::declared_names::is_loader_proxy_file_name(file_name)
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
    use sa_mod_manager_packages::component_matching::is_component_rule_match;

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
