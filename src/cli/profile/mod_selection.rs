//! `profile-add|remove|enable|disable|order|priority|all-on|all-off`: which mods a profile holds, enables and orders.

use crate::workspace::ProfileModSelection;
use super::{log_warn, AppError, CliArguments, game_root_from_cli_arguments, safe_name, PathBuf, add_mod_to_profile_json, ProfileModActivation, set_profile_mod_order, usage_error, remove_mod_from_profile_json, set_profile_folder_priority, PinReach, set_profile_mod_activation, set_all_profile_mods};

pub(in crate::cli) fn handle_profile_add_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let config = cursor.required("mod id or config path")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    let config_path = PathBuf::from(config);
    return add_mod_to_profile_json(&game_root, &profile_name, &config_path);
}

pub(in crate::cli) fn handle_profile_enable_command(arguments: Vec<String>) -> Result<(), AppError>
{
    return set_profile_activation_from_cli_arguments(arguments, ProfileModActivation::Enabled);
}

pub(in crate::cli) fn handle_profile_disable_command(arguments: Vec<String>) -> Result<(), AppError>
{
    return set_profile_activation_from_cli_arguments(arguments, ProfileModActivation::Disabled);
}

pub(in crate::cli) fn handle_profile_order_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let mod_id = cursor.required("mod id")?;
    let order_text = cursor.required("load order")?;
    let order = parse_load_order(&order_text)?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    let safe_mod_id = safe_name(&mod_id);
    return set_profile_mod_order(&game_root, ProfileModSelection { profile_name: &profile_name, mod_id: &safe_mod_id }, order);
}

pub(in crate::cli) fn parse_load_order(value: &str) -> Result<i32, AppError>
{
    return match value.parse::<i32>()
    {
        Ok(order) => Ok(order),
        Err(_) => Err(usage_error("load order must be an integer")),
    };
}

pub(in crate::cli) fn handle_profile_remove_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let mod_id = cursor.required("mod id")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    let safe_mod_id = safe_name(&mod_id);
    return remove_mod_from_profile_json(&game_root, ProfileModSelection { profile_name: &profile_name, mod_id: &safe_mod_id });
}

pub(in crate::cli) fn handle_profile_priority_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let loader_label = crate::model::ContentCategory::viewer_label(
        crate::model::ContentViewerKind::LoaderFolders,
        "Loader",
    );
    let folder_argument = format!("{loader_label} folder");
    let folder = cursor.required(&folder_argument)?;
    let value = cursor.required("priority number or off")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let priority = if value.eq_ignore_ascii_case("off")
        || value == "clear"
    {
        None
    }
    else
    {
        Some(
            value
                .parse::<i32>()
                .map_err(|err| usage_error(&format!("priority must be a number or `off`: {err}")))?,
        )
    };
    let profile = safe_name(&profile);
    let reach = set_profile_folder_priority(&game_root, &profile, &folder, priority)?;
    match (priority, reach)
    {
        (None, _) => println!("cleared the priority of `{folder}` in profile `{profile}`"),
        (Some(value), PinReach::Applies) => println!("pinned `{folder}` to {value} in profile `{profile}`"),
        (Some(_), PinReach::NoFolder(folders)) => log_warn!(
            "profile `{profile}` has no {loader_label} folder `{folder}`; the pin is kept and applies once one of its mods provides it (its folders now: {})",
            if folders.is_empty() { "none".to_string() } else { folders.join(", ") }
        ),
    }
    return Ok(());
}

pub(in crate::cli) fn handle_profile_all_off_command(arguments: Vec<String>) -> Result<(), AppError>
{
    return set_all_profile_mods_from_cli_arguments(arguments, ProfileModActivation::Disabled);
}

pub(in crate::cli) fn handle_profile_all_on_command(arguments: Vec<String>) -> Result<(), AppError>
{
    return set_all_profile_mods_from_cli_arguments(arguments, ProfileModActivation::Enabled);
}

pub(in crate::cli) fn set_profile_activation_from_cli_arguments(
    arguments: Vec<String>,
    activation: ProfileModActivation,
) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let mod_id = cursor.required("mod id")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    let safe_mod_id = safe_name(&mod_id);
    return set_profile_mod_activation(&game_root, ProfileModSelection { profile_name: &profile_name, mod_id: &safe_mod_id }, activation);
}

pub(in crate::cli) fn set_all_profile_mods_from_cli_arguments(
    arguments: Vec<String>,
    activation: ProfileModActivation,
) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return set_all_profile_mods(&game_root, &safe_name(&profile), activation);
}
