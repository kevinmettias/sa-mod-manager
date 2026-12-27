//! `bootstrap.toml`: the checks and steps that make an install ready for mods.

use super::{
    KnownFields, LoadedPackage, optional_string_list, parse_extensible_strategy, parse_known_fields,
    required_text, validate_discovery_name, validate_relative_destination,
};
use crate::prelude::*;

/// One runtime requirement a package's game needs to load mods, checked at the
/// game root.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct BootstrapCheckSpec
{
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) path: String,
    /// Alternative paths where any one satisfies the check (`path` itself is
    /// also accepted).
    pub(crate) alternatives: Vec<String>,
    pub(crate) required: bool,
    /// When set, the check only counts as required if this file contains the
    /// given text (case-insensitive).
    pub(crate) required_when_path: Option<String>,
    pub(crate) required_when_contains: Option<String>,
    pub(crate) directory: bool,
}

/// An executable whose large-address-aware PE flag a package's bootstrap
/// report checks. Present files get a check entry; absent files are skipped.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct BootstrapLaaSpec
{
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) path: String,
    /// Detail shown when the executable is not large-address-aware.
    pub(crate) missing_detail: String,
}

/// A game executable a package's bootstrap report checks: the first present
/// alternative is inspected for its detected version and large-address-aware
/// PE flag, and `require_*` selects which of those the check demands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct BootstrapExecutableSpec
{
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) path: String,
    pub(crate) alternatives: Vec<String>,
    pub(crate) required: bool,
    pub(crate) require_laa: bool,
    pub(crate) require_supported_version: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct BootstrapSpec
{
    /// Bootstrap strategy this policy executes (declared in
    /// `bootstrap.toml`); execution dispatches on it and reporting reads it.
    // strategy-selection: strategy
    pub(crate) strategy: Option<crate::game::BootstrapStrategy>,
    pub(crate) executables: Vec<BootstrapExecutableSpec>,
    pub(crate) checks: Vec<BootstrapCheckSpec>,
    pub(crate) large_address_aware: Vec<BootstrapLaaSpec>,
}

pub(super) fn merge_bootstrap_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.bootstrap.is_some();
    let mut spec = resolved.bootstrap.take().unwrap_or_default();
    let mut executable_ids: BTreeSet<String> =
        spec.executables.iter().map(|item| item.id.clone()).collect();
    let mut check_ids: BTreeSet<String> = spec.checks.iter().map(|item| item.id.clone()).collect();
    let mut laa_ids: BTreeSet<String> = spec
        .large_address_aware
        .iter()
        .map(|item| item.id.clone())
        .collect();
    for dependency in dependencies
    {
        let Some(bootstrap) = &dependency.bootstrap else
        {
            continue;
        };
        if spec.strategy.is_none()
        {
            spec.strategy = bootstrap.strategy.clone();
        }
        for executable in &bootstrap.executables
        {
            if executable_ids.insert(executable.id.clone())
            {
                spec.executables.push(executable.clone());
            }
        }
        for check in &bootstrap.checks
        {
            if check_ids.insert(check.id.clone())
            {
                spec.checks.push(check.clone());
            }
        }
        for laa in &bootstrap.large_address_aware
        {
            if laa_ids.insert(laa.id.clone())
            {
                spec.large_address_aware.push(laa.clone());
            }
        }
    }
    resolved.bootstrap = (declared
        || !spec.executables.is_empty()
        || !spec.checks.is_empty()
        || !spec.large_address_aware.is_empty())
    .then_some(spec);
}

/// The fields of a `[[check]]` entry, here and in `diagnostics.toml`.
pub(super) const CHECK_FIELDS: &[&str] = &[
    "id", "label", "path", "required", "kind", "any_of", "required_when_path",
    "required_when_contains",
];

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["strategy", "check", "executable", "large_address_aware"]),
    ("check", CHECK_FIELDS),
    (
        "executable",
        &[
            "id", "label", "path", "any_of", "required", "require_laa", "require_supported_version",
        ],
    ),
    ("large_address_aware", &["id", "label", "path", "missing_detail"]),
];

pub(super) fn parse_bootstrap_spec(path: &Path) -> Result<BootstrapSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let strategy = Some(
        parse_extensible_strategy(
            &root,
            "bootstrap",
            &crate::game::BootstrapStrategy::ALL,
            crate::game::BootstrapStrategy::id,
            crate::game::BootstrapStrategy::Custom,
        )?
        .unwrap_or(crate::game::BootstrapStrategy::VerificationRules),
    );
    // A strategy of the package itself decides what to look at; the fixed one only knows the checks.
    let is_own_strategy = matches!(&strategy, Some(crate::game::BootstrapStrategy::Custom(_)));
    let checks = if is_own_strategy && !root.contains_key("check")
    {
        Vec::new()
    }
    else
    {
        parse_checks_table(&root, path)?
    };
    let executables = match root.get("executable").and_then(toml::Value::as_array)
    {
        Some(entries) =>
        {
            let mut specs = Vec::with_capacity(entries.len());
            let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
            for entry in entries
            {
                let Some(table) = entry.as_table() else
                {
                    return Err(format!("{} has an executable that is not a table", path.display()));
                };
                let id = required_text(table, "id")?.to_string();
                PackageId::parse(&id).map_err(|reason| format!("executable id: {reason}"))?;
                if !seen.insert(id.clone())
                {
                    return Err(format!("executable `{id}` is declared twice"));
                }
                let label = required_text(table, "label")?.to_string();
                let relative = required_text(table, "path")?.to_string();
                validate_relative_destination("executable", &relative)?;
                if relative.trim_matches('/').is_empty() || relative.trim_matches('/') == "."
                {
                    return Err(format!("executable `{id}` path must name a file"));
                }
                let mut alternatives = Vec::new();
                for alternative in optional_string_list(table, "any_of")?
                {
                    validate_relative_destination("executable alternative", &alternative)?;
                    if alternative.trim_matches('/').is_empty()
                        || alternative.trim_matches('/') == "."
                    {
                        return Err(format!(
                            "executable `{id}` alternative path must name a file"
                        ));
                    }
                    alternatives.push(alternative.replace('\\', "/"));
                }
                let optional_bool = |key: &str| -> Result<bool, String> {
                    return match table.get(key)
                    {
                        None => Ok(false),
                        Some(value) => value.as_bool().ok_or_else(|| {
                            format!("executable `{id}` field `{key}` must be a boolean")
                        }),
                    };
                };
                let required = match table.get("required")
                {
                    None => true,
                    Some(value) => value.as_bool().ok_or_else(|| {
                        format!("executable `{id}` field `required` must be a boolean")
                    })?,
                };
                let require_laa = optional_bool("require_laa")?;
                // domain-vocabulary: allow: package policy schema field name
                let require_supported_version = optional_bool("require_supported_version")?;
                specs.push(BootstrapExecutableSpec {
                    id,
                    label,
                    path: relative.replace('\\', "/"),
                    alternatives,
                    required,
                    require_laa,
                    require_supported_version,
                });
            }
            specs
        }
        None => Vec::new(),
    };
    let large_address_aware = match root.get("large_address_aware").and_then(toml::Value::as_array)
    {
        Some(entries) =>
        {
            let mut specs = Vec::with_capacity(entries.len());
            for entry in entries
            {
                let Some(table) = entry.as_table() else
                {
                    return Err(format!("{} has a large_address_aware that is not a table", path.display()));
                };
                let id = required_text(table, "id")?.to_string();
                if id.is_empty()
                    || id.len() > 96
                    || !id
                        .chars()
                        .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-' || character == '_')
                {
                    return Err(format!("large_address_aware id `{id}` is not a lowercase identifier"));
                }
                let label = required_text(table, "label")?.to_string();
                let relative = required_text(table, "path")?.to_string();
                validate_discovery_name("large-address-aware executable", &relative)?;
                let missing_detail = table
                    .get("missing_detail")
                    .and_then(toml::Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| "not large-address-aware".to_string());
                specs.push(BootstrapLaaSpec {
                    id,
                    label,
                    path: relative,
                    missing_detail,
                });
            }
            specs
        }
        None => Vec::new(),
    };
    return Ok(BootstrapSpec {
        strategy,
        executables,
        checks,
        large_address_aware,
    });
}

pub(super) fn parse_checks_table(root: &toml::Table, path: &Path) -> Result<Vec<BootstrapCheckSpec>, String>
{
    let Some(entries) = root.get("check").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[check]] entries", path.display()));
    };
    let mut checks = Vec::with_capacity(entries.len());
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a check that is not a table", path.display()));
        };
        let id = required_text(table, "id")?.to_string();
        PackageId::parse(&id).map_err(|reason| format!("check id: {reason}"))?;
        if !seen.insert(id.clone())
        {
            return Err(format!("check `{id}` is declared twice"));
        }
        let label = required_text(table, "label")?.to_string();
        let relative = required_text(table, "path")?.to_string();
        validate_relative_destination("check", &relative)?;
        if relative.trim_matches('/').is_empty() || relative.trim_matches('/') == "."
        {
            return Err(format!("check `{id}` path must name a file or folder"));
        }
        let required = table
            .get("required")
            .map_or(Ok(true), |value| {
                value
                    .as_bool()
                    .ok_or_else(|| format!("check `{id}` field `required` must be a boolean"))
            })?;
        let directory = match table.get("kind")
        {
            None => false,
            Some(value) =>
            {
                let Some(kind) = value.as_str() else
                {
                    return Err(format!("check `{id}` field `kind` must be a string"));
                };
                match kind
                {
                    "file" => false,
                    "directory" | "folder" => true,
                    other => return Err(format!("check `{id}` has unknown kind `{other}`")),
                }
            }
        };
        let mut alternatives = Vec::new();
        for alternative in optional_string_list(table, "any_of")?
        {
            validate_relative_destination("check alternative", &alternative)?;
            if alternative.trim_matches('/').is_empty() || alternative.trim_matches('/') == "."
            {
                return Err(format!(
                    "check `{id}` alternative path must name a file or folder"
                ));
            }
            alternatives.push(alternative.replace('\\', "/"));
        }
        let required_when_path = match table.get("required_when_path")
        {
            None => None,
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!(
                        "check `{id}` field `required_when_path` must be a string"
                    ));
                };
                validate_relative_destination("check condition", text)?;
                Some(text.replace('\\', "/"))
            }
        };
        let required_when_contains = match table.get("required_when_contains")
        {
            None => None,
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!(
                        "check `{id}` field `required_when_contains` must be a string"
                    ));
                };
                Some(text.to_string())
            }
        };
        if required_when_path.is_some() != required_when_contains.is_some()
        {
            return Err(format!(
                "check `{id}` must declare both `required_when_path` and `required_when_contains`"
            ));
        }
        checks.push(BootstrapCheckSpec {
            id,
            label,
            path: relative.replace('\\', "/"),
            alternatives,
            required,
            required_when_path,
            required_when_contains,
            directory,
        });
    }
    if checks.is_empty()
    {
        return Err(format!("{} declares no checks", path.display()));
    }
    return Ok(checks);
}

#[cfg(test)]
mod tests;
