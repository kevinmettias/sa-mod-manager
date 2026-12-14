//! Creating, copying, renaming and deleting a profile, and retiring the environment of one that stops existing.

use super::{log_info, Path, AppError, ensure_state, safe_name, state_directory, ProfileJson, retire_profile_companions, write_profile_json, load_profile_for_edit, profile_json_path, copy_profile_companions, fs, read_active_profile, set_active_profile, before_game_state_write, StateWriteKind, ErrorContext};

pub(crate) fn create_profile(game_root: &Path, name: &str) -> Result<(), AppError>
{
    ensure_state(game_root)?;
    let safe = safe_name(name);
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{safe}.json"));
    if path.exists()
    {
        return Err(AppError::Usage(format!("profile already exists: {safe}")));
    }
    let profile = ProfileJson {
        name: safe.clone(),
        ..Default::default()
    };
    // Companion files left behind under this name belong to no profile.
    retire_profile_companions(game_root, &safe)?;
    write_profile_json(game_root, &profile)?;
    println!("created profile: {safe}");
    return Ok(());
}

pub(crate) fn copy_profile(game_root: &Path, request: ProfileCopyRequest<'_>) -> Result<(), AppError>
{
    let source_name = request.source_name;
    let dest_name = request.dest_name;
    let source = load_profile_for_edit(game_root, source_name)?;
    let dest_safe = safe_name(dest_name);
    if profile_json_path(game_root, &dest_safe).exists()
    {
        return Err(AppError::Usage(format!(
            "profile already exists: {dest_safe}"
        )));
    }
    let profile = ProfileJson {
        name: dest_safe.clone(),
        mods: source.mods,
        launch_args: source.launch_args,
        launch_env: source.launch_env,
        // Preserve hand-added fields and an explicit game root when copying.
        extra: source.extra,
        game_root_override: source.game_root_override,
        variant: source.variant,
        launch_executable: source.launch_executable,
        load_order_rules: source.load_order_rules,
    };
    copy_profile_companions(game_root, &safe_name(source_name), &dest_safe)?;
    write_profile_json(game_root, &profile)?;
    println!("copied profile {source_name} -> {dest_safe}");
    return Ok(());
}

pub(crate) struct ProfileCopyRequest<'a>
{
    pub(crate) source_name: &'a str,
    pub(crate) dest_name: &'a str,
}

pub(crate) struct ProfileRenameRequest<'a>
{
    pub(crate) old_name: &'a str,
    pub(crate) new_name: &'a str,
}

pub(crate) fn rename_profile(game_root: &Path, request: ProfileRenameRequest<'_>) -> Result<(), AppError>
{
    let old_name = request.old_name;
    let new_name = request.new_name;
    let old_safe = safe_name(old_name);
    if old_safe == "default"
    {
        return Err(AppError::Usage(
            "cannot rename the default profile".to_string(),
        ));
    }
    // Everything the copy would refuse is refused before the environment moves.
    load_profile_for_edit(game_root, &old_safe)?;
    let new_safe = safe_name(new_name);
    if profile_json_path(game_root, &new_safe).exists()
    {
        return Err(AppError::Usage(format!("profile already exists: {new_safe}")));
    }
    retire_profile_environment(game_root, &old_safe, "rename")?;
    copy_profile(game_root, ProfileCopyRequest { source_name: &old_safe, dest_name: new_name })?;
    let old_profile_path = profile_json_path(game_root, &old_safe);
    fs::remove_file(old_profile_path)?;
    // The copy carries the companion files; the old name keeps none.
    retire_profile_companions(game_root, &old_safe)?;
    if read_active_profile(game_root) == old_safe
    {
        set_active_profile(game_root, &safe_name(new_name))?;
    }
    println!("renamed profile {old_safe} -> {}", safe_name(new_name));
    return Ok(());
}

pub(crate) fn delete_profile(game_root: &Path, name: &str) -> Result<(), AppError>
{
    let safe = safe_name(name);
    if safe == "default"
    {
        return Err(AppError::Usage(
            "cannot delete the default profile".to_string(),
        ));
    }
    let path = profile_json_path(game_root, &safe);
    if !path.exists()
    {
        return Err(AppError::Usage(format!(
            "profile json not found: {}",
            path.display()
        )));
    }
    before_game_state_write(
        game_root,
        &format!("delete-profile:{safe}"),
        StateWriteKind::Destructive,
    )?;
    retire_profile_environment(game_root, &safe, "delete")?;
    crate::workspace::trash::copy_paths_to_trash(
        game_root,
        "profiles",
        std::slice::from_ref(&path),
    )?;
    fs::remove_file(&path)?;
    retire_profile_companions(game_root, &safe)?;
    if read_active_profile(game_root) == safe
    {
        set_active_profile(game_root, "default")?;
    }
    println!("deleted profile: {safe}");
    return Ok(());
}

/// Move the built environment of a profile that is about to stop existing
/// under this name to the trash. An environment is a full copy of the game;
/// left behind, nothing reaches it again: gc does not, and the environment
/// views list only profiles that exist. So it moves before the profile
/// changes, and when it cannot (another run holds the lock, or the game runs
/// from it and holds its files) the profile change is refused.
pub(super) fn retire_profile_environment(game_root: &Path, profile: &str, action: &str) -> Result<(), AppError>
{
    let built = super::super::environment_status(game_root, profile)
        .map(|status| status.built)
        .unwrap_or(false);
    if !built
    {
        return Ok(());
    }
    super::super::delete_environment(game_root, profile).with_context(|| {
        format!(
            "{action} profile `{profile}`: its environment could not move to the trash; close the \
             game if it runs from that environment, or wait for the other run, then retry"
        )
    })?;
    log_info!("moved the environment of profile `{profile}` to the trash");
    return Ok(());
}
