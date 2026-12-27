//! What the loaded packages declare for every game, and the component rules the
//! person using the program added to them.

use crate::model::{
    ComponentRule, ContentCategory, ContentCategoryRule, ContextRule, PackageShape, PackageShapeRule,
};
use crate::package_store::{GraphicsOverlay, ManualPayloadRuleSpec, PackageSet, platform_packages};
use std::sync::OnceLock;

/// The rules in use once the settings were read: those of the packages, then
/// the person's own.
static COMPONENT_RULES: OnceLock<Vec<ComponentRule>> = OnceLock::new();

/// Use `rules` for the rest of the run. The settings call this once, with the
/// rules of the packages and the person's own; the first call decides.
pub fn use_component_rules(rules: Vec<ComponentRule>)
{
    let _ = COMPONENT_RULES.set(rules);
}

/// The component rules in use. Before the settings were read these are the
/// rules of the packages alone.
pub fn component_rules() -> &'static [ComponentRule]
{
    static OF_THE_PACKAGES: OnceLock<Vec<ComponentRule>> = OnceLock::new();
    if let Some(rules) = COMPONENT_RULES.get()
    {
        return rules;
    }
    return OF_THE_PACKAGES.get_or_init(|| return component_rules_from_packages(&loaded_packages()));
}

/// The loaded packages these rules come from: the shared snapshot, which follows
/// edits to the package files.
fn loaded_packages() -> PackageSet
{
    return platform_packages().unwrap_or_default();
}

pub fn package_shape_rules() -> &'static [PackageShapeRule]
{
    return &loaded_packages().vocabulary().shape_rules;
}

// multi-match-resolution: package shape rule lookup
pub fn package_shape_rule(shape: &PackageShape) -> Option<&'static PackageShapeRule>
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

pub fn package_shape_content_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().shape_content_extensions;
}

pub fn content_category_rules() -> &'static [ContentCategoryRule]
{
    return &loaded_packages().vocabulary().content_category_rules;
}

// multi-match-resolution: content category rule lookup
pub fn content_category_rule(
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

/// The tools that change the picture of any game from beside its executable.
pub fn graphics_overlays() -> &'static [GraphicsOverlay]
{
    return &loaded_packages().vocabulary().graphics_overlays;
}

/// The tool that applies a file with this extension as a whole, and why the manager does not:
/// `None` when no loaded package names one.
pub fn container_of_another_tool(extension: &str) -> Option<&'static ManualPayloadRuleSpec>
{
    return loaded_packages()
        .vocabulary()
        .containers
        .iter()
        .find(|container| return container.extensions.iter().any(|known| return known.eq_ignore_ascii_case(extension)));
}

pub fn archive_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().archive_extensions;
}

pub fn streamed_asset_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().streamed_asset_extensions;
}

pub fn linkable_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().linkable_extensions;
}

pub fn copy_only_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().copy_only_extensions;
}

pub fn text_data_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().text_data_extensions;
}

pub fn data_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().data_extensions;
}

pub fn executable_extensions() -> &'static [String]
{
    return &loaded_packages().vocabulary().executable_extensions;
}

/// How a loaded package spells the acronym `lower`, given in lower case.
pub fn declared_acronym(lower: &str) -> Option<&'static str>
{
    return loaded_packages().vocabulary().acronyms.get(lower).map(String::as_str);
}

pub fn loader_state_folders() -> &'static [String]
{
    return &loaded_packages().vocabulary().loader_state_folders;
}

pub fn vortex_game_aliases(wanted: &str) -> &'static [String]
{
    static NONE: [String; 0] = [];
    return loaded_packages().vocabulary()
        .vortex_aliases
        .get(&wanted.to_ascii_lowercase())
        .map(|aliases| return aliases.as_slice())
        .unwrap_or(&NONE);
}

/// Component recognition rules declared by loaded packages' `components.toml`,
/// converted to the host's built-in component families. Empty when no package
/// root is available; the compiled defaults are the fallback.
pub fn component_rules_from_packages(
    packages: &crate::package_store::PackageSet,
) -> Vec<ComponentRule>
{
    let mut rules = Vec::new();
    for record in packages.records()
    {
        let crate::PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        let Some(components) = package.shared_components() else
        {
            continue;
        };
        for rule in &components.rules
        {
            let Some(rule) = rule.recognition_rule() else
            {
                continue;
            };
            if !rules.iter().any(|known: &ComponentRule| return known.component == rule.component)
            {
                rules.push(rule);
            }
        }
    }
    return rules;
}

/// Context hints declared by loaded packages' `context-rules.toml`. Empty
/// when no package supplies them; the compiled table is test-only parity data.
pub fn context_rules_from_packages(
    packages: &crate::package_store::PackageSet,
) -> Vec<ContextRule>
{
    let mut rules = Vec::new();
    for record in packages.records()
    {
        let crate::PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        let Some(context_rules) = &package.context_rules else
        {
            continue;
        };
        for rule in &context_rules.rules
        {
            rules.push(ContextRule {
                aliases: rule.aliases.clone(),
                hint: rule.hint.clone(),
            });
        }
    }
    return rules;
}
