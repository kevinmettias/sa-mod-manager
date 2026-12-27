use crate::prelude::*;

pub struct Report
{
    pub package: PathBuf,
    pub game_root: PathBuf,
    pub kind: PackageKind,
    pub entries: Vec<PackageEntry>,
    pub readmes: Vec<String>,
    pub readme_documents: Vec<ReadmeDocument>,
    pub readme_instructions: Vec<ReadmeInstruction>,
    pub readme_insights: Vec<ReadmeInsight>,
    pub manifest_roots: Vec<ManifestInstallRoot>,
    pub component_paths: BTreeSet<Component>,
    pub install_candidates: Vec<InstallCandidate>,
    pub option_groups: Vec<String>,
    /// Sources the readme offers conditionally (an edition-, symptom- or
    /// setup-gated copy). They are never auto-selected; a caller opts in by
    /// naming the source in `includes`.
    pub conditional_sources: Vec<String>,
    pub context_hints: BTreeSet<String>,
    pub risks: BTreeSet<String>,
    /// Files that must be applied with an external tool rather than copied
    /// (archive contents, binary patches, ...).
    pub manual_payloads: Vec<ManualPayload>,
    /// Metadata declared in well-known ecosystem formats (Fabric, Forge,
    /// NeoForge): ids, versions, dependencies and ordering.
    pub package_metadata: Vec<PackageMetadata>,
    pub shape: Option<PackageShape>,
    pub nested: Vec<NestedArchiveInfo>,
}
