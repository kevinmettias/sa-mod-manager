//! Matches one declared dependency to a providing mod and classifies it as satisfied, available, missing, conflicting, version-mismatched or platform.

use super::{
    DECLARED_STATUS_AVAILABLE, DECLARED_STATUS_CONFLICTING, DECLARED_STATUS_MISSING,
    DECLARED_STATUS_PLATFORM, DECLARED_STATUS_SATISFIED, DECLARED_STATUS_VERSION_MISMATCH,
    DeclaredRequirement, ProviderVersion, provider_version,
};
use crate::model::{DeclaredDependency, PackageMetadata};
use crate::parsing::{
    ecosystem_platform_dependencies, has_requirement_declaration, version_satisfies,
};
use crate::workspace::{MatchableMod, match_mods};
use std::collections::{BTreeMap, BTreeSet};

/// Whether the metadata document's own ecosystem supplies this id. The
/// platform set comes from the format the document was parsed as, so a Forge
/// requirement on `fabricloader` is a real missing dependency.
pub(super) fn is_platform_dependency(metadata: &PackageMetadata, id: &str) -> bool
{
    let id = id.trim();
    return ecosystem_platform_dependencies(metadata.format)
        .iter()
        .any(|platform| platform.eq_ignore_ascii_case(id));
}

/// The profile's provider candidates and enabled ids, shared by every
/// declaration evaluated for one profile.
pub(super) struct DependencyScope<'a>
{
    pub(super) matchable: &'a [MatchableMod],
    pub(super) enabled: &'a BTreeSet<String>,
    pub(super) versions: &'a [ProviderVersion],
    /// Library mod id -> the ecosystem ids its metadata declares (lowercase).
    pub(super) declared: &'a BTreeMap<String, BTreeSet<String>>,
}

/// Where a declared dependency was found: the providing mod if any, whether it
/// is enabled, its declared version when known, and the resulting status.
pub(super) struct DeclaredMatch
{
    pub(super) provider: Option<String>,
    pub(super) provider_version: Option<String>,
    pub(super) provider_enabled: bool,
    pub(super) status: &'static str,
}

pub(super) fn evaluate_declared(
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
    let kind = if has_requirement_declaration(metadata.format, dependency)
    {
        crate::model::DeclaredDependencyKind::Requires
    }
    else
    {
        dependency.kind
    };
    return match kind
    {
        crate::model::DeclaredDependencyKind::Requires =>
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
        crate::model::DeclaredDependencyKind::Conflicts =>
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
pub(super) fn apply_version_constraint(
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
    let known = provider_version(scope.versions, metadata.format, &dependency.id, &provider);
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

pub(super) fn requirement_row(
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
        kind: dependency.kind.id().to_string(),
        mandatory: dependency.mandatory,
        evidence: metadata.source.clone(),
        provider: matched.provider,
        provider_version: matched.provider_version,
        provider_enabled: matched.provider_enabled,
        status: matched.status.to_string(),
    };
}
