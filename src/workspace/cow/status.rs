//! Whether an environment is built and current, judged against the profile and the installed game version.

use super::{Serialize, CowManifest, Path, AppError, read_manifest, profile_manifest_hash, has_environment_hold, environment_root};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CowStatus
{
    pub(crate) profile: String,
    pub(crate) built: bool,
    /// The profile or installed game version changed since the environment was
    /// built.
    pub(crate) stale: bool,
    /// The installed game version record changed since the build (both values
    /// present and different).
    #[serde(default)]
    pub(crate) game_version_changed: bool,
    pub(crate) environment_root: String,
    /// False when any base file is hardlinked: the environment is not a
    /// guaranteed write barrier for the install.
    #[serde(default)]
    pub(crate) write_isolated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) manifest: Option<CowManifest>,
}

pub(crate) fn environment_status(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowStatus, AppError>
{
    let manifest = read_manifest(game_root, profile_name)?;
    // A manifest written before profile hashes were recorded cannot prove the
    // profile still matches, so it is stale until rebuilt once.
    let profile_stale = manifest
        .as_ref()
        .map(|manifest| match manifest.profile_hash.as_deref()
        {
            Some(expected) => profile_manifest_hash(game_root, profile_name).is_ok()
                && !super::super::integrity::is_profile_manifest_current(game_root, profile_name, expected),
            None => true,
        })
        .unwrap_or(false);
    // Skips, winners, root overrides, patches, a mod's own config and the
    // ModLoader priorities change what a run deploys without changing the
    // profile hash above.
    let inputs_changed = manifest
        .as_ref()
        .and_then(|manifest| manifest.inputs_revision.as_deref())
        .is_some_and(|expected| {
            return super::super::profile_inputs_revision(game_root, profile_name).is_ok()
                && !super::super::is_profile_inputs_revision_current(game_root, profile_name, expected);
        });
    let now_version = current_game_version(game_root);
    let game_version_changed = manifest
        .as_ref()
        .and_then(|manifest| {
            manifest
                .game_version
                .as_deref()
                .zip(now_version.as_deref())
                .map(|(built, current)| built != current)
        })
        .unwrap_or(false)
        || manifest
            .as_ref()
            .and_then(|manifest| manifest.game_generation)
            .zip(current_game_generation(game_root))
            .is_some_and(|(built, current)| built != current);
    let stale = profile_stale || inputs_changed || game_version_changed;
    let write_isolated = manifest
        .as_ref()
        .map(|manifest| manifest.write_isolated || manifest.stats.base.linked == 0)
        .unwrap_or(false);
    return Ok(CowStatus {
        profile: profile_name.to_string(),
        // A manifest without its root is an interrupted build: not built, so
        // Play builds it (the build discards the leftover manifest).
        built: manifest.is_some() && has_environment_hold(game_root, profile_name),
        stale,
        game_version_changed,
        environment_root: environment_root(game_root, profile_name)
            .display()
            .to_string(),
        write_isolated,
        manifest,
    });
}

pub(super) fn current_game_version(game_root: &Path) -> Option<String>
{
    let info = super::super::game_compat::read_game_version_info(game_root)
        .ok()
        .flatten()?;
    let mut key = format!("{}:{}:{}", info.adapter, info.variant, info.display);
    if let Some(numeric) = info.numeric_version.as_deref()
    {
        key.push_str(&format!(":v{numeric}"));
    }
    if let Some(build) = info.build_id
    {
        key.push_str(&format!(":b{build}"));
    }
    return Some(key);
}

/// Identify the installed game version for the environment manifest. Only a
/// change between two recorded values counts, matching the game-update rule
/// used for mods.
pub(super) fn current_game_generation(game_root: &Path) -> Option<u64>
{
    return super::super::game_compat::read_game_version_info(game_root)
        .ok()
        .flatten()
        .map(|info| info.generation);
}
