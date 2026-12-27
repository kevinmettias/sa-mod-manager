//! `profile-save-policy`: the save policy a profile runs with.

use super::{AppError, CliArguments, SavePolicyOverrides, default_game_root_path, usage_error, SaveBackupMode, PathBuf, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, safe_name, Toggle, Path, set_profile_save_policy};

pub(in crate::cli) fn handle_profile_save_policy_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let mut overrides = SavePolicyOverrides::default();
    let mut clear = false;
    let mut game_root = default_game_root_path();
    let mut rest = cursor.remaining().into_iter();
    while let Some(argument) = rest.next()
    {
        match argument.as_str()
        {
            "--mode" => {
                let value = rest
                    .next()
                    .ok_or_else(|| usage_error("--mode requires off|snapshot|prompt"))?;
                overrides.mode = Some(
                    SaveBackupMode::from_name(&value)
                        .ok_or_else(|| usage_error("--mode requires off|snapshot|prompt"))?,
                );
            }
            "--save-root" => {
                let value = rest
                    .next()
                    .ok_or_else(|| usage_error("--save-root requires a path"))?;
                overrides.save_root = Some(PathBuf::from(value));
            }
            "--backup-dir" => {
                let value = rest
                    .next()
                    .ok_or_else(|| usage_error("--backup-dir requires a path"))?;
                overrides.backup_dir = Some(PathBuf::from(value));
            }
            "--retention" => {
                let value = rest
                    .next()
                    .ok_or_else(|| usage_error("--retention requires a count"))?;
                overrides.retention = Some(
                    value
                        .parse::<usize>()
                        .map_err(|err| usage_error(&format!("--retention requires a positive integer: {err}")))?,
                );
            }
            "--clear" => clear = true,
            GAME_FLAG => {
                let value = rest
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
        }
    }
    return persist_profile_save_policy(
        &game_root,
        &safe_name(&profile),
        &overrides,
        Toggle::from_enabled(clear),
    );
}

pub(in crate::cli) fn persist_profile_save_policy(
    game_root: &Path,
    profile: &str,
    overrides: &SavePolicyOverrides,
    clear: Toggle,
) -> Result<(), AppError>
{
    let clear = clear.is_enabled();
    let policy = if clear {
        SavePolicyOverrides::default()
    } else {
        overrides.clone()
    };
    set_profile_save_policy(game_root, profile, &policy)?;
    println!(
        "profile {profile} save policy {}",
        if clear { "cleared" } else { "saved" }
    );
    return Ok(());
}
