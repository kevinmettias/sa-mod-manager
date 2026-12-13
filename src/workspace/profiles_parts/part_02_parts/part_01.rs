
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
    copy_profile(game_root, ProfileCopyRequest { source_name: &old_safe, dest_name: new_name })?;
    let old_profile_path = profile_json_path(game_root, &old_safe);
    fs::remove_file(old_profile_path)?;
    // The copy carries the companion files; the old name keeps none.
    retire_profile_companions(game_root, &old_safe)?;
    retire_profile_environment(game_root, &old_safe);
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
    crate::workspace::trash::copy_paths_to_trash(
        game_root,
        "profiles",
        std::slice::from_ref(&path),
    )?;
    fs::remove_file(&path)?;
    retire_profile_companions(game_root, &safe)?;
    retire_profile_environment(game_root, &safe);
    if read_active_profile(game_root) == safe
    {
        set_active_profile(game_root, "default")?;
    }
    println!("deleted profile: {safe}");
    return Ok(());
}

/// Move the built environment of a profile that no longer exists under this
/// name to the trash. An environment is a full copy of the game; left behind,
/// nothing reaches it again: gc does not, and the environment views list only
/// profiles that exist. The profile change has already happened, so a failure
/// (the run lock is held while a game runs) is reported, not returned, and the
/// environment stays where it was.
fn retire_profile_environment(game_root: &Path, profile: &str)
{
    let built = super::environment_status(game_root, profile)
        .map(|status| status.built)
        .unwrap_or(false);
    if !built
    {
        return;
    }
    match super::delete_environment(game_root, profile)
    {
        Ok(_) => log_info!("moved the environment of profile `{profile}` to the trash"),
        Err(err) => log_warn!("left the environment of profile `{profile}` in place: {err}"),
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
    include!("sections/part_21.rs");
    include!("sections/part_22.rs");
    include!("sections/part_23.rs");
    include!("sections/part_24.rs");
    include!("sections/part_25.rs");
    include!("sections/part_26.rs");
    include!("sections/part_27.rs");
    include!("sections/part_28.rs");
    include!("sections/part_29.rs");
}
