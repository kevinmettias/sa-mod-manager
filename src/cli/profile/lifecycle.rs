//! `profiles`, `profile-new|use|copy|rename|delete|show|json`: list, create, select, copy, rename, remove and show profiles.

use crate::workspace::ProfileCopyRequest;
use super::{log_warn, AppError, CliArguments, optional_game_root_from_cli_arguments, create_profile, game_root_from_cli_arguments, safe_name, show_profile_json, set_active_profile, copy_profile, rename_profile, delete_profile, optional_game_root_from_raw_arguments, list_profiles, safe_profile_name};

pub(in crate::cli) fn handle_profile_json_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let name = cursor.required("profile name")?;
    let game_root = optional_game_root_from_cli_arguments(cursor)?;
    // A skeleton for a new profile; an existing profile is refused, never
    // overwritten with an empty one.
    return create_profile(&game_root, &name);
}

pub(in crate::cli) fn handle_profile_show_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    return show_profile_json(&game_root, &profile_name);
}

pub(in crate::cli) fn handle_profile_use_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let name = cursor.required("profile name")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return set_active_profile(&game_root, &safe_name(&name));
}

pub(in crate::cli) fn handle_profile_copy_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let source = cursor.required("source profile name")?;
    let dest = cursor.required("destination profile name")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return copy_profile(&game_root, ProfileCopyRequest { source_name: &safe_name(&source), dest_name: &safe_profile_name_warned(&dest) });
}

pub(in crate::cli) fn handle_profile_rename_command(arguments: Vec<String>) -> Result<(), AppError>
{
    use crate::workspace::ProfileRenameRequest;
    let mut cursor = CliArguments::new(arguments);
    let old_name = cursor.required("current profile name")?;
    let new_name = cursor.required("new profile name")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return rename_profile(&game_root, ProfileRenameRequest { old_name: &safe_name(&old_name), new_name: &safe_profile_name_warned(&new_name) });
}

pub(in crate::cli) fn handle_profile_delete_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let name = cursor.required("profile name")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return delete_profile(&game_root, &safe_name(&name));
}

pub(in crate::cli) fn handle_profiles_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let game_root = optional_game_root_from_raw_arguments(arguments)?;
    return list_profiles(&game_root);
}

pub(in crate::cli) fn handle_profile_new_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let name = cursor.required("profile name")?;
    let game_root = optional_game_root_from_cli_arguments(cursor)?;
    return create_profile(&game_root, &safe_profile_name_warned(&name));
}

/// Normalize a name and warn (to stderr/log) if it had to be rewritten, so a CLI
/// user is told when e.g. `My Profile!` becomes `my_profile`.
pub(in crate::cli) fn safe_profile_name_warned(input: &str) -> String
{
    let result = safe_profile_name(input);
    let safe = result.name;
    let note = result.note;
    if let Some(note) = note
    {
        log_warn!("{note}");
    }
    return safe;
}
