use crate::prelude::*;

/// Where a mod's release information comes from. A detected but unconfirmed
/// candidate is never queried silently; `confirmed` is the owner's decision.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ModUpdateSource
{
    /// Where release information comes from.
    // typed-selection: kind
    pub(crate) kind: UpdateSourceKind,
    pub(crate) page_url: Option<String>,
    pub(crate) nexus_game: Option<String>,
    pub(crate) nexus_mod_id: Option<u64>,
    pub(crate) github_owner: Option<String>,
    pub(crate) github_repo: Option<String>,
    pub(crate) tag_pattern: Option<String>,
    pub(crate) asset_pattern: Option<String>,
    /// Literal marker before the version on a page, e.g. `Version:`.
    pub(crate) version_pattern: Option<String>,
    pub(crate) manual_latest_version: Option<String>,
    pub(crate) confirmed: bool,
    pub(crate) evidence: Option<String>,
    pub(crate) confidence: Option<f32>,
}

/// What the manager may do when a newer release exists.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ModUpdatePolicy
{
    /// What the manager may do when a newer release exists.
    // typed-selection: mode
    pub(crate) mode: UpdatePolicyMode,
    pub(crate) include_dependencies: bool,
    pub(crate) allow_prerelease: bool,
}

/// A declared game-version range. `adapter` scopes it to one game; an empty
/// adapter applies to the install the mod belongs to.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct GameVersionRange
{
    pub(crate) adapter: Option<String>,
    pub(crate) variants: Vec<String>,
    pub(crate) min_build: Option<u64>,
    pub(crate) max_build: Option<u64>,
    pub(crate) predicate: Option<String>,
    pub(crate) label: Option<String>,
}

/// The owner's or a heuristic's statement about which installed game versions
/// a mod supports. Heuristic entries carry `origin` and `confidence`; only an
/// explicit/confirmed entry may block a run.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ModGameCompatibility
{
    pub(crate) supported: Vec<GameVersionRange>,
    pub(crate) unsupported: Vec<GameVersionRange>,
    /// Whether an incompatible installed version warns or blocks.
    // typed-selection: mode
    pub(crate) mode: crate::model::GameCompatMode,
    /// Who declared the compatibility statement.
    // typed-selection: origin
    pub(crate) origin: crate::model::GameCompatOrigin,
    pub(crate) confidence: f32,
    pub(crate) evidence: Option<String>,
    pub(crate) confirmed: bool,
}
