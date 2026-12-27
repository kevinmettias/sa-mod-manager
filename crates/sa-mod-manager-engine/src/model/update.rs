use crate::prelude::*;

/// Where a mod's release information comes from. A detected but unconfirmed
/// candidate is never queried silently; `confirmed` is the owner's decision.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModUpdateSource
{
    /// Where release information comes from.
    // typed-selection: kind
    pub kind: UpdateSourceKind,
    pub page_url: Option<String>,
    pub nexus_game: Option<String>,
    pub nexus_mod_id: Option<u64>,
    pub github_owner: Option<String>,
    pub github_repo: Option<String>,
    pub tag_pattern: Option<String>,
    pub asset_pattern: Option<String>,
    /// Literal marker before the version on a page, e.g. `Version:`.
    pub version_pattern: Option<String>,
    pub manual_latest_version: Option<String>,
    pub confirmed: bool,
    pub evidence: Option<String>,
    pub confidence: Option<f32>,
}

/// What the manager may do when a newer release exists.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModUpdatePolicy
{
    /// What the manager may do when a newer release exists.
    // typed-selection: mode
    pub mode: UpdatePolicyMode,
    pub include_dependencies: bool,
    pub allow_prerelease: bool,
}

/// A declared game-version range. `adapter` scopes it to one game; an empty
/// adapter applies to the install the mod belongs to.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GameVersionRange
{
    pub adapter: Option<String>,
    pub variants: Vec<String>,
    pub min_build: Option<u64>,
    pub max_build: Option<u64>,
    pub predicate: Option<String>,
    pub label: Option<String>,
}

/// The owner's or a heuristic's statement about which installed game versions
/// a mod supports. Heuristic entries carry `origin` and `confidence`; only an
/// explicit/confirmed entry may block a run.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModGameCompatibility
{
    pub supported: Vec<GameVersionRange>,
    pub unsupported: Vec<GameVersionRange>,
    /// Whether an incompatible installed version warns or blocks.
    // typed-selection: mode
    pub mode: crate::model::GameCompatMode,
    /// Who declared the compatibility statement.
    // typed-selection: origin
    pub origin: crate::model::GameCompatOrigin,
    pub confidence: f32,
    pub evidence: Option<String>,
    pub confirmed: bool,
}
