/// Newly added profile entries are spaced 100 priorities apart.
const LOAD_ORDER_STEP: i32 = 100;
use crate::model::{
    AppError, DeclaredDependency, ModConfigJson, PackageMetadata, ProfileJson, ProfileModEntry,
};
use crate::parsing::{
    has_requirement_declaration, ecosystem_platform_dependencies, read_mod_config_json, version_satisfies,
};
use crate::reporting::state_directory;
use crate::workspace::{
    MatchableMod, load_profile_for_edit, match_mods, matchable_for, write_profile_json,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
#[cfg(test)]
use std::env;
#[cfg(test)]
use std::path::PathBuf;
#[cfg(test)]
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const DECLARED_STATUS_SATISFIED: &str = "satisfied";
/// An imported provider exists but is not enabled in this profile.
pub(crate) const DECLARED_STATUS_AVAILABLE: &str = "available";
pub(crate) const DECLARED_STATUS_MISSING: &str = "missing";
pub(crate) const DECLARED_STATUS_CONFLICTING: &str = "conflicting";
/// The provider is enabled but declares a version the requirement rejects.
pub(crate) const DECLARED_STATUS_VERSION_MISMATCH: &str = "version-mismatch";
/// The dependency is a loader/runtime the ecosystem supplies itself.
pub(crate) const DECLARED_STATUS_PLATFORM: &str = "platform";

/// Whether the metadata document's own ecosystem supplies this id. The
/// platform set comes from the format the document was parsed as, so a Forge
/// requirement on `fabricloader` is a real missing dependency.
fn is_platform_dependency(metadata: &PackageMetadata, id: &str) -> bool
{
    let id = id.trim();
    return ecosystem_platform_dependencies(&metadata.format)
        .iter()
        .any(|platform| platform.eq_ignore_ascii_case(id));
}

/// One dependency (or declared conflict) from a package's own machine-readable
/// metadata, evaluated against a profile and the imported library.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct DeclaredRequirement
{
    /// The mod that declares the dependency.
    pub(crate) dependent: String,
    /// The dependency id as the package metadata names it.
    pub(crate) dependency: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    /// The declared kind: `requires`, `conflicts`, or a mandatory Forge
    /// `after`/`before` (see `has_requirement_declaration`).
    pub(crate) kind: String,
    pub(crate) mandatory: bool,
    /// Package-relative metadata file the declaration came from.
    pub(crate) evidence: String,
    /// Enabled provider mod id, or an imported-but-disabled provider id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) provider: Option<String>,
    /// Version the provider's metadata declares for this dependency, when it
    /// was readable and comparable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) provider_version: Option<String>,
    pub(crate) provider_enabled: bool,
    /// One of the `DECLARED_STATUS_*` values.
    pub(crate) status: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SatisfiedDependency
{
    pub(crate) dependent: String,
    pub(crate) dependency: String,
    pub(crate) provider: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct DeclaredSatisfyReport
{
    pub(crate) profile: String,
    /// Providers enabled by this call, with the requirements they satisfy.
    pub(crate) enabled: Vec<SatisfiedDependency>,
    /// Mandatory requirements no imported mod can satisfy.
    pub(crate) missing: Vec<DeclaredRequirement>,
    /// Requirements whose imported provider declares a version the predicate
    /// rejects; enabling it would not satisfy them, so `--satisfy` leaves it off.
    pub(crate) refused: Vec<DeclaredRequirement>,
    /// Declared conflicts that enabling a provider would create, so
    /// `--satisfy` leaves that provider off.
    pub(crate) conflicting: Vec<DeclaredRequirement>,
    pub(crate) requirements: usize,
}

/// Evaluate every enabled mod's declared `requires`/`conflicts` metadata
/// against the profile. Providers are matched through the same id/name/root/
/// metadata matcher the load-order solver uses, so an ecosystem id
/// (`fabric-api`) finds the imported package that declares it even when the
/// manager's library id differs.
pub(crate) fn collect_declared_requirements(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<DeclaredRequirement>, AppError>
{
    return requirements_with_enabled(game_root, profile_name, &BTreeSet::new());
}

/// Enable imported mods that provide a mandatory requirement the profile
/// leaves disabled. Nothing is downloaded: a missing provider is reported, not
/// fetched.
pub(crate) fn satisfy_declared_dependencies(
    game_root: &Path,
    profile_name: &str,
) -> Result<DeclaredSatisfyReport, AppError>
{
    let requirements = collect_declared_requirements(game_root, profile_name)?;
    let missing: Vec<DeclaredRequirement> = requirements
        .iter()
        .filter(|requirement| requirement.status == DECLARED_STATUS_MISSING)
        .cloned()
        .collect();
    let refused: Vec<DeclaredRequirement> = requirements
        .iter()
        .filter(|requirement| requirement.status == DECLARED_STATUS_VERSION_MISMATCH)
        .cloned()
        .collect();
    let mut by_provider: BTreeMap<String, Vec<SatisfiedDependency>> = BTreeMap::new();
    for requirement in &requirements
    {
        if requirement.status != DECLARED_STATUS_AVAILABLE
        {
            continue;
        }
        let Some(provider) = requirement.provider.clone() else {
            continue;
        };
        by_provider
            .entry(provider.clone())
            .or_default()
            .push(SatisfiedDependency {
                dependent: requirement.dependent.clone(),
                dependency: requirement.dependency.clone(),
                provider,
            });
    }
    // A provider that would enter a declared conflict, with an enabled mod or
    // with another provider enabled here, stays off: enabling it would turn
    // preflight's "run `deps --satisfy`" warning into a blocker.
    let candidates: BTreeSet<String> = by_provider.keys().cloned().collect();
    let conflicting: Vec<DeclaredRequirement> =
        requirements_with_enabled(game_root, profile_name, &candidates)?
            .into_iter()
            .filter(|requirement| requirement.status == DECLARED_STATUS_CONFLICTING)
            .filter(|requirement| {
                candidates.contains(&requirement.dependent)
                    || requirement
                        .provider
                        .as_ref()
                        .is_some_and(|provider| candidates.contains(provider))
            })
            .collect();
    for requirement in &conflicting
    {
        by_provider.remove(&requirement.dependent);
        if let Some(provider) = &requirement.provider
        {
            by_provider.remove(provider);
        }
    }
    let enabled = enable_providers(game_root, profile_name, &by_provider)?;
    return Ok(DeclaredSatisfyReport {
        profile: profile_name.to_string(),
        enabled,
        missing,
        refused,
        conflicting,
        requirements: requirements.len(),
    });
}

fn enable_providers(
    game_root: &Path,
    profile_name: &str,
    by_provider: &BTreeMap<String, Vec<SatisfiedDependency>>,
) -> Result<Vec<SatisfiedDependency>, AppError>
{
    if by_provider.is_empty()
    {
        return Ok(Vec::new());
    }
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let mut next_order = profile
        .mods
        .iter()
        .map(|entry| entry.load_order)
        .max()
        .unwrap_or(0)
        + LOAD_ORDER_STEP;
    let mut enabled = Vec::new();
    for (provider, pairs) in by_provider
    {
        match profile.mods.iter_mut().find(|entry| &entry.id == provider)
        {
            Some(entry) => entry.enabled = true,
            None =>
            {
                profile.mods.push(ProfileModEntry {
                    id: provider.clone(),
                    enabled: true,
                    load_order: next_order,
                    config: state_directory(game_root)
                        .join("mods")
                        .join(provider)
                        .join("mod.json"),
                    ..Default::default()
                });
                next_order += LOAD_ORDER_STEP;
            }
        }
        enabled.extend(pairs.iter().cloned());
    }
    profile.mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    write_profile_json(game_root, &profile)?;
    return Ok(enabled);
}

/// The provider's version for `dependency_id`, read from metadata of the same
/// ecosystem. The ecosystem id is the primary match (a package can declare
/// several ids); the library id is the fallback when the provider document does
/// not name the dependency itself.
fn provider_version<'a>(
    versions: &'a [ProviderVersion],
    format: &str,
    dependency_id: &str,
    provider_id: &str,
) -> Option<&'a str>
{
    // Only the chosen provider's own declaration counts: another library mod
    // declaring the same id (an old disabled copy, a duplicate import) may
    // carry a different version, and comparing it hid or invented mismatches.
    let dependency_id = dependency_id.to_ascii_lowercase();
    let declared_by_provider = versions.iter().find(|row| {
        row.format == format && row.mod_id == provider_id && row.id == dependency_id
    });
    if let Some(row) = declared_by_provider
    {
        return Some(row.version.as_str());
    }
    let by_mod = versions
        .iter()
        .find(|row| row.format == format && row.mod_id == provider_id);
    return by_mod.map(|row| row.version.as_str());
}

/// The profile's declared requirements as they would read with the library
/// mods in `extra` enabled as well (none for the profile as it stands).
fn requirements_with_enabled(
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

fn declared_for_mod(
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

fn library_configs(game_root: &Path) -> Vec<ModConfigJson>
{
    let mut configs = Vec::new();
    let Ok(entries) = fs::read_dir(state_directory(game_root).join("mods")) else {
        return configs;
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        if let Ok(config) = read_mod_config_json(&entry.path().join("mod.json"))
        {
            configs.push(config);
        }
    }
    // Directory order is not specified by the filesystem; sort so which of two
    // mods that declare the same id is chosen as the provider is deterministic.
    configs.sort_by(|left, right| left.id.cmp(&right.id));
    return configs;
}

/// The profile's provider candidates and enabled ids, shared by every
/// declaration evaluated for one profile.
struct DependencyScope<'a>
{
    matchable: &'a [MatchableMod],
    enabled: &'a BTreeSet<String>,
    versions: &'a [ProviderVersion],
    /// Library mod id -> the ecosystem ids its metadata declares (lowercase).
    declared: &'a BTreeMap<String, BTreeSet<String>>,
}

/// The ecosystem ids each library mod's metadata declares: who a mod is, as
/// its own package says, whatever its library id.
fn declared_ecosystem_ids(library: &[ModConfigJson]) -> BTreeMap<String, BTreeSet<String>>
{
    let mut declared: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for config in library
    {
        let ids: BTreeSet<String> = config
            .package_metadata
            .iter()
            .filter_map(|metadata| metadata.id.as_deref())
            .map(str::to_ascii_lowercase)
            .collect();
        if !ids.is_empty()
        {
            declared.insert(config.id.clone(), ids);
        }
    }
    return declared;
}

/// One metadata document's own version for one of its declared ids.
struct ProviderVersion
{
    format: String,
    /// The ecosystem id the document declares, lowercased for matching.
    id: String,
    /// The manager's library id for the package carrying the document.
    mod_id: String,
    version: String,
}

/// Every imported mod plus any profile member whose config is missing, so a
/// disabled provider still matches by id.
fn library_matchable(profile: &ProfileJson, library: &[ModConfigJson]) -> Vec<MatchableMod>
{
    let mut matchable: Vec<MatchableMod> = library
        .iter()
        .map(|config| matchable_for(&config.id, Some(config)))
        .collect();
    for entry in &profile.mods
    {
        if !matchable.iter().any(|candidate| candidate.id == entry.id)
        {
            let matchable_for_value = matchable_for(&entry.id, None);
            matchable.push(matchable_for_value);
        }
    }
    return matchable;
}

fn provider_versions(library: &[ModConfigJson]) -> Vec<ProviderVersion>
{
    let mut versions = Vec::new();
    for config in library
    {
        for metadata in &config.package_metadata
        {
            let Some(id) = &metadata.id else
            {
                continue;
            };
            let Some(version) = &metadata.version else
            {
                continue;
            };
            versions.push(ProviderVersion {
                format: metadata.format.clone(),
                id: id.to_ascii_lowercase(),
                mod_id: config.id.clone(),
                version: version.clone(),
            });
        }
    }
    return versions;
}

/// Where a declared dependency was found: the providing mod if any, whether it
/// is enabled, its declared version when known, and the resulting status.
struct DeclaredMatch
{
    provider: Option<String>,
    provider_version: Option<String>,
    provider_enabled: bool,
    status: &'static str,
}
