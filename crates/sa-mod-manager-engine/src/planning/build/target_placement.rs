//! The target kind a candidate installs as and the folder the game's adapter places it in.

use super::{TargetKind, InstallCandidate, PathBuf, normalize_path, SourceShape, PlanPlacement};

/// The typed placement destination a candidate installs as. The candidate's
/// component rule names a content route, and the game's package says which of
/// its destinations takes it; runtime-gated destinations fall back through the package's declared
/// runtime policy.
pub(super) fn target_kind(candidate: &InstallCandidate, placement: &PlanPlacement) -> TargetKind
{
    if let Some(component) = &candidate.package_component
        && let Ok(id) = crate::prelude::DestinationId::parse(component.as_str())
    {
        return placement.resolve_target_kind(TargetKind::custom(id));
    }
    if candidate.target.is_bootstrap() || is_bootstrap_payload_candidate(candidate)
    {
        return TargetKind::BOOTSTRAP;
    }
    let kind = match candidate.target.destination_id()
    {
        Some(route) => placement.kind_of_route(&route),
        None => TargetKind::DIRECT_MANAGED,
    };
    return placement.resolve_target_kind(kind);
}

/// GTA IV/V have no ModLoader, so an unrecognised top-level payload folder
/// keeps its own name under the game root (`menyooStuff/` for Menyoo). Without
/// this its contents would be flattened into the root.
pub(super) fn adapter_unknown_folder_target(
    placement: &PlanPlacement,
    source: &str,
    candidate: &InstallCandidate,
) -> Option<PathBuf>
{
    let source = normalize_path(source);
    let source_is_file = candidate
        .file_paths
        .iter()
        .any(|path| normalize_path(path).eq_ignore_ascii_case(&source));
    let shape = if source_is_file
    {
        SourceShape::File
    }
    else
    {
        SourceShape::Folder
    };
    return placement.unknown_folder_target(&source, shape);
}

/// A payload that contains a runtime loader/proxy DLL or a game executable is
/// a bootstrap action as a whole: copying it as ordinary mod content would
/// replace the runtime layer without approval.
pub(super) fn is_bootstrap_payload_candidate(candidate: &InstallCandidate) -> bool
{
    return candidate.file_paths.iter().any(|path| {
        let name = path.rsplit('/').next().unwrap_or(path);
        crate::declared_names::is_runtime_layer_name(name)
    });
}

pub(super) fn adapter_overlay_target(placement: &PlanPlacement, source: &str) -> Option<PathBuf>
{
    return placement.overlay_target(source);
}

/// A package-defined component's own destination, when the external package's
/// placement map keys one by the component id.
pub(super) fn package_component_target_root(
    placement: &PlanPlacement,
    component_id: &crate::prelude::ComponentId,
    package_id: &str,
) -> Option<PathBuf>
{
    return placement.component_target_root(component_id.as_str(), package_id);
}

pub(super) fn target_root_for(
    placement: &PlanPlacement,
    kind: &TargetKind,
    package_id: &str,
) -> PathBuf
{
    return placement.target_root(kind, package_id);
}
