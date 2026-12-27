//! `context-rules.toml`: which words in a path mark optional, backup or documentation content.

use super::{KnownFields, LoadedPackage, optional_string_list, parse_known_fields, required_text};
use crate::prelude::*;

/// One path-vocabulary context hint a package declares in
/// `context-rules.toml`: any alias appearing in a package path adds the hint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ContextRuleSpec
{
    pub(crate) aliases: Vec<String>,
    pub(crate) hint: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct ContextRulesSpec
{
    pub(crate) rules: Vec<ContextRuleSpec>,
}

pub(super) fn merge_context_rules_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.context_rules.is_some();
    let mut spec = resolved.context_rules.take().unwrap_or_default();
    for dependency in dependencies
    {
        let Some(context_rules) = &dependency.context_rules else
        {
            continue;
        };
        for rule in &context_rules.rules
        {
            if !spec.rules.contains(rule)
            {
                spec.rules.push(rule.clone());
            }
        }
    }
    resolved.context_rules = (declared || !spec.rules.is_empty()).then_some(spec);
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["rule"]),
    ("rule", &["aliases", "hint"]),
];

pub(super) fn parse_context_rules_spec(path: &Path) -> Result<ContextRulesSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(entries) = root.get("rule").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[rule]] entries", path.display()));
    };
    let mut rules = Vec::with_capacity(entries.len());
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a rule that is not a table", path.display()));
        };
        let aliases: Vec<String> = optional_string_list(table, "aliases")?
            .into_iter()
            .map(|alias| alias.trim().to_ascii_lowercase())
            .filter(|alias| !alias.is_empty())
            .collect();
        if aliases.is_empty()
        {
            return Err(format!("{} context rule must declare aliases", path.display()));
        }
        let hint = required_text(table, "hint")?.trim().to_string();
        if hint.is_empty()
        {
            return Err(format!("{} context rule hint must not be empty", path.display()));
        }
        rules.push(ContextRuleSpec { aliases, hint });
    }
    if rules.is_empty()
    {
        return Err(format!("{} declares no context rules", path.display()));
    }
    return Ok(ContextRulesSpec { rules });
}
