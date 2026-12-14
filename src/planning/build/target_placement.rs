//! The target kind a candidate installs as and the folder the game's adapter places it in.

use super::{TargetKind, Path, InstallCandidate, Component, PathBuf, normalize_path, SourceShape, GameAdapterId, discover_install_at};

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
        || candidate.target_strategy == "game root"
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
        || candidate.target_strategy.contains("modloader")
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
    game_root: &Path,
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
    return plan_adapter(game_root).unknown_folder_target(game_root, &source, shape);
}

/// A payload that contains a runtime loader/proxy DLL or a game executable is
/// a bootstrap action as a whole: copying it as ordinary mod content would
/// replace the runtime layer without approval.
pub(super) fn is_bootstrap_payload_candidate(candidate: &InstallCandidate) -> bool
{
    let loaders = crate::constants::loader_proxy_file_names();
    let executables = crate::constants::game_executable_names();
    return candidate.file_paths.iter().any(|path| {
        let name = path
            .rsplit('/')
            .next()
            .unwrap_or(path)
            .to_ascii_lowercase();
        loaders.iter().any(|known| *known == name) || executables.iter().any(|known| *known == name)
    });
}

pub(super) fn adapter_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    // Overlay recognition is the adapter's strategy: each game knows which
    // tree prefixes its install already carries.
    return plan_adapter(game_root).overlay_target(game_root, source);
}

pub(super) fn target_root_for(kind: &TargetKind, game_root: &Path, package_id: &str) -> PathBuf
{
    // Placement is the adapter's strategy: GTA IV/V loader layouts, Saints Row's
    // game-root content, and the SA ModLoader/CLEO layout live in `game.rs`.
    return plan_adapter(game_root).target_root(kind, game_root, package_id);
}

/// The adapter that owns a plan target. Detection is local and read-only; an
/// undetected root keeps the historical SA placement so existing behaviour is
/// unchanged.
pub(super) fn plan_adapter(game_root: &Path) -> GameAdapterId
{
    return discover_install_at(game_root)
        .map(|install| install.adapter)
        .unwrap_or(GameAdapterId::GtaSa);
}
