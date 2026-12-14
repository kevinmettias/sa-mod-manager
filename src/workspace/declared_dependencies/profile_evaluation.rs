//! Evaluates the declared dependencies of every mod a profile runs, optionally with extra library mods enabled.

use super::{
    DeclaredRequirement, DependencyScope, declared_ecosystem_ids, evaluate_declared,
    library_configs, library_matchable, provider_versions,
};
use crate::model::{AppError, ModConfigJson};
use crate::parsing::read_mod_config_json;
use crate::workspace::load_profile_for_edit;
use std::collections::BTreeSet;
use std::path::Path;

/// The profile's declared requirements as they would read with the library
/// mods in `extra` enabled as well (none for the profile as it stands).
pub(super) fn requirements_with_enabled(
    game_root: &Path,
    profile_name: &str,
    extra: &BTreeSet<String>,
) -> Result<Vec<DeclaredRequirement>, AppError>
{
    let profile = load_profile_for_edit(game_root, profile_name)?;
    // A mod the run skips (disabled in its mod.json, or needs-review) supplies
    // nothing to the run, so it does not satisfy a declared requirement.
    let mut enabled: BTreeSet<String> = profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .filter(|entry| {
            read_mod_config_json(&entry.config)
                .map(|config| crate::planning::is_mod_config_deployable(&config))
                .unwrap_or(true)
        })
        .map(|entry| entry.id.clone())
        .collect();
    enabled.extend(extra.iter().cloned());
    let library = library_configs(game_root);
    let matchable = library_matchable(&profile, &library);
    let versions = provider_versions(&library);
    let declared = declared_ecosystem_ids(&library);
    let scope = DependencyScope {
        matchable: &matchable,
        enabled: &enabled,
        versions: &versions,
        declared: &declared,
    };
    // A mod turned off in its own mod.json is skipped by every run, so it
    // needs nothing. One awaiting review still has its dependencies shown:
    // the review decides whether it runs, and preflight holds it until then.
    let mut dependents: Vec<&str> = profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .filter(|entry| {
            read_mod_config_json(&entry.config)
                .map(|config| config.enabled)
                .unwrap_or(true)
        })
        .map(|entry| entry.id.as_str())
        .collect();
    for id in extra
    {
        if !dependents.contains(&id.as_str())
        {
            dependents.push(id);
        }
    }
    let mut requirements = Vec::new();
    for dependent in dependents
    {
        let Some(config) = library.iter().find(|config| config.id == dependent) else {
            continue;
        };
        let declared_for_mod_value = declared_for_mod(dependent, config, &scope);
        requirements.extend(declared_for_mod_value);
    }
    requirements.sort_by(|left, right| {
        left.dependent
            .cmp(&right.dependent)
            .then_with(|| left.dependency.cmp(&right.dependency))
    });
    return Ok(requirements);
}

pub(super) fn declared_for_mod(
    dependent: &str,
    config: &ModConfigJson,
    scope: &DependencyScope<'_>,
) -> Vec<DeclaredRequirement>
{
    let mut requirements = Vec::new();
    for metadata in &config.package_metadata
    {
        for dependency in &metadata.dependencies
        {
            if let Some(requirement) =
                evaluate_declared(dependent, metadata, dependency, scope)
            {
                requirements.push(requirement);
            }
        }
    }
    return requirements;
}
