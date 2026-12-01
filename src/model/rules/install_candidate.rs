use crate::prelude::*;

pub(crate) struct InstallCandidate
{
    pub(crate) source_root: String,
    pub(crate) target_strategy: String,
    pub(crate) file_count: usize,
    pub(crate) total_bytes: u64,
    pub(crate) component_paths: BTreeSet<Component>,
    pub(crate) notes: BTreeSet<String>,
    /// Files that produced this candidate. A single folder can contain files
    /// with different destinations (CLEO scripts beside CLEO text, plugins
    /// beside configs); when two candidates share a source root the planner
    /// installs their files individually instead of copying the whole folder
    /// to both targets.
    pub(crate) file_paths: Vec<String>,
}
