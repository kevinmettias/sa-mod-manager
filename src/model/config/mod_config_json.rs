use crate::prelude::*;

#[derive(Clone)]
pub(crate) struct ModConfigJson
{
    pub(crate) id: String,
    /// Human-facing name written at import; used for matching rule tokens that
    /// were authored against folder names rather than ids.
    pub(crate) name: Option<String>,
    pub(crate) package: PathBuf,
    pub(crate) source_root: Option<PathBuf>,
    pub(crate) enabled: bool,
    pub(crate) shape: Option<String>,
    pub(crate) review: Option<String>,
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
    /// Analysis notes, risks and readme insights recorded at import.
    pub(crate) notes: Vec<String>,
    /// Load-order constraints the package's readme states ("load after X"),
    /// kept as data so the generic solver can consume the author's evidence.
    pub(crate) readme_order: Vec<ReadmeOrderEntry>,
    pub(crate) install_roots: Vec<ModInstallRootJson>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ReadmeOrderEntry
{
    /// `after` for "load after"/"priority after".
    pub(crate) kind: String,
    pub(crate) target: String,
    pub(crate) evidence: String,
}
