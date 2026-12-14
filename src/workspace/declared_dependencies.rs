mod satisfy;
mod profile_evaluation;
mod library_index;
mod provider_matching;

pub(crate) use self::satisfy::{DeclaredSatisfyReport, satisfy_declared_dependencies};
use self::profile_evaluation::requirements_with_enabled;
use self::library_index::{
    ProviderVersion, declared_ecosystem_ids, library_configs, library_matchable, provider_version,
    provider_versions,
};
use self::provider_matching::{DependencyScope, evaluate_declared};
use crate::model::AppError;
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) const DECLARED_STATUS_SATISFIED: &str = "satisfied";
/// An imported provider exists but is not enabled in this profile.
pub(crate) const DECLARED_STATUS_AVAILABLE: &str = "available";
pub(crate) const DECLARED_STATUS_MISSING: &str = "missing";
pub(crate) const DECLARED_STATUS_CONFLICTING: &str = "conflicting";
/// The provider is enabled but declares a version the requirement rejects.
pub(crate) const DECLARED_STATUS_VERSION_MISMATCH: &str = "version-mismatch";
/// The dependency is a loader/runtime the ecosystem supplies itself.
pub(crate) const DECLARED_STATUS_PLATFORM: &str = "platform";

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

#[cfg(test)]
mod tests;
