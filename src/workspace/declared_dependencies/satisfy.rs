//! `deps --satisfy`: enables imported providers for mandatory requirements the profile leaves off, and reports what it enabled, refused or left missing.

use super::{
    DECLARED_STATUS_AVAILABLE, DECLARED_STATUS_CONFLICTING, DECLARED_STATUS_MISSING,
    DECLARED_STATUS_VERSION_MISMATCH, DeclaredRequirement, collect_declared_requirements,
    requirements_with_enabled,
};
use crate::model::{AppError, ProfileModEntry};
use crate::reporting::state_directory;
use crate::workspace::{load_profile_for_edit, write_profile_json};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Newly added profile entries are spaced 100 priorities apart.
pub(super) const LOAD_ORDER_STEP: i32 = 100;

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

pub(super) fn enable_providers(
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
    // Saturating: a load order set near the integer limit must not wrap a new
    // provider to a negative order, which would load it first.
    let mut next_order = profile
        .mods
        .iter()
        .map(|entry| entry.load_order)
        .max()
        .unwrap_or(0)
        .saturating_add(LOAD_ORDER_STEP);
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
                next_order = next_order.saturating_add(LOAD_ORDER_STEP);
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
