use crate::model::{
    AppError, DeclaredDependency, ModConfigJson, PackageMetadata, ProfileJson, ProfileModEntry,
};
use crate::parsing::{ecosystem_platform_dependencies, read_mod_config_json};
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
    /// `requires` or `conflicts`.
    pub(crate) kind: String,
    pub(crate) mandatory: bool,
    /// Package-relative metadata file the declaration came from.
    pub(crate) evidence: String,
    /// Enabled provider mod id, or an imported-but-disabled provider id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) provider: Option<String>,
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
    let profile = load_profile_for_edit(game_root, profile_name)?;
    let enabled: BTreeSet<String> = profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .map(|entry| entry.id.clone())
        .collect();
    let library = library_configs(game_root);
    let matchable = library_matchable(&profile, &library);
    let scope = DependencyScope {
        matchable: &matchable,
        enabled: &enabled,
    };
    let mut requirements = Vec::new();
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Some(config) = library.iter().find(|config| config.id == entry.id) else {
            continue;
        };
        requirements.extend(declared_for_mod(&entry.id, config, &scope));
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
    let enabled = enable_providers(game_root, profile_name, &by_provider)?;
    return Ok(DeclaredSatisfyReport {
        profile: profile_name.to_string(),
        enabled,
        missing,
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
        + 100; // literal: allow the spacing other profile writers use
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
                next_order += 100; // literal: allow the spacing other profile writers use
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
    return configs;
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
            matchable.push(matchable_for(&entry.id, None));
        }
    }
    return matchable;
}

/// The profile's provider candidates and enabled ids, shared by every
/// declaration evaluated for one profile.
struct DependencyScope<'a>
{
    matchable: &'a [MatchableMod],
    enabled: &'a BTreeSet<String>,
}

/// Where a declared dependency was found: the providing mod if any, whether it
/// is enabled, and the resulting status.
struct DeclaredMatch
{
    provider: Option<String>,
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
    let candidates: Vec<String> = match_mods(scope.matchable, &dependency.id)
        .into_iter()
        .filter(|id| id != dependent)
        .collect();
    let enabled_provider = candidates
        .iter()
        .find(|id| scope.enabled.contains(*id))
        .cloned();
    return match dependency.kind.as_str()
    {
        "requires" =>
        {
            let matched = if let Some(provider) = enabled_provider
            {
                DeclaredMatch {
                    provider: Some(provider),
                    provider_enabled: true,
                    status: DECLARED_STATUS_SATISFIED,
                }
            }
            else if let Some(provider) = candidates.first().cloned()
            {
                DeclaredMatch {
                    provider: Some(provider),
                    provider_enabled: false,
                    status: DECLARED_STATUS_AVAILABLE,
                }
            }
            else if is_platform_dependency(metadata, &dependency.id)
            {
                DeclaredMatch {
                    provider: None,
                    provider_enabled: false,
                    status: DECLARED_STATUS_PLATFORM,
                }
            }
            else
            {
                DeclaredMatch {
                    provider: None,
                    provider_enabled: false,
                    status: DECLARED_STATUS_MISSING,
                }
            };
            Some(requirement_row(dependent, metadata, dependency, matched))
        }
        // A declared conflict only matters when the conflicting provider is
        // enabled; otherwise there is nothing to report.
        "conflicts" =>
        {
            let matched = DeclaredMatch {
                provider: Some(enabled_provider?),
                provider_enabled: true,
                status: DECLARED_STATUS_CONFLICTING,
            };
            Some(requirement_row(dependent, metadata, dependency, matched))
        }
        _ => None,
    }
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
        provider_enabled: matched.provider_enabled,
        status: matched.status.to_string(),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn write_json(path: &Path, value: &serde_json::Value)
    {
        fs::create_dir_all(path.parent().expect("parent")).expect("create dirs");
        fs::write(
            path,
            serde_json::to_string_pretty(value).expect("serialize fixture"),
        )
        .expect("write fixture");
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
            fs::remove_dir_all(&root).expect("clear fixture");
        }
        fs::create_dir_all(&root).expect("create fixture");
        return root;
    }

    fn declared(kind: &str, id: &str) -> serde_json::Value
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
        breaks: &'a [&'a str],
    }

    /// One mod config with Fabric metadata declaring `depends`/`breaks`.
    fn write_mod(root: &Path, id: &str, metadata_id: &str, depends: &[&str], breaks: &[&str])
    {
        let fixture = DeclaredFixture {
            metadata_id,
            format: "fabric",
            depends,
            breaks,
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
                .map(|dependency| declared("requires", dependency)),
        );
        dependencies.extend(
            fixture
                .breaks
                .iter()
                .map(|dependency| declared("conflicts", dependency)),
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

    fn write_profile_row(root: &Path, id: &str, enabled: bool)
    {
        let path = state_directory(root).join("profiles").join("test.json");
        let mut profile: serde_json::Value = if path.exists()
        {
            serde_json::from_str(&fs::read_to_string(&path).expect("read profile"))
                .expect("parse profile")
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
        let mods = profile["mods"].as_array_mut().expect("mods array");
        mods.push(serde_json::json!({
            "id": id,
            "enabled": enabled,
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
            .expect("requirement is listed")
            .status;
    }

    #[test]
    fn declared_requirements_are_classified()
    {
        let root = fixture_root();
        // The app names its dependency by ecosystem id, not by library id.
        write_mod(
            &root,
            "app",
            "app",
            &["librarymod", "fabricloader", "absentmod"],
            &["rivalmod"],
        );
        write_mod(&root, "library", "librarymod", &[], &[]);
        write_mod(&root, "rival", "rivalmod", &[], &[]);
        write_profile_row(&root, "app", true);
        write_profile_row(&root, "library", false);
        write_profile_row(&root, "rival", true);
        let requirements = collect_declared_requirements(&root, "test").expect("collect");
        assert_eq!(
            status_of(&requirements, "librarymod"),
            DECLARED_STATUS_AVAILABLE
        );
        let library = requirements
            .iter()
            .find(|requirement| requirement.dependency == "librarymod")
            .expect("library requirement");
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
        fs::remove_dir_all(&root).expect("remove fixture");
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
            breaks: &[],
        };
        write_mod_fixture(&root, "app", &fixture);
        write_profile_row(&root, "app", true);
        let requirements = collect_declared_requirements(&root, "test").expect("collect");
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
    fn satisfy_enables_the_imported_provider_once()
    {
        let root = fixture_root();
        write_mod(&root, "app", "app", &["librarymod"], &[]);
        write_mod(&root, "library", "librarymod", &[], &[]);
        write_profile_row(&root, "app", true);
        write_profile_row(&root, "library", false);
        let report = satisfy_declared_dependencies(&root, "test").expect("satisfy");
        assert_eq!(report.enabled.len(), 1);
        assert_eq!(report.enabled[0].provider, "library");
        assert_eq!(report.enabled[0].dependent, "app");
        assert!(report.missing.is_empty());
        let requirements = collect_declared_requirements(&root, "test").expect("recollect");
        assert_eq!(
            status_of(&requirements, "librarymod"),
            DECLARED_STATUS_SATISFIED
        );
        // A second pass has nothing left to enable.
        let again = satisfy_declared_dependencies(&root, "test").expect("satisfy again");
        assert!(again.enabled.is_empty());
        let profile = load_profile_for_edit(&root, "test").expect("read profile");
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
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
