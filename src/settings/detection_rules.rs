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
    let component = component_from_key(&rule.component)?;
    return Some(ComponentRule {
        component,
        contains: rule.contains,
        prefixes: rule.prefixes,
        suffixes: rule.suffixes,
    });
}

pub(super) fn component_from_key(key: &str) -> Option<Component>
{
    return match key.trim().to_ascii_lowercase().as_str()
    {
        "modloader" => Some(Component::ModLoader),
        "modloader_content" | "modloader-content" => Some(Component::ModLoaderContent),
        "cleo" => Some(Component::Cleo),
        "cleo_text" | "cleo-text" => Some(Component::CleoText),
        "cleo_plugin" | "cleo-plugin" | "cleo_plugins" => Some(Component::CleoPlugin),
        "cleo_module" | "cleo-module" | "cleo_modules" => Some(Component::CleoModules),
        "cleo_save" | "cleo-save" | "cleo_saves" => Some(Component::CleoSaves),
        "asi" => Some(Component::Asi),
        "scripts" | "script" => Some(Component::Scripts),
        "img" | "img_replacement" | "img-replacement" => Some(Component::ImgReplacement),
        "script_data" | "script-data" => Some(Component::ScriptData),
        "data" => Some(Component::Data),
        "models" => Some(Component::Models),
        "text" => Some(Component::Text),
        "anim" => Some(Component::Anim),
        "audio" => Some(Component::Audio),
        _ => None,
    };
}

pub(super) fn context_rule_from_file(rule: ContextRuleFile) -> ContextRule
{
    return ContextRule {
        aliases: rule.aliases,
        hint: rule.hint,
    };
}
