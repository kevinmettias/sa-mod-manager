//! Built-in plus configured component and context rules, infrastructure checks, and the dependency and compatibility catalog paths.

use super::{settings, PathBuf, ComponentRule, ContextRule, ComponentRuleFile, Component, ContextRuleFile};

/// User-configured `(label, relative-path)` infrastructure checks that extend the
/// built-in status-panel checks.
pub(crate) fn extra_infrastructure_checks() -> &'static [(String, String)]
{
    return &settings().infrastructure_checks;
}

pub(crate) fn configured_dependency_catalog() -> Option<PathBuf>
{
    return settings().dependency_catalog.clone();
}

pub(crate) fn configured_compat_rules() -> Option<PathBuf>
{
    return settings().compatibility_rules.clone();
}

pub(crate) fn component_rules() -> &'static [ComponentRule]
{
    return &settings().component_rules;
}

pub(crate) fn context_rules() -> &'static [ContextRule]
{
    return &settings().context_rules;
}

pub(super) fn component_rule_from_file(rule: ComponentRuleFile) -> Option<ComponentRule>
{
    let component = Component::from_key(&rule.component)?;
    return Some(ComponentRule {
        component,
        contains: rule.contains,
        prefixes: rule.prefixes,
        suffixes: rule.suffixes,
        strategy: None,
        route: false,
        top_root: false,
        root_only: false,
        role: None,
        note: None,
    });
}

pub(super) fn context_rule_from_file(rule: ContextRuleFile) -> ContextRule
{
    return ContextRule {
        aliases: rule.aliases,
        hint: rule.hint,
    };
}
