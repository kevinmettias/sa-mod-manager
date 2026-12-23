//! Built-in plus configured component and context rules, infrastructure checks, and the dependency and compatibility catalog paths.

use super::{settings, PathBuf, ComponentRule, ContextRule, ComponentRuleFile, Component, ContextRuleFile};
use crate::prelude::{
    ContentCategory, ContentCategoryRule, PackageShape, PackageShapeRule, PackageShapeRuleKind,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

struct PackageVocabulary
{
    shape_rules: Vec<PackageShapeRule>,
    shape_content_extensions: Vec<String>,
    content_category_rules: Vec<ContentCategoryRule>,
    archive_extensions: Vec<String>,
    streamed_asset_extensions: Vec<String>,
    linkable_extensions: Vec<String>,
    copy_only_extensions: Vec<String>,
    loader_state_folders: Vec<String>,
    vortex_aliases: BTreeMap<String, Vec<String>>,
}

fn package_vocabulary() -> &'static PackageVocabulary
{
    static VOCABULARY: OnceLock<PackageVocabulary> = OnceLock::new();
    return VOCABULARY.get_or_init(|| {
        let mut shape_rules: Vec<PackageShapeRule> = Vec::new();
        let mut shape_content_extensions: Vec<String> = Vec::new();
        let mut category_rules: Vec<ContentCategoryRule> = Vec::new();
        let mut archive_extensions: Vec<String> = Vec::new();
        let mut streamed_extensions: Vec<String> = Vec::new();
        let mut linkable_extensions: Vec<String> = Vec::new();
        let mut copy_only_extensions: Vec<String> = Vec::new();
        let mut loader_state_folders: Vec<String> = Vec::new();
        let mut vortex_aliases: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let Ok(roots) = crate::capabilities::platform_package_roots() else
        {
            return PackageVocabulary {
                shape_rules,
                shape_content_extensions,
                content_category_rules: category_rules,
                archive_extensions,
                streamed_asset_extensions: streamed_extensions,
                linkable_extensions,
                copy_only_extensions,
                loader_state_folders,
                vortex_aliases,
            };
        };
        let Ok(packages) = crate::capabilities::load_packages(&roots) else
        {
            return PackageVocabulary {
                shape_rules,
                shape_content_extensions,
                content_category_rules: category_rules,
                archive_extensions,
                streamed_asset_extensions: streamed_extensions,
                linkable_extensions,
                copy_only_extensions,
                loader_state_folders,
                vortex_aliases,
            };
        };
        let mut seen_shapes: BTreeSet<PackageShape> = BTreeSet::new();
        let mut seen_categories: BTreeSet<ContentCategory> = BTreeSet::new();
        let mut fallback_shapes: Vec<PackageShapeRule> = Vec::new();
        let mut fallback_categories: Vec<ContentCategoryRule> = Vec::new();
        for record in packages.records()
        {
            let crate::capabilities::PackageOutcome::Loaded(package) = &record.outcome else
            {
                continue;
            };
            if let Some(shapes) = &package.shapes
            {
                extend_unique(&mut shape_content_extensions, &shapes.content_extensions);
                for rule in &shapes.rules
                {
                    if !seen_shapes.insert(rule.id.clone())
                    {
                        continue;
                    }
                    if rule.kind == PackageShapeRuleKind::Fallback
                    {
                        fallback_shapes.push(rule.clone());
                    }
                    else
                    {
                        shape_rules.push(rule.clone());
                    }
                }
            }
            if let Some(categories) = &package.content_categories
            {
                for rule in &categories.rules
                {
                    if !seen_categories.insert(rule.id.clone())
                    {
                        continue;
                    }
                    if rule.fallback
                    {
                        fallback_categories.push(rule.clone());
                    }
                    else
                    {
                        category_rules.push(rule.clone());
                    }
                }
            }
            if let Some(metadata) = &package.metadata
                && let Some(vortex) = metadata.vortex.as_ref()
            {
                let aliases = vortex_aliases
                    .entry(vortex.to_ascii_lowercase())
                    .or_default();
                let mut values = vec![vortex.to_ascii_lowercase()];
                values.extend(metadata.vortex_aliases.iter().map(|alias| return alias.to_ascii_lowercase()));
                extend_unique(aliases, &values);
            }
            if let Some(compatibility) = &package.compatibility
            {
                extend_unique(&mut archive_extensions, &compatibility.content.archive_extensions);
                extend_unique(&mut streamed_extensions, &compatibility.content.streamed_asset_extensions);
                extend_unique(&mut linkable_extensions, &compatibility.content.linkable_extensions);
                extend_unique(&mut copy_only_extensions, &compatibility.content.copy_only_extensions);
                extend_unique(&mut loader_state_folders, &compatibility.content.loader_state_folders);
            }
        }
        shape_rules.extend(fallback_shapes);
        category_rules.extend(fallback_categories);
        return PackageVocabulary {
            shape_rules,
            shape_content_extensions,
            content_category_rules: category_rules,
            archive_extensions,
            streamed_asset_extensions: streamed_extensions,
            linkable_extensions,
            copy_only_extensions,
            loader_state_folders,
            vortex_aliases,
        };
    });
}

fn extend_unique(target: &mut Vec<String>, values: &[String])
{
    for value in values
    {
        if !target.contains(value)
        {
            target.push(value.clone());
        }
    }
}

pub(crate) fn package_shape_rules() -> &'static [PackageShapeRule]
{
    return &package_vocabulary().shape_rules;
}

// multi-match-resolution: package shape rule lookup
pub(crate) fn package_shape_rule(shape: &PackageShape) -> Option<&'static PackageShapeRule>
{
    let matching: Vec<&PackageShapeRule> = package_vocabulary()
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
    return &package_vocabulary().shape_content_extensions;
}

pub(crate) fn content_category_rules() -> &'static [ContentCategoryRule]
{
    return &package_vocabulary().content_category_rules;
}

// multi-match-resolution: content category rule lookup
pub(crate) fn content_category_rule(
    category: &ContentCategory,
) -> Option<&'static ContentCategoryRule>
{
    let matching: Vec<&ContentCategoryRule> = package_vocabulary()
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
    return &package_vocabulary().archive_extensions;
}

pub(crate) fn streamed_asset_extensions() -> &'static [String]
{
    return &package_vocabulary().streamed_asset_extensions;
}

pub(crate) fn linkable_extensions() -> &'static [String]
{
    return &package_vocabulary().linkable_extensions;
}

pub(crate) fn copy_only_extensions() -> &'static [String]
{
    return &package_vocabulary().copy_only_extensions;
}

pub(crate) fn loader_state_folders() -> &'static [String]
{
    return &package_vocabulary().loader_state_folders;
}

pub(crate) fn vortex_game_aliases(wanted: &str) -> &'static [String]
{
    static NONE: [String; 0] = [];
    return package_vocabulary()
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
