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
    /// guaranteed write barrier for the install. Mod files the package's
    /// strategy hardlinks to the library count the same.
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
                .map(|(built, current)| version_identity(built) != version_identity(current))
        })
        .unwrap_or(false)
        || manifest
            .as_ref()
            .and_then(|manifest| manifest.game_generation)
            .zip(current_game_generation(game_root))
            .is_some_and(|(built, current)| built != current);
    let strategy_changed = manifest
        .as_ref()
        .is_some_and(|manifest| return is_deployment_strategy_changed(game_root, manifest));
    let stale = profile_stale || inputs_changed || game_version_changed || strategy_changed;
    let write_isolated = manifest
        .as_ref()
        .map(|manifest| manifest.write_isolated || manifest.is_free_of_links())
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

/// Whether a build would place the mod files by another strategy than the one
/// that filled this environment. One that cannot be resolved now is a change:
/// a rebuild then says what is wrong with it.
pub(super) fn is_deployment_strategy_changed(game_root: &Path, manifest: &CowManifest) -> bool
{
    return crate::planning::DeploymentExecution::for_game(game_root)
        .map_or(true, |deployment| return deployment.identity() != manifest.deployment_strategy);
}

/// What in a recorded game version names the game itself: the adapter, the
/// variant, and the trailing numeric version (`v…`) and Steam build (`b…`).
/// The display name between them is the adapter package's wording, which can
/// change (and can hold `:` itself) while the installed game does not; a key
/// compared whole made such a rewording mark every environment of the game
/// stale, and a launch rebuilt it: a whole copy of the game.
pub(super) fn version_identity(key: &str) -> String
{
    let parts: Vec<&str> = key.split(':').collect();
    let is_tagged = |part: &str, tag: char| {
        return part
            .strip_prefix(tag)
            .and_then(|rest| rest.chars().next())
            .is_some_and(|first| first.is_ascii_digit());
    };
    let mut tail: Vec<&str> = Vec::new();
    let mut remaining: &[&str] = &parts;
    while let Some((last, before)) = remaining.split_last()
    {
        // The adapter and variant always lead; never take them as a tag.
        if before.len() < 2 || !(is_tagged(last, 'b') || is_tagged(last, 'v'))
        {
            break;
        }
        tail.insert(0, last);
        remaining = before;
    }
    let head: Vec<&str> = parts.iter().take(2).copied().collect();
    return head.into_iter().chain(tail).collect::<Vec<_>>().join(":");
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
