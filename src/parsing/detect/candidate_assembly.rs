//! Builds the install candidate a detector reports, and the component and top-level roots it starts from.

use super::{CandidateMetadata, InstallCandidate, TargetStrategy};

pub(super) struct DetectedInstallTarget<'a>
{
    pub(super) source_root: &'a str,
    pub(super) target: TargetStrategy,
}

pub(super) fn component_root(path: &str) -> &str
{
    let trimmed = path.trim_matches('/');
    if let Some((parent, _name)) = trimmed.rsplit_once('/')
    {
        if parent.is_empty()
        {
            return trimmed;
        }
        return parent;
    }
    return trimmed;
}

pub(super) fn install_candidate_from_detection(
    install_target: DetectedInstallTarget<'_>,
    size: u64,
    metadata: CandidateMetadata,
) -> InstallCandidate
{
    let source_root = install_target.source_root;
    let target = install_target.target;
    return InstallCandidate {
        source_root: source_root.trim_matches('/').to_string(),
        target_strategy: target.label().to_string(),
        target,
        package_component: None,
        file_count: 1,
        total_bytes: size,
        component_paths: metadata.component_paths,
        notes: metadata.notes,
        file_paths: Vec::new(),
    };
}

pub(super) fn top_install_root(path: &str) -> &str
{
    return path.split('/').find(|part| !part.is_empty()).unwrap_or(path);
}
