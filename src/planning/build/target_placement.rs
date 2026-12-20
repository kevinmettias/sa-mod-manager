//! The target kind a candidate installs as and the folder the game's adapter places it in.

use super::{TargetKind, Path, InstallCandidate, Component, PathBuf, normalize_path, SourceShape, discover_install_at, PlanPlacement};

/// A game whose resolved runtime is not ModLoader places a ModLoaderContent
/// payload as a direct game-tree copy; calling it `modloader` would claim a
/// runtime the game does not declare.
pub(super) fn honest_target_kind(kind: TargetKind, placement: &PlanPlacement) -> TargetKind
{
    if kind == TargetKind::MODLOADER && !placement.has_modloader_runtime()
    {
        return TargetKind::DIRECT_MANAGED;
    }
    return kind;
}

pub(super) fn target_kind(candidate: &InstallCandidate) -> TargetKind
{
    if let Some(component) = &candidate.package_component
        && let Ok(id) = crate::prelude::DestinationId::parse(component.as_str())
    {
        return TargetKind::custom(id);
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    return if candidate.component_paths.contains(&Component::MODLOADER)
        || candidate.target.is_game_root()
        || is_bootstrap_payload_candidate(candidate)
    {
        TargetKind::BOOTSTRAP
    }
    else if candidate.component_paths.contains(&Component::CLEO_PLUGIN)
    {
        TargetKind::CLEO_PLUGIN
    }
    else if candidate.component_paths.contains(&Component::CLEO_MODULES)
    {
        TargetKind::CLEO_MODULES
    }
    else if candidate.component_paths.contains(&Component::CLEO_SAVES)
    {
        TargetKind::CLEO_SAVES
    }
    else if candidate.component_paths.contains(&Component::CLEO_TEXT)
    {
        TargetKind::CLEO_TEXT
    }
    else if candidate.component_paths.contains(&Component::CLEO)
    {
        TargetKind::CLEO
    }
    else if candidate.component_paths.contains(&Component::SCRIPTS)
    {
        TargetKind::SCRIPTS
    }
    else if candidate.component_paths.contains(&Component::ASI)
    {
        TargetKind::ASI
    } else if candidate.component_paths.contains(&Component::MODLOADER_CONTENT)
        || candidate.target.mentions_modloader()
    {
        TargetKind::MODLOADER
    }
    else
    {
        TargetKind::DIRECT_MANAGED
    };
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
        crate::constants::is_runtime_layer_name(name)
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
