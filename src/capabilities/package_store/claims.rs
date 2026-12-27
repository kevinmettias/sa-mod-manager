//! What only one loaded package may claim, and whose claim stands when two packages make it.
//!
//! A package somebody adds must not take away one that came with the program. So the claim of the
//! better-known source stands, bundled before installed before configured, and the other package is
//! refused with what its author can do about it. Between packages of the same source there is
//! nothing to choose by, so both are refused.

use super::plugin_scope::belongs_to_a_game;
use super::{
    LoadedPackage, PackageOutcome, PackageRecord, PackageSourceKind, component_rule_patterns,
    content_categories, reject_unmet_dependencies, same_plugin, shape_rule_patterns,
};
use crate::prelude::*;

/// One thing that two packages both claim.
pub(super) struct Clash
{
    /// Names the thing and both packages.
    pub(super) reason: String,
    /// What the package that gives way can do, other than replace the package that keeps its claim.
    pub(super) instead: &'static str,
}

/// How well known a package is; the lower one keeps its claim.
///
/// A package with the id of a bundled one stands in for it, and keeps the claims it takes over from
/// packages added beside it. For anything new it claims, the packages that came with the program
/// still go first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Standing
{
    stands_in_for: u8,
    own: u8,
}

struct Claimant<'a>
{
    id: &'a str,
    source: PackageSourceKind,
    standing: Standing,
    package: &'a LoadedPackage,
}

/// Refuse the packages that claim what another one already has.
///
/// Best standing first, so a package that is refused itself does not keep another one out.
pub(super) fn settle(records: &mut BTreeMap<String, PackageRecord>)
{
    let standings: BTreeSet<Standing> = records.values().map(standing_of).collect();
    for standing in standings
    {
        let behind = claims_behind_a_better_one(&claimants(records), standing);
        refuse(records, behind);
        let equal = claims_of_equals(&claimants(records), standing);
        refuse(records, equal);
    }
}

fn standing_of(record: &PackageRecord) -> Standing
{
    let own = rank(record.source);
    let stands_in_for = record
        .shadows
        .iter()
        .map(|shadow| return rank(shadow.source))
        .fold(own, u8::min);
    return Standing { stands_in_for, own };
}

fn rank(source: PackageSourceKind) -> u8
{
    return match source
    {
        PackageSourceKind::Bundled => 0,
        PackageSourceKind::Installed => 1,
        PackageSourceKind::Configured => 2,
    };
}

fn source_label(source: PackageSourceKind) -> &'static str
{
    return match source
    {
        PackageSourceKind::Bundled => "bundled",
        PackageSourceKind::Installed => "installed",
        PackageSourceKind::Configured => "configured",
    };
}

fn claimants(records: &BTreeMap<String, PackageRecord>) -> Vec<Claimant<'_>>
{
    return records
        .iter()
        .filter_map(|(id, record)| {
            let PackageOutcome::Loaded(package) = &record.outcome else
            {
                return None;
            };
            return Some(Claimant {
                id,
                source: record.source,
                standing: standing_of(record),
                package,
            });
        })
        .collect();
}

fn claims_behind_a_better_one(
    claimants: &[Claimant<'_>],
    standing: Standing,
) -> BTreeMap<String, Vec<String>>
{
    let mut reasons: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for later in claimants.iter().filter(|claimant| return claimant.standing == standing)
    {
        for first in claimants.iter().filter(|claimant| return claimant.standing < standing)
        {
            for clash in clashes_between(first, later)
            {
                let reason = format!(
                    "{}; the {} package `{}` keeps it: give the package the id `{}` to replace that one, or {}",
                    clash.reason,
                    source_label(first.source),
                    first.id,
                    first.id,
                    clash.instead
                );
                add_reason(&mut reasons, later.id, reason);
            }
        }
    }
    return reasons;
}

fn claims_of_equals(
    claimants: &[Claimant<'_>],
    standing: Standing,
) -> BTreeMap<String, Vec<String>>
{
    let equals: Vec<&Claimant<'_>> =
        claimants.iter().filter(|claimant| return claimant.standing == standing).collect();
    let mut reasons: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (index, left) in equals.iter().enumerate()
    {
        for right in equals.iter().skip(index.saturating_add(1))
        {
            for clash in clashes_between(left, right)
            {
                add_reason(&mut reasons, left.id, clash.reason.clone());
                add_reason(&mut reasons, right.id, clash.reason);
            }
        }
    }
    return reasons;
}

fn add_reason(reasons: &mut BTreeMap<String, Vec<String>>, id: &str, reason: String)
{
    let known = reasons.entry(id.to_string()).or_default();
    if !known.contains(&reason)
    {
        known.push(reason);
    }
}

fn refuse(records: &mut BTreeMap<String, PackageRecord>, reasons: BTreeMap<String, Vec<String>>)
{
    if reasons.is_empty()
    {
        return;
    }
    for (id, reasons) in reasons
    {
        if let Some(record) = records.get_mut(&id)
        {
            record.outcome = PackageOutcome::Rejected { reason: reasons.join("; ") };
        }
    }
    // What built on a refused package cannot work, and must not keep another one out.
    while reject_unmet_dependencies(records)
    {}
}

/// Everything two packages both claim. Each package answers for what it declares itself: what it
/// takes over from a dependency is the claim of that dependency.
fn clashes_between(left: &Claimant<'_>, right: &Claimant<'_>) -> Vec<Clash>
{
    if left.package.game == right.package.game
    {
        // Two packages for one game share about everything else as well; one reason says enough.
        return vec![Clash {
            reason: format!(
                "game `{}` is claimed by more than one loaded package (`{}` and `{}`)",
                left.package.game, left.id, right.id
            ),
            instead: "depend on it and set an `adapter` of its own to extend it",
        }];
    }
    let mut clashes = Vec::new();
    compatibility_rule_clashes(left, right, &mut clashes);
    component_clashes(left, right, &mut clashes);
    dependency_clashes(left, right, &mut clashes);
    clashes.extend(content_categories::shared_clashes(
        (left.id, left.package),
        (right.id, right.package),
    ));
    shape_clashes(left, right, &mut clashes);
    plugin_clashes(left, right, &mut clashes);
    return clashes;
}

fn compatibility_rule_clashes(
    left: &Claimant<'_>,
    right: &Claimant<'_>,
    clashes: &mut Vec<Clash>,
)
{
    let (Some(left_spec), Some(right_spec)) =
        (&left.package.compatibility, &right.package.compatibility)
    else
    {
        return;
    };
    for left_rule in &left_spec.compatibility_rules
    {
        for right_rule in &right_spec.compatibility_rules
        {
            if left_rule.id == right_rule.id && left_rule != right_rule
            {
                clashes.push(Clash {
                    reason: format!(
                        "compatibility rule `{}` is claimed by more than one loaded package (`{}` and `{}`) with different definitions",
                        left_rule.id, left.id, right.id
                    ),
                    instead: "give the rule another id",
                });
            }
        }
    }
}

fn component_clashes(left: &Claimant<'_>, right: &Claimant<'_>, clashes: &mut Vec<Clash>)
{
    let (Some(left_spec), Some(right_spec)) =
        (left.package.shared_components(), right.package.shared_components())
    else
    {
        return;
    };
    for left_rule in &left_spec.rules
    {
        for right_rule in right_spec.rules.iter().filter(|rule| return *rule != left_rule)
        {
            if left_rule.id == right_rule.id
            {
                clashes.push(Clash {
                    reason: format!(
                        "component `{}` is claimed by more than one loaded package (`{}` and `{}`) with different definitions",
                        left_rule.id, left.id, right.id
                    ),
                    instead: "give the component another id",
                });
                continue;
            }
            if let Some(role) = &left_rule.role
                && left_rule.role == right_rule.role
            {
                clashes.push(Clash {
                    reason: format!(
                        "component role `{role}` is claimed by more than one loaded package (`{}` and `{}`)",
                        left.id, right.id
                    ),
                    instead: "give the component another role or none",
                });
                continue;
            }
            let right_patterns = component_rule_patterns(right_rule);
            if let Some((descriptor, value)) = component_rule_patterns(left_rule)
                .into_iter()
                .find(|pattern| return right_patterns.contains(pattern))
            {
                clashes.push(Clash {
                    reason: format!(
                        "component {descriptor} `{value}` is claimed by both `{}` and `{}` (loaded packages `{}` and `{}`)",
                        left_rule.id, right_rule.id, left.id, right.id
                    ),
                    instead: "leave the pattern out",
                });
            }
        }
    }
}

fn dependency_clashes(left: &Claimant<'_>, right: &Claimant<'_>, clashes: &mut Vec<Clash>)
{
    let (Some(left_spec), Some(right_spec)) =
        (&left.package.dependencies, &right.package.dependencies)
    else
    {
        return;
    };
    for left_dependency in &left_spec.dependencies
    {
        for right_dependency in &right_spec.dependencies
        {
            if left_dependency.id == right_dependency.id && left_dependency != right_dependency
            {
                clashes.push(Clash {
                    reason: format!(
                        "dependency `{}` is claimed by more than one loaded package (`{}` and `{}`) with different definitions",
                        left_dependency.id, left.id, right.id
                    ),
                    instead: "give the dependency another id",
                });
            }
        }
    }
}

fn shape_clashes(left: &Claimant<'_>, right: &Claimant<'_>, clashes: &mut Vec<Clash>)
{
    let (Some(left_spec), Some(right_spec)) = (&left.package.shapes, &right.package.shapes) else
    {
        return;
    };
    // The shapes of a game are tried for its own mods alone, and before the shared ones.
    let both_shared = !belongs_to_a_game(left.package) && !belongs_to_a_game(right.package);
    for left_rule in &left_spec.rules
    {
        for right_rule in &right_spec.rules
        {
            let right_patterns = shape_rule_patterns(right_rule);
            for (descriptor, value) in shape_rule_patterns(left_rule)
            {
                if both_shared && right_patterns.contains(&(descriptor, value.clone()))
                {
                    clashes.push(Clash {
                        reason: format!(
                            "shape {descriptor} `{value}` is claimed by both `{}` and `{}` (loaded packages `{}` and `{}`)",
                            left_rule.id, right_rule.id, left.id, right.id
                        ),
                        instead: "leave the pattern out",
                    });
                }
            }
            if left_rule.id == right_rule.id
            {
                clashes.push(Clash {
                    reason: format!(
                        "shape `{}` is claimed by more than one loaded package (`{}` and `{}`)",
                        left_rule.id, left.id, right.id
                    ),
                    instead: "give the shape another id",
                });
            }
            if left_rule.kind == PackageShapeRuleKind::Fallback
                && right_rule.kind == PackageShapeRuleKind::Fallback
            {
                clashes.push(Clash {
                    reason: format!(
                        "fallback shape is declared by more than one loaded package (`{}` and `{}`)",
                        left.id, right.id
                    ),
                    instead: "leave the fallback shape out",
                });
            }
        }
    }
}

fn plugin_clashes(left: &Claimant<'_>, right: &Claimant<'_>, clashes: &mut Vec<Clash>)
{
    let (Some(left_spec), Some(right_spec)) = (&left.package.plugins, &right.package.plugins) else
    {
        return;
    };
    for left_plugin in &left_spec.plugins
    {
        for right_plugin in &right_spec.plugins
        {
            if left_plugin.id == right_plugin.id && !same_plugin(left_plugin, right_plugin)
            {
                clashes.push(Clash {
                    reason: format!(
                        "plugin `{}` is claimed by more than one loaded package (`{}` and `{}`) with different implementations",
                        left_plugin.id, left.id, right.id
                    ),
                    instead: "give the plugin another id",
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
