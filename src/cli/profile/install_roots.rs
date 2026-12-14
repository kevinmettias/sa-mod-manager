//! `profile-root` and `profile-root-target`: toggle and retarget a mod's install roots for a profile.

use crate::workspace::{ProfileRootEnabledState, ProfileRootSelector};
use super::{AppError, CliArguments, parse_on_off, game_root_from_cli_arguments, safe_name, set_profile_root_override, set_profile_root_target};

pub(in crate::cli) fn handle_profile_root_command(arguments: Vec<String>) -> Result<(), AppError>
{    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let mod_id = cursor.required("mod id")?;
    let source = cursor.required("install root source")?;
    let state = cursor.required("on or off")?;
    let enabled = parse_on_off(&state)?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    let mod_id = safe_name(&mod_id);
    let selector = ProfileRootSelector {
        profile_name: &profile_name,
        mod_id: &mod_id,
        source: &source,
    };
    return set_profile_root_override(&game_root, selector, ProfileRootEnabledState::from_bool(enabled));
}

pub(in crate::cli) fn handle_profile_root_target_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let mod_id = cursor.required("mod id")?;
    let source = cursor.required("install root source")?;
    let target = cursor.required("target path")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    let mod_id = safe_name(&mod_id);
    let selector = ProfileRootSelector {
        profile_name: &profile_name,
        mod_id: &mod_id,
        source: &source,
    };
    return set_profile_root_target(&game_root, selector, &target);
}
