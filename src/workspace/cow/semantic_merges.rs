//! The profile's semantic merges, written into the environment as a run writes them into the game.

use crate::model::CowEntryKind;
use crate::workspace::{DeployableMerge, semantic_merges_to_deploy};
use super::{log_warn, log_info, EnvironmentBuild, CowManifest, AppError, Path, BTreeMap, write_bytes_atomic, ErrorContext, fs, entry_key, CowEntry, modified_unix};

/// Replace each winning copy a plugin merged. The merged file is written
/// through a staging file, never in place through a link into the library,
/// and becomes the target's one overlay entry, so verification, the recipe
/// and a refresh all judge the merged bytes. The entry keeps the winning mod.
/// A copy that goes into an archive is merged on its way there.
pub(super) fn apply_environment_merges(
    build: &EnvironmentBuild<'_>,
    manifest: &mut CowManifest,
    overlay_paths: &mut std::collections::BTreeSet<String>,
    owed: &mut crate::planning::OwedArchiveEdits,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(build.game_root);
    for deployable in semantic_merges_to_deploy(&context, build.game_root, build.profile_name)?
    {
        let relative = deployable.relative_path()?;
        let dest = build.root.join(&relative);
        let holder = owed.deciding(&relative).map_or(&dest, |edit| return &edit.edit.payload);
        if !deployable.is_made_from(holder)
        {
            log_warn!(
                "semantic merge skipped in the environment: {} does not hold the copy from {}",
                deployable.target,
                deployable.winner
            );
            continue;
        }
        if owed.owe_generated(build.game_root, &relative, &deployable.merge.content)?
        {
            log_info!("merged {} on its way into an archive of the environment", deployable.target);
            continue;
        }
        write_bytes_atomic(&dest, &deployable.merge.content)?;
        let metadata = fs::metadata(&dest).with_context(|| format!("read metadata {}", dest.display()))?;
        let key = entry_key(&deployable.target);
        manifest.overlay.retain(|entry| entry_key(&entry.path) != key);
        manifest.overlay.push(CowEntry {
            path: deployable.target.clone(),
            kind: CowEntryKind::Overlay,
            bytes: metadata.len(),
            modified_unix: modified_unix(&metadata),
            nlink: None,
            sha256: Some(deployable.merge.sha256.clone()),
            mod_id: Some(deployable.winner),
        });
        overlay_paths.insert(key);
        log_info!("merged {} in the environment with {}", deployable.target, deployable.merge.plugins.join(", "));
    }
    return Ok(());
}

/// The merges a build would write now, by [`entry_key`]: a refresh compares the
/// environment with these instead of the winning mod's own copy.
pub(super) fn merges_by_entry_key(
    game_root: &Path,
    profile_name: &str,
) -> Result<BTreeMap<String, DeployableMerge>, AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    return Ok(semantic_merges_to_deploy(&context, game_root, profile_name)?
        .into_iter()
        .map(|deployable| return (entry_key(&deployable.target), deployable))
        .collect());
}
