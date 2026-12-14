//! Enabling, disabling and retargeting a mod's install roots within a profile.

use super::{log_warn, Path, AppError, normalize_path, path_from_package_root, ProfileRootOverride, load_profile_for_edit, write_profile_json, read_mod_config_json};

pub(crate) fn set_profile_root_override(
    game_root: &Path,
    selector: ProfileRootSelector<'_>,
    state: ProfileRootEnabledState,
) -> Result<(), AppError>
{
    update_profile_root_override(game_root, &selector, |over| {
        over.enabled = Some(state.as_bool());
    })?;
    println!(
        "set root `{}` of `{}` to {} in profile `{}`",
        selector.source,
        selector.mod_id,
        if state.as_bool() { "enabled" } else { "disabled" },
        selector.profile_name
    );
    return Ok(());
}

/// A root target as a run deploys it, normalized; refused when the run would
/// refuse it. Checked with the run's own rule, as a patch target is: a target
/// the run would refuse must not be saved to fail every later run. The game
/// folder itself (`.`) is a target.
pub(crate) fn deployable_root_target(game_root: &Path, target: &str) -> Result<String, AppError>
{
    let target = normalize_path(target);
    let relative = path_from_package_root(&target).map_err(|err| {
        AppError::Usage(format!(
            "root target `{target}` cannot be deployed; name a folder inside the game folder that Windows can create: {err}"
        ))
    })?;
    // The manager's own state folder is inside the game folder, but every run
    // blocks a copy there, so such a root would deploy nothing.
    if crate::reporting::is_in_state_directory(&game_root.join(&relative), game_root)
    {
        return Err(AppError::Usage(format!(
            "root target `{target}` is inside the manager's own state folder, which a run never writes; name a folder of the game"
        )));
    }
    return Ok(target);
}

pub(crate) fn set_profile_root_target(
    game_root: &Path,
    selector: ProfileRootSelector<'_>,
    target: &str,
) -> Result<(), AppError>
{
    let target = deployable_root_target(game_root, target)?;
    update_profile_root_override(game_root, &selector, |over| {
        over.target = Some(target.clone());
    })?;
    println!(
        "set root `{}` of `{}` to target `{target}` in profile `{}`",
        selector.source, selector.mod_id, selector.profile_name
    );
    return Ok(());
}

pub(crate) struct ProfileRootSelector<'a>
{
    pub(crate) profile_name: &'a str,
    pub(crate) mod_id: &'a str,
    pub(crate) source: &'a str,
}

#[derive(Clone, Copy)]
pub(crate) enum ProfileRootEnabledState
{
    Enabled,
    Disabled,
}

impl ProfileRootEnabledState
{
    pub(crate) fn from_bool(enabled: bool) -> Self
    {
        return if enabled
        {
            Self::Enabled
        }
        else
        {
            Self::Disabled
        };
    }

    pub(super) fn as_bool(self) -> bool
    {
        return matches!(self, Self::Enabled);
    }
}

pub(super) fn update_profile_root_override(
    game_root: &Path,
    selector: &ProfileRootSelector<'_>,
    update: impl FnOnce(&mut ProfileRootOverride),
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, selector.profile_name)?;
    let Some(entry) = profile
        .mods
        .iter_mut()
        .find(|entry| entry.id == selector.mod_id)
    else {
        return Err(AppError::Usage(format!(
            "mod `{}` is not in profile `{}`",
            selector.mod_id, selector.profile_name
        )));
    };
    let key = resolve_root_override_key(&entry.config, selector)?;
    update(entry.root_overrides.entry(key).or_default());
    return write_profile_json(game_root, &profile);
}

/// The key a root override is stored under. A run and every other consumer
/// look overrides up by the root's exact `source` as mod.json stores it
/// (forward slashes, packaged case), so a source typed as `cleo` or
/// `Data\Maps` is resolved to the configured root it names; a source no root
/// has is refused instead of being stored where nothing will read it. When
/// the mod config cannot be read the source is stored with normalized
/// separators.
pub(super) fn resolve_root_override_key(
    config_path: &Path,
    selector: &ProfileRootSelector<'_>,
) -> Result<String, AppError>
{
    let typed = normalize_path(selector.source);
    let Ok(config) = read_mod_config_json(config_path) else {
        log_warn!(
            "mod config {} is unreadable; storing root override `{typed}` unchecked",
            config_path.display()
        );
        return Ok(typed);
    };
    if let Some(root) = config
        .install_roots
        .iter()
        .find(|root| root.source == selector.source)
    {
        return Ok(root.source.clone());
    }
    if let Some(root) = config
        .install_roots
        .iter()
        .find(|root| normalize_path(&root.source).eq_ignore_ascii_case(&typed))
    {
        return Ok(root.source.clone());
    }
    let known: Vec<&str> = config
        .install_roots
        .iter()
        .map(|root| root.source.as_str())
        .collect();
    return Err(AppError::Usage(format!(
        "mod `{}` has no install root `{}`; its roots are: {}",
        selector.mod_id,
        selector.source,
        known.join(", ")
    )));
}
