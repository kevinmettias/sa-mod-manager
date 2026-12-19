//! The target kind a candidate installs as and the folder the game's adapter places it in.

use super::{TargetKind, Path, InstallCandidate, Component, PathBuf, normalize_path, SourceShape, GameAdapterId, discover_install_at, PlanPlacement};

/// An operation whose target is not inside a `modloader/` tree is a direct
/// game-tree copy. GTA IV/V (and any adapter without ModLoader) route
/// game-tree payloads with the ModLoaderContent component; calling them
/// `modloader` would claim a runtime that does not exist.
pub(super) fn honest_target_kind(kind: TargetKind, target_root: &Path, game_root: &Path) -> TargetKind
{
    if kind != TargetKind::ModLoader
    {
        return kind;
    }
    let Ok(relative) = target_root.strip_prefix(game_root) else {
        return kind;
    };
    let first = relative
        .components()
        .next()
        .map(|component| component.as_os_str().to_string_lossy().to_ascii_lowercase());
    let under_modloader = first.map(|first| first == "modloader").unwrap_or(false);
    return if under_modloader
    {
        kind
    }
    else
    {
        TargetKind::DirectManaged
    };
}

pub(super) fn target_kind(candidate: &InstallCandidate) -> TargetKind
{
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    return if candidate.component_paths.contains(&Component::ModLoader)
        || candidate.target.is_game_root()
        || is_bootstrap_payload_candidate(candidate)
    {
        TargetKind::Bootstrap
    }
    else if candidate.component_paths.contains(&Component::CleoPlugin)
    {
        TargetKind::CleoPlugin
    }
    else if candidate.component_paths.contains(&Component::CleoModules)
    {
        TargetKind::CleoModules
    }
    else if candidate.component_paths.contains(&Component::CleoSaves)
    {
        TargetKind::CleoSaves
    }
    else if candidate.component_paths.contains(&Component::CleoText)
    {
        TargetKind::CleoText
    }
    else if candidate.component_paths.contains(&Component::Cleo)
    {
        TargetKind::Cleo
    }
    else if candidate.component_paths.contains(&Component::Scripts)
    {
        TargetKind::Scripts
    }
    else if candidate.component_paths.contains(&Component::Asi)
    {
        TargetKind::Asi
    } else if candidate.component_paths.contains(&Component::ModLoaderContent)
        || candidate.target.mentions_modloader()
    {
        TargetKind::ModLoader
    }
    else
    {
        TargetKind::DirectManaged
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
