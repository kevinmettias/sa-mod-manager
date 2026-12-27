//! Which packages can load: missing, cyclic or conflicting dependencies and declarations are
//! refused with a reason.

use super::{
    LoadedPackage, PackageOutcome, PackageRecord, PackageSet, PackageVersion,
    dependency_ids, may_several_plugins_declare, missing_custom_strategy,
    parse_dependency, runtime_generations, runtime_identity, strategy_owners,
};
use crate::prelude::*;

pub(super) fn merge_scalar_policy_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    if resolved.deployment.is_none()
    {
        resolved.deployment = dependencies
            .iter()
            .find_map(|dependency| dependency.deployment.clone());
    }
    if resolved.conflicts.is_none()
    {
        resolved.conflicts = dependencies
            .iter()
            .find_map(|dependency| dependency.conflicts.clone());
    }
    if resolved.load_order.is_none()
    {
        resolved.load_order = dependencies
            .iter()
            .find_map(|dependency| dependency.load_order.clone());
    }
}

/// Reject the packages with unmet dependencies. Packages left in a cycle (or
/// depending on one) are rejected rather than loaded half-resolved.
pub(super) fn resolve_dependencies(records: &mut BTreeMap<String, PackageRecord>)
{
    while reject_unmet_dependencies(records) {}
    // Anything still loaded whose dependencies cannot all be emitted is in a
    // dependency cycle; reject those packages too.
    loop
    {
        let mut remaining: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (id, record) in records.iter()
        {
            let PackageOutcome::Loaded(package) = &record.outcome else
            {
                continue;
            };
            remaining.insert(id.clone(), dependency_ids(&package.depends));
        }
        let ordered = topological_ids(&remaining);
        if ordered.len() == remaining.len()
        {
            return;
        }
        let cycle_ids: Vec<String> = remaining
            .keys()
            .filter(|id| !ordered.contains(id))
            .cloned()
            .collect();
        for id in &cycle_ids
        {
            if let Some(record) = records.get_mut(id)
            {
                record.outcome = PackageOutcome::Rejected {
                    reason: format!(
                        "package dependency cycle among: {}",
                        cycle_ids.join(", ")
                    ),
                };
            }
        }
    }
}

/// Validate package-contributed strategies after dependencies resolve: every
/// declared strategy names a resolved plugin that declares the concern's
/// operation, and every custom strategy id a policy selects is declared for
/// that concern by the package or one of its dependencies. Unknown custom ids
/// are rejected here rather than reported without effect.
///
/// This judges each package by itself; [`super::claims`] settles what packages claim from each
/// other.
pub(super) fn resolve_strategy_declarations(records: &mut BTreeMap<String, PackageRecord>)
{
    let resolved_set = PackageSet {
        records: std::sync::Arc::new(records.values().cloned().collect()),
        host_values: std::sync::Arc::default(),
    };
    let mut rejections: Vec<(String, String)> = Vec::new();
    for (id, record) in records.iter()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        let Some(resolved) = resolved_set.resolved(id) else
        {
            continue;
        };
        let mut reasons: Vec<String> =
            strategy_owners::inherited_strategy_clashes(records, package);
        if let Some(saves) = &resolved.saves
        {
            let mut variant_owners: BTreeSet<String> = BTreeSet::new();
            for (variant, _) in &saves.variant_documents_folders
            {
                if !variant_owners.insert(variant.to_ascii_lowercase())
                {
                    reasons.push(format!(
                        "saves variant `{variant}` is declared more than once"
                    ));
                }
            }
        }
        if let Some(readme) = &resolved.readme
        {
            let mut name_owners: BTreeMap<&str, &str> = BTreeMap::new();
            for step in &readme.runtime_steps
            {
                for name in &step.names
                {
                    if let Some(other) = name_owners.insert(name.as_str(), step.label.as_str())
                    {
                        reasons.push(format!(
                            "readme runtime step name `{name}` is declared by both `{other}` and `{}`",
                            step.label
                        ));
                    }
                }
            }
            let mut hint_targets: BTreeSet<&str> = BTreeSet::new();
            for hint in &readme.source_hints
            {
                if !hint_targets.insert(hint.target.as_str())
                {
                    reasons.push(format!(
                        "readme source_hint target `{}` is declared more than once",
                        hint.target
                    ));
                }
            }
            let mut layout_ids: BTreeSet<&str> = BTreeSet::new();
            for layout in &readme.layouts
            {
                if !layout_ids.insert(layout.id.as_str())
                {
                    reasons.push(format!(
                        "readme layout id `{}` is declared more than once",
                        layout.id
                    ));
                }
            }
        }
        if let Some(codecs) = &resolved.codecs
        {
            reasons.extend(codecs.overlaps());
        }
        if let Some(plugins) = &resolved.plugins
        {
            let mut owners: BTreeMap<&str, &str> = BTreeMap::new();
            for plugin in &plugins.plugins
            {
                for operation in plugin.operations.iter().filter(|name| return !may_several_plugins_declare(name))
                {
                    if let Some(other) = owners.insert(operation.as_str(), plugin.id.as_str())
                    {
                        reasons.push(format!(
                            "plugin operation `{operation}` is declared by both `{other}` and `{}`",
                            plugin.id
                        ));
                    }
                }
            }
        }
        if let Some(infrastructure) = &resolved.infrastructure
        {
            let mut runtime_owners: BTreeMap<String, &str> = BTreeMap::new();
            for runtime in &infrastructure.runtimes
            {
                for claim in runtime_identity::claims_of(&runtime.kind, &runtime.capabilities)
                {
                    if let Some(other) = runtime_owners.insert(claim.clone(), runtime.name.as_str())
                    {
                        reasons.push(format!(
                            "runtime {claim} is declared by both `{other}` and `{}`",
                            runtime.name
                        ));
                    }
                }
            }
            reasons.extend(runtime_generations::undeclared_destinations(&resolved));
        }
        if let Some(compatibility) = &resolved.compatibility
        {
            let mut families: BTreeSet<&str> = BTreeSet::new();
            let mut extension_owners: BTreeMap<&str, &str> = BTreeMap::new();
            for family in &compatibility.content.asset_families
            {
                if !families.insert(family.family.as_str())
                {
                    reasons.push(format!(
                        "asset family `{}` is declared more than once",
                        family.family
                    ));
                }
                for extension in &family.extensions
                {
                    if let Some(other) = extension_owners.insert(extension.as_str(), family.family.as_str())
                    {
                        reasons.push(format!(
                            "asset family extension `{extension}` is declared by both `{other}` and `{}`",
                            family.family
                        ));
                    }
                }
            }
        }
        if let Some(spec) = &package.strategies
        {
            for strategy in &spec.strategies
            {
                let plugin = resolved
                    .plugins
                    .as_ref()
                    .and_then(|plugins| {
                        plugins
                            .plugins
                            .iter()
                            .find(|plugin| plugin.id == strategy.plugin)
                    });
                let Some(plugin) = plugin else
                {
                    reasons.push(format!(
                        "strategy `{}` for concern `{}` references plugin `{}`, which is not declared",
                        strategy.id, strategy.concern, strategy.plugin
                    ));
                    continue;
                };
                let operation = strategy.concern.operation();
                if !plugin.operations.iter().any(|item| item == operation)
                {
                    reasons.push(format!(
                        "strategy `{}` for concern `{}` requires plugin `{}` operation `{operation}`",
                        strategy.id, strategy.concern, strategy.plugin
                    ));
                }
            }
        }
        if let Some(deployment) = &resolved.deployment
        {
            if let crate::strategies::DeploymentStrategy::Custom(strategy_id) = &deployment.strategy
                && let Some(reason) = missing_custom_strategy(
                    &resolved,
                    StrategyConcern::Deployment,
                    "deployment",
                    strategy_id,
                )
            {
                reasons.push(reason);
            }
        }
        if let Some(launch) = &resolved.launch
            && let Some(crate::strategies::LaunchStrategy::Custom(strategy_id)) = &launch.strategy
            && let Some(reason) = missing_custom_strategy(
                &resolved,
                StrategyConcern::Launch,
                "launch",
                strategy_id,
            )
        {
            reasons.push(reason);
        }
        if let Some(conflicts) = &resolved.conflicts
            && let crate::strategies::ConflictStrategy::Custom(strategy_id) = &conflicts.strategy
            && let Some(reason) = missing_custom_strategy(
                &resolved,
                StrategyConcern::Conflicts,
                "conflicts",
                strategy_id,
            )
        {
            reasons.push(reason);
        }
        if let Some(load_order) = &resolved.load_order
            && let crate::strategies::LoadOrderStrategy::Custom(strategy_id) = &load_order.strategy
            && let Some(reason) = missing_custom_strategy(
                &resolved,
                StrategyConcern::LoadOrder,
                "load-order",
                strategy_id,
            )
        {
            reasons.push(reason);
        }
        if let Some(placement) = &resolved.placement
            && let Some(crate::strategies::PlacementStrategy::Custom(strategy_id)) = &placement.strategy
            && let Some(reason) = missing_custom_strategy(
                &resolved,
                StrategyConcern::Placement,
                "placement",
                strategy_id,
            )
        {
            reasons.push(reason);
        }
        if let Some(saves) = &resolved.saves
            && let Some(crate::strategies::SaveStrategy::Custom(strategy_id)) = &saves.strategy
            && let Some(reason) = missing_custom_strategy(
                &resolved,
                StrategyConcern::Saves,
                "saves",
                strategy_id,
            )
        {
            reasons.push(reason);
        }
        if let Some(bootstrap) = &resolved.bootstrap
            && let Some(crate::strategies::BootstrapStrategy::Custom(strategy_id)) = &bootstrap.strategy
            && let Some(reason) = missing_custom_strategy(
                &resolved,
                StrategyConcern::Bootstrap,
                "bootstrap",
                strategy_id,
            )
        {
            reasons.push(reason);
        }
        if !reasons.is_empty()
        {
            rejections.push((id.clone(), reasons.join("; ")));
        }
    }
    for (id, reason) in rejections
    {
        if let Some(record) = records.get_mut(&id)
        {
            record.outcome = PackageOutcome::Rejected { reason };
        }
    }
}

fn topological_ids(graph: &BTreeMap<String, Vec<String>>) -> Vec<String>
{
    let mut ordered: Vec<String> = Vec::new();
    let mut emitted: BTreeSet<String> = BTreeSet::new();
    while ordered.len() < graph.len()
    {
        let mut progressed = false;
        for (id, dependencies) in graph
        {
            if emitted.contains(id)
            {
                continue;
            }
            let ready = dependencies
                .iter()
                .all(|dependency| !graph.contains_key(dependency) || emitted.contains(dependency));
            if ready
            {
                ordered.push(id.clone());
                emitted.insert(id.clone());
                progressed = true;
            }
        }
        if !progressed
        {
            break;
        }
    }
    return ordered;
}

/// Reject every loaded package with a `depends` entry that is not met: the
/// dependency must be loaded and its version must satisfy each requirement.
/// Returns whether a package was rejected, which can leave another one unmet.
pub(super) fn reject_unmet_dependencies(records: &mut BTreeMap<String, PackageRecord>) -> bool
{
    let mut rejections: Vec<(String, String)> = Vec::new();
    for (id, record) in records.iter()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        for text in &package.depends
        {
            let dependency = match parse_dependency(text)
            {
                Ok(dependency) => dependency,
                Err(reason) =>
                {
                    rejections.push((id.clone(), reason));
                    continue;
                }
            };
            let Some(target) = records.get(&dependency.id) else
            {
                rejections.push((
                    id.clone(),
                    format!("depends on `{}`, which is not present", dependency.id),
                ));
                continue;
            };
            let PackageOutcome::Loaded(target_package) = &target.outcome else
            {
                rejections.push((
                    id.clone(),
                    format!("depends on `{}`, which did not load", dependency.id),
                ));
                continue;
            };
            if let Some((op, required, version_text)) = dependency.requirement
            {
                let actual = match PackageVersion::parse(&target_package.version)
                {
                    Ok(actual) => actual,
                    Err(reason) =>
                    {
                        rejections.push((
                            id.clone(),
                            format!("dependency `{}` has an invalid version: {reason}", dependency.id),
                        ));
                        continue;
                    }
                };
                if !op.accepts(actual, required)
                {
                    rejections.push((
                        id.clone(),
                        format!(
                            "depends on `{}` {} {}, but loaded version is `{}`",
                            dependency.id,
                            op.label(),
                            version_text,
                            target_package.version
                        ),
                    ));
                }
            }
        }
    }
    let has_rejections = !rejections.is_empty();
    for (id, reason) in rejections
    {
        if let Some(record) = records.get_mut(&id)
        {
            let reason = match &record.outcome
            {
                PackageOutcome::Rejected { reason: earlier } => format!("{earlier}; {reason}"),
                _ => reason,
            };
            record.outcome = PackageOutcome::Rejected { reason };
        }
    }
    return has_rejections;
}
