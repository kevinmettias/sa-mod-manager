//! Where an adoption candidate lives in the game folder, and whether adopted roots point at it directly.

use super::{AdoptCandidate, Path};

/// Whether an adapter points adopted roots at the live folders themselves.
#[derive(Clone, Copy)]
pub(super) enum AdoptRoots
{
    Identity,
    ModLoader,
}

impl AdoptRoots
{
    pub(super) fn is_identity(self) -> bool
    {
        return matches!(self, AdoptRoots::Identity);
    }
}

/// The game-relative folder an adoption candidate lives in. Identity adapters
/// list game-relative folders (`plugins`, `Mods/<name>`); SA lists the names of
/// folders under `modloader/`.
pub(super) fn live_folder(candidate: &AdoptCandidate, roots: AdoptRoots) -> String
{
    let identity = roots.is_identity();
    if identity
    {
        return candidate.folder.clone();
    }
    return format!("modloader/{}", candidate.folder);
}

/// Adopted roots keep pointing at the live folder. On the identity adapters
/// that is the folder itself (`plugins/`, `scripts/`, `mods/`, `lml/`,
/// `Mods/<name>`), not a ModLoader sandbox that does not exist there.
pub(super) fn has_adapter_identity_roots(game_root: &Path) -> bool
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
    if let Some(spec) = package_adopt
    {
        return spec.style != "modloader";
    }
    return context
        .adapter()
        .is_some_and(|adapter| adapter.has_adopt_identity_roots());
}
