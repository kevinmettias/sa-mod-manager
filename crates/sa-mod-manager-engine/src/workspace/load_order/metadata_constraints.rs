//! Forge/NeoForge declared `before`/`after` dependencies turned into ordering constraints.

use crate::planning::LoadOrderConstraint;
use super::{ProfileModEntry, ModConfigJson, MatchableMod, ConstraintSink, match_mods, ConstraintReport, LOAD_ORDER_STATUS_MISSING, report_for_constraint, Oriented};

/// Forge/NeoForge `ordering = BEFORE|AFTER` declarations become the same
/// ordering edges as a hand-written rule; their evidence is the metadata file.
/// One mod's metadata to turn into ordering edges.
pub(super) struct MetadataSource<'a>
{
    pub(super) entry: &'a ProfileModEntry,
    pub(super) config: &'a ModConfigJson,
    pub(super) matchable: &'a [MatchableMod],
}

pub(super) fn add_declared_metadata_constraints(
    source: MetadataSource<'_>,
    sink: ConstraintSink<'_>,
)
{
    let MetadataSource {
        entry,
        config,
        matchable,
    } = source;
    let ConstraintSink {
        constraints,
        reports,
    } = sink;
    for metadata in &config.package_metadata
    {
        for dependency in &metadata.dependencies
        {
            let Some(dependency_order) = declared_dependency_order(dependency.kind)
            else
            {
                continue;
            };
            let matched = match_mods(matchable, &dependency.id);
            let oriented =
                declared_pair(dependency_order, &dependency.id, &entry.id);
            if matched.is_empty()
            {
                reports.push(ConstraintReport {
                    id: format!("{}:{}:{}", metadata.format, entry.id, dependency.id),
                    before: oriented.before,
                    after: oriented.after,
                    source: "mod-metadata".to_string(),
                    reason: format!(
                        "{} declares {} {}",
                        metadata.format, entry.id, dependency.kind
                    ),
                    evidence: metadata.source.clone(),
                    status: LOAD_ORDER_STATUS_MISSING.to_string(),
                });
                continue;
            }
            for other in matched
            {
                let oriented =
                    declared_pair(dependency_order, &other, &entry.id);
                let constraint = LoadOrderConstraint {
                    id: format!("{}:{}:{}:{}", metadata.format, entry.id, dependency.id, other),
                    before: oriented.before,
                    after: oriented.after,
                    reason: format!(
                        "{} declares {} {} {}",
                        metadata.format, entry.id, dependency.kind, dependency.id
                    ),
                    evidence: metadata.source.clone(),
                    source: "mod-metadata".to_string(),
                };
                let report_for_constraint_value_2 = report_for_constraint(&constraint, "");
                reports.push(report_for_constraint_value_2);
                constraints.push(constraint);
            }
        }
    }
}

/// Which side of a declared `after`/`before` dependency loads first.
#[derive(Clone, Copy)]
pub(super) enum DeclaredOrder
{
    OtherFirst,
    EntryFirst,
}

/// The declared order a dependency kind names.
pub(super) fn declared_dependency_order(kind: crate::model::DeclaredDependencyKind) -> Option<DeclaredOrder>
{
    return match kind
    {
        crate::model::DeclaredDependencyKind::After => Some(DeclaredOrder::OtherFirst),
        crate::model::DeclaredDependencyKind::Before => Some(DeclaredOrder::EntryFirst),
        _ => None,
    };
}

/// The ordered pair for a declared dependency.
pub(super) fn declared_pair(order: DeclaredOrder, other: &str, entry_id: &str) -> Oriented
{
    if matches!(order, DeclaredOrder::OtherFirst)
    {
        return Oriented { before: other.to_string(), after: entry_id.to_string() };
    }
    return Oriented { before: entry_id.to_string(), after: other.to_string() };
}
