use std::fs;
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

fn evaluate_declared(
    dependent: &str,
    metadata: &PackageMetadata,
    dependency: &DeclaredDependency,
    scope: &DependencyScope<'_>,
) -> Option<DeclaredRequirement>
{
    // An ecosystem id is an identifier, not a name fragment: the mods whose
    // metadata declares it provide it. Only when none does is it looked for
    // among mods that declare no id of their own (a jar named for it); a mod
    // that declares another id (`sodium-extra`, an add-on needing Sodium) is
    // not a stand-in for it.
    let wanted = dependency.id.trim().to_ascii_lowercase();
    let declaring: Vec<String> = scope
        .matchable
        .iter()
        .map(|candidate| candidate.id.clone())
        .filter(|id| scope.declared.get(id).is_some_and(|ids| ids.contains(&wanted)))
        .collect();
    let candidates: Vec<String> = if declaring.is_empty()
    {
        match_mods(scope.matchable, &dependency.id)
            .into_iter()
            .filter(|id| !scope.declared.contains_key(id))
            .collect()
    }
    else
    {
        declaring
    }
    .into_iter()
    .filter(|id| id != dependent)
    .collect();
    let enabled_provider = candidates
        .iter()
        .find(|id| scope.enabled.contains(*id))
        .cloned();
    // A mandatory Forge dependency that also orders itself is still required.
    let kind = if has_requirement_declaration(&metadata.format, dependency)
    {
        "requires"
    }
    else
    {
        dependency.kind.as_str()
    };
    return match kind
    {
        "requires" =>
        {
            // The loader itself (forge, minecraft, ...) is supplied by the
            // platform, never by a mod: a library mod whose name merely
            // contains the id must not stand in for it.
            let matched = if is_platform_dependency(metadata, &dependency.id)
            {
                DeclaredMatch {
                    provider: None,
                    provider_version: None,
                    provider_enabled: false,
                    status: DECLARED_STATUS_PLATFORM,
                }
            }
            else if let Some(provider) = enabled_provider
            {
                DeclaredMatch {
                    provider: Some(provider),
                    provider_version: None,
                    provider_enabled: true,
                    status: DECLARED_STATUS_SATISFIED,
                }
            }
            else if let Some(provider) = candidates.first().cloned()
            {
                DeclaredMatch {
                    provider: Some(provider),
                    provider_version: None,
                    provider_enabled: false,
                    status: DECLARED_STATUS_AVAILABLE,
                }
            }
            else
            {
                DeclaredMatch {
                    provider: None,
                    provider_version: None,
                    provider_enabled: false,
                    status: DECLARED_STATUS_MISSING,
                }
            };
            let matched = apply_version_constraint(matched, metadata, dependency, scope);
            Some(requirement_row(dependent, metadata, dependency, matched))
        }
        // A declared conflict only matters when the conflicting provider is
        // enabled; otherwise there is nothing to report.
        "conflicts" =>
        {
            let matched = DeclaredMatch {
                provider: Some(enabled_provider?),
                provider_version: None,
                provider_enabled: true,
                status: DECLARED_STATUS_CONFLICTING,
            };
            Some(requirement_row(dependent, metadata, dependency, matched))
        }
        _ => None,
    }
}

/// A mandatory requirement can name a version predicate (`>=1.2`,
/// `[1.20,1.21)`, `1.2.x`). When the provider declares a comparable version
/// that the predicate rejects, the requirement is a mismatch rather than
/// satisfied — whether the provider is enabled or merely imported, so
/// `deps --satisfy` never enables a provider that cannot help. Unknown shapes
/// (a branch name, a pre-release suffix) leave the status alone: the evaluator
/// never guesses.
fn apply_version_constraint(
    mut matched: DeclaredMatch,
    metadata: &PackageMetadata,
    dependency: &DeclaredDependency,
    scope: &DependencyScope<'_>,
) -> DeclaredMatch
{
    let Some(provider) = matched.provider.clone() else
    {
        return matched;
    };
    let Some(requirement) = dependency.version.as_deref() else
    {
        return matched;
    };
    let known = provider_version(scope.versions, &metadata.format, &dependency.id, &provider);
    let Some(known) = known else
    {
        return matched;
    };
    matched.provider_version = Some(known.to_string());
    if version_satisfies(requirement, known) == Some(false)
    {
        matched.status = DECLARED_STATUS_VERSION_MISMATCH;
    }
    return matched;
}

fn requirement_row(
    dependent: &str,
    metadata: &PackageMetadata,
    dependency: &DeclaredDependency,
    matched: DeclaredMatch,
) -> DeclaredRequirement
{
    return DeclaredRequirement {
        dependent: dependent.to_string(),
        dependency: dependency.id.clone(),
        version: dependency.version.clone(),
        kind: dependency.kind.clone(),
        mandatory: dependency.mandatory,
        evidence: metadata.source.clone(),
        provider: matched.provider,
        provider_version: matched.provider_version,
        provider_enabled: matched.provider_enabled,
        status: matched.status.to_string(),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order

    fn write_json(path: &Path, value: &serde_json::Value)
    {
        fs::create_dir_all(path.parent().fixture("parent")).fixture("create dirs");
        fs::write(
            path,
            serde_json::to_string_pretty(value).fixture("serialize fixture"),
        )
        .fixture("write fixture");
    }

    fn fixture_root() -> PathBuf
    {
        // Nanosecond stamp: two tests in one process must not share a fixture.
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-declared-{}-{stamp}",
            std::process::id()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root).fixture("clear fixture");
        }
        fs::create_dir_all(&root).fixture("create fixture");
        return root;
    }

    fn declared_entry(kind: &str, id: &str) -> serde_json::Value
    {
        return serde_json::json!({
            "id": id,
            "kind": kind,
            "mandatory": true,
        });
    }

    /// How one mod config's metadata document declares its dependencies.
    struct DeclaredFixture<'a>
    {
        metadata_id: &'a str,
        format: &'a str,
        depends: &'a [&'a str],
        /// `requires` entries carrying a version predicate.
        versioned_depends: &'a [(&'a str, &'a str)],
        breaks: &'a [&'a str],
    }

    /// One mod config with Fabric metadata declaring `depends`/`breaks`.
    /// The dependency lists a fixture mod declares.
    struct ModLinks<'a>
    {
        depends: &'a [&'a str],
        breaks: &'a [&'a str],
    }

    fn write_mod(root: &Path, id: &str, metadata_id: &str, links: ModLinks<'_>)
    {
        let fixture = DeclaredFixture {
            metadata_id,
            format: "fabric",
            depends: links.depends,
            versioned_depends: &[],
            breaks: links.breaks,
        };
        write_mod_fixture(root, id, &fixture);
    }

    fn write_mod_fixture(root: &Path, id: &str, fixture: &DeclaredFixture<'_>)
    {
        let mut dependencies: Vec<serde_json::Value> = Vec::new();
        dependencies.extend(
            fixture
                .depends
                .iter()
                .map(|dependency| declared_entry("requires", dependency)),
        );
        dependencies.extend(
            fixture
                .versioned_depends
                .iter()
                .map(|(dependency, version)| {
                    serde_json::json!({
                        "id": dependency,
                        "kind": "requires",
                        "mandatory": true,
                        "version": version,
                    })
                }),
        );
        dependencies.extend(
            fixture
                .breaks
                .iter()
                .map(|dependency| declared_entry("conflicts", dependency)),
        );
        write_json(
            &state_directory(root).join("mods").join(id).join("mod.json"),
            &serde_json::json!({
                "version": 1,
                "id": id,
                "package": root.join("packages").join(id).display().to_string(),
                "enabled": true,
                "install_roots": [],
                "package_metadata": [{
                    "source": "metadata",
                    "format": fixture.format,
                    "id": fixture.metadata_id,
                    "name": fixture.metadata_id,
                    "version": "1.0.0",
                    "dependencies": dependencies
                }]
            }),
        );
    }

    /// Whether a fixture profile row is enabled.
    #[derive(Clone, Copy)]
    enum ProfileRowState
    {
        Enabled,
        Disabled,
    }

    impl ProfileRowState
    {
        fn is_enabled(self) -> bool
        {
            return matches!(self, ProfileRowState::Enabled);
        }
    }

    fn write_profile_row(root: &Path, id: &str, state: ProfileRowState)
    {
        let path = state_directory(root).join("profiles").join("test.json");
        let mut profile: serde_json::Value = if path.exists()
        {
            serde_json::from_str(&fs::read_to_string(&path).fixture("read profile"))
                .fixture("parse profile")
        }
        else
        {
            serde_json::json!({
                "version": 1,
                "name": "test",
                "game_root": root.display().to_string(),
                "mods": []
            })
        };
        let mods = profile["mods"].as_array_mut().fixture("mods array");
        mods.push(serde_json::json!({
            "id": id,
            "enabled": state.is_enabled(),
            "load_order": mods.len() as i64,
            "config": state_directory(root).join("mods").join(id).join("mod.json").display().to_string(),
        }));
        write_json(&path, &profile);
    }

    fn status_of<'a>(requirements: &'a [DeclaredRequirement], dependency: &str) -> &'a str
    {
        return &requirements
            .iter()
            .find(|requirement| requirement.dependency == dependency)
            .fixture("requirement is listed")
            .status;
    }

    #[test]
    fn declared_requirements_are_classified()
    {
        let root = fixture_root();
        // The app names its dependency by ecosystem id, not by library id.
        write_mod(&root, "app", "app", ModLinks { depends: &["librarymod", "fabricloader", "absentmod"], breaks: &["rivalmod"] });
        write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_mod(&root, "rival", "rivalmod", ModLinks { depends: &[], breaks: &[] });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "library", ProfileRowState::Disabled);
        write_profile_row(&root, "rival", ProfileRowState::Enabled);
        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        assert_eq!(
            status_of(&requirements, "librarymod"),
            DECLARED_STATUS_AVAILABLE
        );
        let library = requirements
            .iter()
            .find(|requirement| requirement.dependency == "librarymod")
            .fixture("library requirement");
        assert_eq!(library.provider.as_deref(), Some("library"));
        assert!(!library.provider_enabled);
        assert_eq!(
            status_of(&requirements, "fabricloader"),
            DECLARED_STATUS_PLATFORM
        );
        assert_eq!(status_of(&requirements, "absentmod"), DECLARED_STATUS_MISSING);
        assert_eq!(
            status_of(&requirements, "rivalmod"),
            DECLARED_STATUS_CONFLICTING
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn platform_ids_are_scoped_to_the_declaring_ecosystem()
    {
        let root = fixture_root();
        // A Forge document requiring Fabric's loader names a real dependency;
        // only the ids its own ecosystem supplies are platform.
        let fixture = DeclaredFixture {
            metadata_id: "app",
            format: "forge",
            depends: &["forge", "minecraft", "fabricloader"],
            versioned_depends: &[],
            breaks: &[],
        };
        write_mod_fixture(&root, "app", &fixture);
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        assert_eq!(status_of(&requirements, "forge"), DECLARED_STATUS_PLATFORM);
        assert_eq!(
            status_of(&requirements, "minecraft"),
            DECLARED_STATUS_PLATFORM
        );
        assert_eq!(
            status_of(&requirements, "fabricloader"),
            DECLARED_STATUS_MISSING,
            "another ecosystem's loader is not platform"
        );
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn a_platform_dependency_is_never_matched_to_a_mod_named_after_it()
    {
        // A dependency on the loader itself (`forge`) was first matched to
        // library mods by substring, so an enabled `jei_forge` "provided"
        // Forge and its own version was checked against Forge's range: a
        // version-mismatch blocker Forge would never raise.
        let root = fixture_root();
        let app = DeclaredFixture {
            metadata_id: "app",
            format: "forge",
            depends: &[],
            versioned_depends: &[("forge", "[47,)")],
            breaks: &[],
        };
        write_mod_fixture(&root, "app", &app);
        let jei = DeclaredFixture {
            metadata_id: "jei",
            format: "forge",
            depends: &[],
            versioned_depends: &[],
            breaks: &[],
        };
        write_mod_fixture(&root, "jei_forge", &jei);
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "jei_forge", ProfileRowState::Enabled);

        let requirements = collect_declared_requirements(&root, "test").fixture("collect");

        assert_eq!(status_of(&requirements, "forge"), DECLARED_STATUS_PLATFORM);
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn a_version_predicate_decides_whether_the_provider_satisfies()
    {
        let root = fixture_root();
        let fixture = DeclaredFixture {
            metadata_id: "app",
            format: "fabric",
            depends: &[],
            versioned_depends: &[
                ("librarymod", ">=1.0"),
                ("librarymod", ">=2.0"),
                ("librarymod", "git"),
            ],
            breaks: &[],
        };
        write_mod_fixture(&root, "app", &fixture);
        write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "library", ProfileRowState::Enabled);
        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        let status_for = |predicate: &str| -> &str {
            &requirements
                .iter()
                .find(|requirement| requirement.version.as_deref() == Some(predicate))
                .fixture("versioned requirement")
                .status
        };
        assert_eq!(status_for(">=1.0"), DECLARED_STATUS_SATISFIED);
        assert_eq!(
            status_for(">=2.0"),
            DECLARED_STATUS_VERSION_MISMATCH,
            "the provider's 1.0.0 does not satisfy >=2.0"
        );
        assert_eq!(
            status_for("git"),
            DECLARED_STATUS_SATISFIED,
            "a predicate that cannot be compared is not a mismatch"
        );
        let mismatch = requirements
            .iter()
            .find(|requirement| requirement.version.as_deref() == Some(">=2.0"))
            .fixture("mismatch row");
        assert_eq!(mismatch.provider_version.as_deref(), Some("1.0.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn a_version_requirement_reads_the_chosen_providers_version()
    {
        // The version check took the first library row declaring the
        // dependency id (sorted by mod id), not the provider chosen for it:
        // a disabled old copy's 1.0.0 was compared although the enabled
        // provider supplies 2.0.0 (and the reverse hid a real mismatch).
        let root = fixture_root();
        let fixture = DeclaredFixture {
            metadata_id: "app",
            format: "fabric",
            depends: &[],
            versioned_depends: &[("librarymod", ">=2.0")],
            breaks: &[],
        };
        write_mod_fixture(&root, "app", &fixture);
        write_mod(&root, "alpha", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_mod(&root, "zeta", "librarymod", ModLinks { depends: &[], breaks: &[] });
        let zeta = state_directory(&root).join("mods").join("zeta").join("mod.json");
        let mut config: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&zeta).fixture("read")).fixture("parse");
        config["package_metadata"][0]["version"] = serde_json::json!("2.0.0");
        write_json(&zeta, &config);
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "alpha", ProfileRowState::Disabled);
        write_profile_row(&root, "zeta", ProfileRowState::Enabled);

        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        let row = requirements
            .iter()
            .find(|requirement| requirement.dependency == "librarymod")
            .fixture("requirement row");
        assert_eq!(row.provider.as_deref(), Some("zeta"));
        assert_eq!(row.provider_version.as_deref(), Some("2.0.0"), "the chosen provider's version"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(row.status, DECLARED_STATUS_SATISFIED);
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn a_disabled_provider_with_the_wrong_version_is_not_enabled()
    {
        let root = fixture_root();
        let fixture = DeclaredFixture {
            metadata_id: "app",
            format: "fabric",
            depends: &[],
            versioned_depends: &[("librarymod", ">=2.0")],
            breaks: &[],
        };
        write_mod_fixture(&root, "app", &fixture);
        write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "library", ProfileRowState::Disabled);
        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        let mismatched = requirements
            .iter()
            .find(|requirement| requirement.dependency == "librarymod")
            .fixture("requirement");
        assert_eq!(mismatched.status, DECLARED_STATUS_VERSION_MISMATCH);
        assert!(!mismatched.provider_enabled);

        let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");
        assert!(report.enabled.is_empty(), "enabling would not satisfy it");
        assert_eq!(report.refused.len(), 1);
        assert_eq!(report.refused[0].dependency, "librarymod");
        let profile = load_profile_for_edit(&root, "test").fixture("read profile");
        assert!(profile
            .mods
            .iter()
            .any(|entry| entry.id == "library" && !entry.enabled));
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn provider_selection_is_deterministic_when_two_mods_declare_it()
    {
        let root = fixture_root();
        write_mod(&root, "app", "app", ModLinks { depends: &["librarymod"], breaks: &[] });
        // Create the higher id first: directory order would pick zeta, the
        // sorted rule must pick alpha both for the report and for --satisfy.
        write_mod(&root, "zeta", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_mod(&root, "alpha", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "zeta", ProfileRowState::Disabled);
        write_profile_row(&root, "alpha", ProfileRowState::Disabled);
        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        let requirement = requirements
            .iter()
            .find(|requirement| requirement.dependency == "librarymod")
            .fixture("requirement");
        assert_eq!(requirement.provider.as_deref(), Some("alpha"));
        assert_eq!(requirement.status, DECLARED_STATUS_AVAILABLE);

        let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");
        assert_eq!(report.enabled.len(), 1);
        assert_eq!(report.enabled[0].provider, "alpha");
        let profile = load_profile_for_edit(&root, "test").fixture("read profile");
        assert!(profile
            .mods
            .iter()
            .any(|entry| entry.id == "alpha" && entry.enabled));
        assert!(profile
            .mods
            .iter()
            .any(|entry| entry.id == "zeta" && !entry.enabled));
        crate::test_support::remove_fixture_tree(&root);
    }

    /// Each side of the declared conflict, by mod id.
    const SAMPLE_BREAK_CASES: [(&[&str], &[&str]); 2] =
        [(&["librarymod"], &[]), (&[], &["rivalmod"])];

    #[test]
    fn satisfy_never_enables_a_provider_into_a_declared_conflict()
    {
        // Preflight's warning says "run `deps --satisfy`", and satisfy enabled
        // the provider even though an enabled mod declares a conflict with it
        // (or it with an enabled mod): the warning became a blocker.
        for (rival_breaks, library_breaks) in SAMPLE_BREAK_CASES
        {
            let root = fixture_root();
            write_mod(&root, "app", "app", ModLinks { depends: &["librarymod"], breaks: &[] });
            write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: library_breaks });
            write_mod(&root, "rival", "rivalmod", ModLinks { depends: &[], breaks: rival_breaks });
            write_profile_row(&root, "app", ProfileRowState::Enabled);
            write_profile_row(&root, "library", ProfileRowState::Disabled);
            write_profile_row(&root, "rival", ProfileRowState::Enabled);

            let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");

            assert!(report.enabled.is_empty(), "{:?}", report.enabled);
            assert_eq!(report.conflicting.len(), 1, "{:?}", report.conflicting);
            let profile = load_profile_for_edit(&root, "test").fixture("read profile");
            assert!(
                profile
                    .mods
                    .iter()
                    .any(|entry| entry.id == "library" && !entry.enabled),
                "the provider stays off"
            );
            assert!(
                collect_declared_requirements(&root, "test")
                    .fixture("recollect")
                    .iter()
                    .all(|requirement| requirement.status != DECLARED_STATUS_CONFLICTING)
            );
            crate::test_support::remove_fixture_tree(&root);
        }
    }

    #[test]
    fn a_mandatory_forge_dependency_with_an_ordering_is_still_required()
    {
        // Forge folds `ordering = AFTER|BEFORE` into the dependency's kind, so
        // a mandatory dependency that also orders itself was read as ordering
        // only: a missing one was never reported and `deps --satisfy` never
        // enabled the mod providing it.
        let root = fixture_root();
        let config = |id: &str, format: &str, dependencies: serde_json::Value| {
            write_json(
                &state_directory(&root).join("mods").join(id).join("mod.json"),
                &serde_json::json!({
                    "version": 1,
                    "id": id,
                    "package": root.join("packages").join(id).display().to_string(),
                    "enabled": true,
                    "install_roots": [],
                    "package_metadata": [{
                        "source": "metadata",
                        "format": format,
                        "id": id,
                        "name": id,
                        "version": "1.0.0",
                        "dependencies": dependencies
                    }]
                }),
            );
        };
        config(
            "app",
            "forge",
            serde_json::json!([declared_entry("after", "absentmod"), declared_entry("before", "library")]),
        );
        config("library", "forge", serde_json::json!([]));
        // A plugin's masters order it too, but the game's own masters are no
        // mod the manager could provide: they stay ordering only.
        config("plugin", "bethesda", serde_json::json!([declared_entry("after", "Skyrim.esm")]));
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "library", ProfileRowState::Disabled);
        write_profile_row(&root, "plugin", ProfileRowState::Enabled);

        let requirements = collect_declared_requirements(&root, "test").fixture("collect");

        assert_eq!(status_of(&requirements, "absentmod"), DECLARED_STATUS_MISSING);
        assert_eq!(status_of(&requirements, "library"), DECLARED_STATUS_AVAILABLE);
        assert!(
            !requirements
                .iter()
                .any(|requirement| requirement.dependency == "Skyrim.esm"),
            "{requirements:?}"
        );
        let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");
        assert_eq!(report.enabled.len(), 1);
        assert_eq!(report.enabled[0].provider, "library");
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn satisfy_enables_the_imported_provider_once()
    {
        let root = fixture_root();
        write_mod(&root, "app", "app", ModLinks { depends: &["librarymod"], breaks: &[] });
        write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "library", ProfileRowState::Disabled);
        let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");
        assert_eq!(report.enabled.len(), 1);
        assert_eq!(report.enabled[0].provider, "library");
        assert_eq!(report.enabled[0].dependent, "app");
        assert!(report.missing.is_empty());
        let requirements = collect_declared_requirements(&root, "test").fixture("recollect");
        assert_eq!(
            status_of(&requirements, "librarymod"),
            DECLARED_STATUS_SATISFIED
        );
        // A second pass has nothing left to enable.
        let again = satisfy_declared_dependencies(&root, "test").fixture("satisfy again");
        assert!(again.enabled.is_empty());
        let profile = load_profile_for_edit(&root, "test").fixture("read profile");
        assert_eq!(
            profile
                .mods
                .iter()
                .filter(|entry| entry.id == "library")
                .count(),
            1
        );
        assert!(profile
            .mods
            .iter()
            .any(|entry| entry.id == "library" && entry.enabled));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mod_the_run_skips_declares_nothing_the_run_needs()
    {
        // A mod disabled in its own mod.json is skipped by every run, and
        // preflight reasons about what the run deploys. Its declared
        // dependencies were still checked, so a mod that never deploys
        // blocked the run with a missing or conflicting dependency.
        let root = fixture_root();
        write_mod(&root, "app", "app", ModLinks { depends: &["librarymod"], breaks: &["rivalmod"] });
        write_mod(&root, "rival", "rivalmod", ModLinks { depends: &[], breaks: &[] });
        let config = state_directory(&root).join("mods").join("app").join("mod.json");
        let mut app: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&config).fixture("read app")).fixture("parse app");
        app["enabled"] = serde_json::json!(false);
        fs::write(&config, app.to_string()).fixture("turn app off in its mod.json");
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "rival", ProfileRowState::Enabled);

        let requirements = collect_declared_requirements(&root, "test").fixture("collect");

        assert!(
            requirements.iter().all(|requirement| requirement.dependent != "app"),
            "{requirements:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }
    #[test]
    fn an_add_on_does_not_stand_in_for_the_mod_it_extends()
    {
        // A declared dependency was matched as a fragment of every mod's
        // ids and names, so `sodium` was satisfied by `sodium-extra`, an
        // add-on that declares its own id and needs Sodium itself: the
        // missing dependency went unreported and the game would not start.
        let root = fixture_root();
        write_mod(&root, "app", "app", ModLinks { depends: &["sodium"], breaks: &[] });
        write_mod(&root, "extra", "sodium-extra", ModLinks { depends: &["sodium"], breaks: &[] });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "extra", ProfileRowState::Enabled);

        let requirements = collect_declared_requirements(&root, "test").fixture("collect");

        let of_app = requirements
            .iter()
            .find(|requirement| requirement.dependent == "app" && requirement.dependency == "sodium")
            .fixture("the app's requirement");
        assert_eq!(of_app.status, DECLARED_STATUS_MISSING, "the add-on is not Sodium");

        // Sodium itself, imported under a library id of its own, provides it.
        write_mod(&root, "sodium_fabric_0_5", "sodium", ModLinks { depends: &[], breaks: &[] });
        write_profile_row(&root, "sodium_fabric_0_5", ProfileRowState::Disabled);
        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        let of_app = requirements
            .iter()
            .find(|requirement| requirement.dependent == "app" && requirement.dependency == "sodium")
            .fixture("the app's requirement");
        assert_eq!(of_app.status, DECLARED_STATUS_AVAILABLE);
        assert_eq!(of_app.provider.as_deref(), Some("sodium_fabric_0_5"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
