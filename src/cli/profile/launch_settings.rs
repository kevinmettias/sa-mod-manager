//! `profile-args|variant|launcher|online`: how a profile launches the game.

use super::{AppError, default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, END_OF_OPTIONS, set_profile_launch_args, safe_name, CliArguments, game_root_from_cli_arguments, set_profile_variant, set_profile_launch_executable, OnlinePolicy, set_profile_online_policy, set_profile_online_risk_acknowledged, ProfileModActivation};

pub(in crate::cli) fn handle_profile_args_command(arguments: Vec<String>) -> Result<(), AppError>
{
    // `--game <path>` may lead, or end the command as it does every other
    // command; the profile name follows, and the remaining tokens are launch
    // arguments (so they may start with `-`). Taken as arguments, a trailing
    // `--game <path>` reached the game and left the default game's profile
    // edited. After `--` every token is the game's, `--game` included.
    let mut iter = arguments.into_iter();
    let mut game_root = default_game_root_path();
    let mut next = iter.next();
    if next.as_deref() == Some(GAME_FLAG)
    {
        let value = iter
            .next()
            .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
        game_root = PathBuf::from(value);
        next = iter.next();
    }
    let profile = next.ok_or_else(|| usage_error("missing profile name"))?;
    let mut launch_args: Vec<String> = Vec::new();
    let mut verbatim: Vec<String> = Vec::new();
    let mut after_separator = false;
    for token in iter
    {
        if after_separator
        {
            verbatim.push(token);
        }
        else if token == END_OF_OPTIONS
        {
            after_separator = true;
        }
        else
        {
            launch_args.push(token);
        }
    }
    let trailing_game = match launch_args.as_slice()
    {
        [.., flag, path] if flag.as_str() == GAME_FLAG => Some(PathBuf::from(path)),
        [.., flag] if flag.as_str() == GAME_FLAG => return Err(usage_error(GAME_FLAG_REQUIRES_PATH)),
        _ => None,
    };
    if let Some(path) = trailing_game
    {
        game_root = path;
        launch_args.pop();
        launch_args.pop();
    }
    launch_args.extend(verbatim);
    return set_profile_launch_args(&game_root, &safe_name(&profile), launch_args);
}

/// Bind a profile to a launch variant; `none` clears it back to the install
/// default. Launch order: `--variant` > profile variant > install default.
pub(in crate::cli) fn handle_profile_variant_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let variant = cursor.required("variant id (or none to clear)")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let variant = if variant.eq_ignore_ascii_case("none")
    {
        None
    }
    else
    {
        Some(variant)
    };
    return set_profile_variant(&game_root, &safe_name(&profile), variant);
}

/// Set or clear the launcher executable a profile prefers under the install
/// root (for example `PlayGTAIV.exe`).
pub(in crate::cli) fn handle_profile_launcher_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let launcher = cursor.required("launcher executable (or none to clear)")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let launcher = if launcher.eq_ignore_ascii_case("none")
    {
        None
    }
    else
    {
        Some(launcher)
    };
    return set_profile_launch_executable(&game_root, &safe_name(&profile), launcher);
}

pub(in crate::cli) fn handle_profile_online_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut arguments = arguments;
    let acknowledge = arguments.iter().any(|argument| argument == "--acknowledge");
    arguments.retain(|argument| argument != "--acknowledge");
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let policy_name = cursor.required("single-player, online or unspecified")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let policy =
        OnlinePolicy::from_name(&policy_name).ok_or_else(|| {
            usage_error("policy must be single-player, online or unspecified")
        })?;
    set_profile_online_policy(&game_root, &safe_name(&profile), policy)?;
    if acknowledge
    {
        set_profile_online_risk_acknowledged(
            &game_root,
            &safe_name(&profile),
            if policy == OnlinePolicy::Online
            {
                ProfileModActivation::Enabled
            }
            else
            {
                ProfileModActivation::Disabled
            },
        )?;
    }
    return Ok(());
}
