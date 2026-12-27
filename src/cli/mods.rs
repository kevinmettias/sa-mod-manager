//! The `mod` verb: list, info, display, metadata, compatibility, versions, rollback and package repair.

use crate::prelude::{acquire_run_lock, AppError, apply_readme_compat_heuristic, backfill_display_metadata, DisplayRefreshOptions, effective_display, environment_status, evaluate_mod_game_compat, fs, GameVersionRange, human_bytes, human_datetime, ImportedMod, inspect_imported_mod, LibraryRetention, list_imported_mods, list_mod_versions, ModDisplayOverride, ModGameCompatibility, tool_package_target_label, option_tree_lines, Path, PathBuf, plan_mod_removal, read_active_profile, read_display_meta, read_mod_config_json, read_mod_meta, read_profile_json, rebuild_environment, refresh_display_metadata, refresh_game_version, remove_mod, repair_mod_config_package, restore_mod_version, safe_name, set_mod_display_override, set_mod_game_compatibility, set_mod_release_version, state_directory};
use super::{default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, print_json_report};

mod repair_package;
mod listing;
mod info;
mod display;
mod refresh_metadata;
mod compatibility;
mod versions;
mod rollback;

pub(super) use self::repair_package::handle_mod_repair_package_command;
pub(super) use self::listing::handle_mod_list_command;
pub(super) use self::info::handle_mod_info_command;
pub(super) use self::display::handle_mod_display_command;
pub(super) use self::refresh_metadata::handle_mod_refresh_metadata_command;
pub(super) use self::compatibility::handle_mod_compat_command;
pub(super) use self::versions::handle_mod_versions_command;
pub(super) use self::versions::handle_mod_version_command;
pub(super) use self::rollback::handle_mod_rollback_command;

pub(super) fn handle_mod_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("mod needs a subcommand; try `mod list`"))?;
    match subcommand.as_str()
    {
        "list" => return handle_mod_list_command(iter.collect()),
        "info" => return handle_mod_info_command(iter.collect()),
        "version" => return handle_mod_version_command(iter.collect()),
        "versions" => return handle_mod_versions_command(iter.collect()),
        "rollback" => return handle_mod_rollback_command(iter.collect()),
        "compat" => return handle_mod_compat_command(iter.collect()),
        "repair-package" => return handle_mod_repair_package_command(iter.collect()),
        "display" => return handle_mod_display_command(iter.collect()),
        "refresh-metadata" => return handle_mod_refresh_metadata_command(iter.collect()),
        "remove" => {}
        other => {
            return Err(usage_error(&format!(
                "unknown mod subcommand `{other}`; expected list, info, or remove"
            )));
        }
    }
    let mut id: Option<String> = None;
    let mut yes = false;
    let mut dry_run = false;
    let mut keep_library = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--yes" => yes = true,
            "--dry-run" => dry_run = true,
            "--keep-library" => keep_library = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("mod remove takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod remove needs a mod id"))?;
    let plan = plan_mod_removal(&game_root, &id)?;
    println!("mod: {}", plan.id);
    if let Some(path) = &plan.config_dir
    {
        println!("  config : {}", path.display());
    }
    if let Some(path) = &plan.library_dir
    {
        println!(
            "  library: {}{}",
            path.display(),
            if keep_library { " (kept)" } else { "" }
        );
    }
    if !plan.profiles.is_empty()
    {
        println!("  profiles: {}", plan.profiles.join(", "));
    }
    println!("  bytes  : {}", human_bytes(plan.bytes));
    if let Some(files) = &plan.bootstrap_files
    {
        println!(
            "  bootstrap: {} file(s) installed in the game folder; `bootstrap-uninstall {}` must remove them first",
            files.len(),
            plan.id
        );
    }
    if !plan.unreadable_profiles.is_empty()
    {
        println!(
            "  warning: profile(s) {} could not be read; once repaired, remove `{}` from them if they list it",
            plan.unreadable_profiles.join(", "),
            plan.id
        );
    }
    if dry_run
    {
        println!("dry run: nothing removed");
        return Ok(());
    }
    if !yes
    {
        return Err(usage_error(
            "mod remove is destructive; re-run with --yes (or --dry-run to preview)",
        ));
    }
    let _run_lock = acquire_run_lock(&game_root)?;
    let removal = remove_mod(
        &game_root,
        &id,
        if keep_library
        {
            LibraryRetention::Keep
        }
        else
        {
            LibraryRetention::Discard
        },
    )?;
    println!("removed mod: {}", removal.id);
    return Ok(());
}
