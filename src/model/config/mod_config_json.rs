use crate::prelude::*;

#[derive(Clone, Default)]
pub(crate) struct ModConfigJson
{
    pub(crate) id: String,
    /// Human-facing name written at import; used for matching rule tokens that
    /// were authored against folder names rather than ids.
    pub(crate) name: Option<String>,
    pub(crate) package: PathBuf,
    pub(crate) source_root: Option<PathBuf>,
    pub(crate) enabled: bool,
    // typed-selection: shape
    pub(crate) shape: Option<crate::model::PackageShape>,
    // typed-selection: review
    pub(crate) review: Option<crate::model::ReviewState>,
    pub(crate) requires: Vec<String>,
    pub(crate) conflicts: Vec<String>,
    /// Mod ids (or id fragments) this mod must load after. Hand-authored or
    /// written by a rule; the generic load-order solver consumes it.
    pub(crate) priority_above: Vec<String>,
    /// Files requiring an external tool (archive content, binary patches).
    pub(crate) manual_payloads: Vec<ManualPayload>,
    /// Dependency/ordering metadata declared by the package itself.
    pub(crate) package_metadata: Vec<PackageMetadata>,
    /// Detected option groups (quality tiers, variants, distributions) a user
    /// may include; hand-added options are preserved on re-import.
    pub(crate) available_options: Vec<String>,
    /// Option sources the stored plan was built with; a later analysis uses
    /// them as its default selection when the caller passes no .
    pub(crate) included_options: Vec<String>,
    /// Analysis notes, risks and readme insights recorded at import.
    pub(crate) notes: Vec<String>,
    /// Load-order constraints the package's readme states ("load after X"),
    /// kept as data so the generic solver can consume the author's evidence.
    pub(crate) readme_order: Vec<ReadmeOrderEntry>,
    /// Incompatibilities the package's own readme declares, kept as data so
    /// preflight can warn when a named mod is enabled next to this one.
    pub(crate) readme_conflicts: Vec<ReadmeConflictEntry>,
    pub(crate) install_roots: Vec<ModInstallRootJson>,
    /// The mod's own release version (not the schema `version`).
    pub(crate) release_version: Option<String>,
    /// How `release_version` compares.
    // typed-selection: version_scheme
    pub(crate) version_scheme: Option<crate::model::VersionScheme>,
    /// Where the manager checks for a newer release.
    pub(crate) update_source: Option<ModUpdateSource>,
    /// Whether updates are automatic, notified, pinned or manual.
    pub(crate) update_policy: Option<ModUpdatePolicy>,
    /// Which installed game versions this mod supports.
    pub(crate) game_compatibility: Option<ModGameCompatibility>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ReadmeOrderEntry
{
    /// Whether this mod loads after or before the named target.
    // typed-selection: kind
    pub(crate) kind: crate::model::ReadmeOrderKind,
    pub(crate) target: String,
    pub(crate) evidence: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ReadmeConflictEntry
{
    /// The author's line as written (e.g. `-Latest FusionFix version …`).
    pub(crate) text: String,
    /// File and line the statement came from.
    pub(crate) evidence: String,
}
