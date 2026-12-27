use crate::prelude::*;

/// The typed identity a candidate is grouped and ordered by: its source root
/// and placement strategy (plus the package component that selected it). It
/// intentionally excludes the report-facing `target_strategy` label.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct CandidateRootKey
{
    pub source_root: String,
    pub target: TargetStrategy,
    pub(crate) package_component: Option<ComponentId>,
}

impl CandidateRootKey
{
    pub(crate) fn for_candidate(candidate: &InstallCandidate) -> Self
    {
        return Self {
            source_root: candidate.source_root.clone(),
            target: candidate.target.clone(),
            package_component: candidate.package_component.clone(),
        };
    }

    pub(crate) fn for_source(
        source_root: String,
        target: TargetStrategy,
        package_component: Option<ComponentId>,
    ) -> Self
    {
        return Self {
            source_root,
            target,
            package_component,
        };
    }
}

pub struct InstallCandidate
{
    pub source_root: String,
    /// presentation-label: target_strategy
    /// Human-readable placement label for reports; never branch on it.
    pub(crate) target_strategy: String,
    /// Typed placement strategy execution branches on.
    pub target: TargetStrategy,
    /// The package-defined component id that matched this candidate, when
    /// `target` is `PackageComponent`; its destination may be keyed by this id
    /// in the package's placement map.
    pub(crate) package_component: Option<ComponentId>,
    pub file_count: usize,
    pub total_bytes: u64,
    pub component_paths: BTreeSet<Component>,
    pub notes: BTreeSet<String>,
    /// Files that produced this candidate. A single folder can contain files
    /// with different destinations (CLEO scripts beside CLEO text, plugins
    /// beside configs); when two candidates share a source root the planner
    /// installs their files individually instead of copying the whole folder
    /// to both targets.
    pub(crate) file_paths: Vec<String>,
}
