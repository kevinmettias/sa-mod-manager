//! What a profile deploys for one config target: its providers, the winner, the overlay a mix reads, their source files and the patched text a run writes.

use crate::planning::{
    IndexedMod, apply_line_patches, locate_source_for_target, read_preset_document,
};
use crate::prelude::{AppError, read_profile_json, state_directory};
use crate::workspace::compose::profile_content_index;
use std::collections::BTreeMap;
use std::path::Path;

/// A config target the profile deploys: its providers in load order and the
/// one whose file a run writes once the profile's winner rules apply, judged
/// exactly as the conflict report and the run judge it.
pub(super) struct DeployedTarget
{
    pub(super) providers: Vec<String>,
    pub(super) base_mod: String,
}

pub(super) fn deployed_target(
    game_root: &Path,
    profile: &str,
    mods: &[IndexedMod],
    target: &str,
) -> Result<DeployedTarget, AppError>
{
    let index = profile_content_index(game_root, profile, mods)?;
    let Some(entry) = index
        .entries
        .iter()
        .find(|entry| entry.target.eq_ignore_ascii_case(target))
    else
    {
        return Err(AppError::Usage(format!(
            "no content target `{target}` in profile {profile}"
        )));
    };
    let Some(base_mod) = entry.deployed_winner().map(str::to_string) else
    {
        return Err(AppError::Usage(format!(
            "the profile's winner rules disagree about `{target}`, so a run copies no \
             provider's file; settle its winner first"
        )));
    };
    return Ok(DeployedTarget {
        providers: entry.providers.clone(),
        base_mod,
    });
}

/// Resolve the losing provider a mix or diff reads from: a named one, or the
/// nearest loser in load order. The winner is refused as an overlay because it
/// is already the file a run deploys.
pub(super) fn resolve_overlay_provider(
    deployed: &DeployedTarget,
    target: &str,
    overlay_mod: Option<&str>,
) -> Result<String, AppError>
{
    let providers = &deployed.providers;
    let base_mod = &deployed.base_mod;
    let resolved = match overlay_mod
    {
        Some(wanted) =>
        {
            let Some(found) = providers
                .iter()
                .find(|id| id.eq_ignore_ascii_case(wanted))
                .cloned()
            else
            {
                return Err(AppError::Usage(format!(
                    "`{wanted}` does not provide `{target}` (providers: {})",
                    providers.join(", ")
                )));
            };
            found
        }
        None =>
        {
            let Some(found) = providers
                .iter()
                .rev()
                .find(|id| !id.eq_ignore_ascii_case(base_mod))
                .cloned()
            else
            {
                return Err(AppError::Usage(format!(
                    "`{target}` has only one provider; name another with --from"
                )));
            };
            found
        }
    };
    if base_mod.eq_ignore_ascii_case(&resolved)
    {
        return Err(AppError::Usage(format!(
            "`{resolved}` is the winner for `{target}`; name a losing provider as the overlay"
        )));
    }
    return Ok(resolved);
}

/// The text a run deploys for `target`: the winner's file with the profile's
/// patches for it applied, as a run applies them. A mix or diff compares the
/// overlay against this, not the file as shipped, so a setting the profile
/// already patched is judged by the value the run writes.
pub(super) fn deployed_text(
    game_root: &Path,
    profile: &str,
    target: &str,
    base_source: &Path,
) -> Result<String, AppError>
{
    use crate::workspace::profile_patch::profile_patch_operations;
    let shipped = read_preset_document(base_source)?.text;
    let profile_json = read_profile_json(
        &state_directory(game_root)
            .join("profiles")
            .join(format!("{profile}.json")),
    )?;
    let operations = profile_patch_operations(&profile_json.extra, target)?;
    return Ok(apply_line_patches(&shipped, &operations).text);
}

pub(super) fn source_for(
    by_id: &BTreeMap<String, &IndexedMod>,
    mod_id: &str,
    target: &str,
) -> Result<std::path::PathBuf, AppError>
{
    let Some(indexed) = by_id.get(&mod_id.to_ascii_lowercase()) else {
        return Err(AppError::Usage(format!("mod `{mod_id}` is not enabled")));
    };
    let Some(source) = locate_source_for_target(indexed, target) else {
        return Err(AppError::Usage(format!(
            "`{mod_id}` no longer provides a source file for `{target}`"
        )));
    };
    return Ok(source);
}
