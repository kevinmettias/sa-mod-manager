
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
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
    include!("sections/part_21.rs");
    include!("sections/part_22.rs");
}
