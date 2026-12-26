//! Where an adoption candidate lives in the game folder, and whether adopted roots point at it directly.

use super::{AdoptCandidate, Path};

/// Where adopted roots point for the loaded package.
#[derive(Clone)]
pub(super) enum AdoptRoots
{
    Identity,
    Loader
    {
        folder: String,
        kind: String,
    },
}

impl AdoptRoots
{
    pub(super) fn is_identity(&self) -> bool
    {
        return matches!(self, AdoptRoots::Identity);
    }
}

/// Resolve adopt roots from the loaded package's adopt and placement data.
pub(super) fn adopt_roots_for(game_root: &Path) -> AdoptRoots
{
    let context = crate::game::GameContext::resolve(game_root);
    let package_adopt = if context.install.is_some()
    {
        context.compiled_adopt_spec()
    }
    else
    {
        context.adopt_spec()
    };
    let uses_loader_layout = package_adopt
        .as_ref()
        .is_some_and(|spec| return spec.style == Some(crate::model::AdoptStyle::Modloader));
    if !uses_loader_layout
    {
        return AdoptRoots::Identity;
    }
    let folder = context
        .loader_destination_folder()
        .or_else(|| return crate::planning::LoaderFolders::of_context(&context).folder().map(str::to_string))
        .unwrap_or_default();
    let kind = context
        .placement_spec()
        .and_then(|spec| return spec.loader_destination.as_ref())
        .map(|destination| return destination.as_str().to_string())
        .unwrap_or_else(|| return crate::model::TargetKind::DIRECT_MANAGED.key().to_string());
    return AdoptRoots::Loader { folder, kind };
}

/// The game-relative folder an adoption candidate lives in.
pub(super) fn live_folder(candidate: &AdoptCandidate, roots: &AdoptRoots) -> String
{
    return match roots
    {
        AdoptRoots::Identity => candidate.folder.clone(),
        AdoptRoots::Loader { folder, .. } if folder.is_empty() => candidate.folder.clone(),
        AdoptRoots::Loader { folder, .. } => format!("{folder}/{}", candidate.folder),
    };
}
