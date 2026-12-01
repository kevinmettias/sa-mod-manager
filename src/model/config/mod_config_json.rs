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
    pub(crate) install_roots: Vec<ModInstallRootJson>,
}
