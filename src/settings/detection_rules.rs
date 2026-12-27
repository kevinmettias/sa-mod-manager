//! Built-in plus configured component and context rules, infrastructure checks, and the dependency and compatibility catalog paths.

use super::{settings, PathBuf, ComponentRule, ContextRule, ComponentRuleFile, Component, ContextRuleFile};
use crate::capabilities::package_store::{PackageSet, platform_packages};
use crate::prelude::{ContentCategory, ContentCategoryRule, PackageShape, PackageShapeRule};

/// The loaded packages these rules come from: the shared snapshot, which follows
/// edits to the package files.
fn loaded_packages() -> PackageSet
{
    return platform_packages().unwrap_or_default();
}

pub(crate) fn package_shape_rules() -> &'static [PackageShapeRule]
{
    return &loaded_packages().vocabulary().shape_rules;
}

// multi-match-resolution: package shape rule lookup
pub(crate) fn package_shape_rule(shape: &PackageShape) -> Option<&'static PackageShapeRule>
{
    let matching: Vec<&PackageShapeRule> = loaded_packages().vocabulary()
        .shape_rules
        .iter()
        .filter(|rule| return rule.id == *shape)
        .collect();
    if matching.len() == 1
    {
        return matching.first().copied();
    }
    return None;
}

pub(crate) fn package_shape_content_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().shape_content_extensions;
}

pub(crate) fn content_category_rules() -> &'static [ContentCategoryRule]
{
    return &loaded_packages().vocabulary().content_category_rules;
}

// multi-match-resolution: content category rule lookup
pub(crate) fn content_category_rule(
    category: &ContentCategory,
) -> Option<&'static ContentCategoryRule>
{
    let matching: Vec<&ContentCategoryRule> = loaded_packages().vocabulary()
        .content_category_rules
        .iter()
        .filter(|rule| return rule.id == *category)
        .collect();
    if matching.len() == 1
    {
        return matching.first().copied();
    }
    return None;
}

pub(crate) fn archive_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().archive_extensions;
}

pub(crate) fn streamed_asset_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().streamed_asset_extensions;
}

pub(crate) fn linkable_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().linkable_extensions;
}

pub(crate) fn copy_only_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().copy_only_extensions;
}

pub(crate) fn text_data_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().text_data_extensions;
}

pub(crate) fn data_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().data_extensions;
}

pub(crate) fn executable_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().executable_extensions;
}

/// How a loaded package spells the acronym `lower`, given in lower case.
pub(crate) fn declared_acronym(lower: &str) -> Option<&'static str>
{
    return loaded_packages().vocabulary().acronyms.get(lower).map(String::as_str);
}

pub(crate) fn loader_state_folders() -> &'static [String]
{
    return &loaded_packages().vocabulary().loader_state_folders;
}

pub(crate) fn vortex_game_aliases(wanted: &str) -> &'static [String]
{
    static NONE: [String; 0] = [];
    return loaded_packages().vocabulary()
        .vortex_aliases
        .get(&wanted.to_ascii_lowercase())
        .map(|aliases| return aliases.as_slice())
        .unwrap_or(&NONE);
}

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
