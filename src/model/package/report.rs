use crate::prelude::*;

pub(crate) struct Report
{
    pub(crate) package: PathBuf,
    pub(crate) game_root: PathBuf,
    pub(crate) kind: PackageKind,
    pub(crate) entries: Vec<PackageEntry>,
    pub(crate) readmes: Vec<String>,
    pub(crate) readme_documents: Vec<ReadmeDocument>,
    pub(crate) readme_instructions: Vec<ReadmeInstruction>,
    pub(crate) readme_insights: Vec<ReadmeInsight>,
    pub(crate) manifest_roots: Vec<ManifestInstallRoot>,
    pub(crate) component_paths: BTreeSet<Component>,
    pub(crate) install_candidates: Vec<InstallCandidate>,
    pub(crate) option_groups: Vec<String>,
    /// Sources the readme offers conditionally (an edition-, symptom- or
    /// setup-gated copy). They are never auto-selected; a caller opts in by
    /// naming the source in `includes`.
    pub(crate) conditional_sources: Vec<String>,
    pub(crate) context_hints: BTreeSet<String>,
    pub(crate) risks: BTreeSet<String>,
    /// Files that must be applied with an external tool rather than copied
    /// (archive contents, binary patches, ...).
    pub(crate) manual_payloads: Vec<ManualPayload>,
    /// Metadata declared in well-known ecosystem formats (Fabric, Forge,
    /// NeoForge): ids, versions, dependencies and ordering.
    pub(crate) package_metadata: Vec<PackageMetadata>,
    pub(crate) shape: Option<PackageShape>,
    pub(crate) nested: Vec<NestedArchiveInfo>,
}
