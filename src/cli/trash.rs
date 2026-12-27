//! `trash`: list, restore and empty the manager trash.

use crate::prelude::{acquire_run_lock, AppError, empty_trash, ForceMode, human_bytes, human_datetime, list_trash, Path, PathBuf, restore_trash};
use super::{OutputMode, usage_error, Confirmation, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH};

/// List the manager trash batches, as JSON or a human list.
pub(super) fn print_trash_list(game_root: &Path, json: OutputMode) -> Result<(), AppError>
{
    let batches = list_trash(game_root)?;
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&batches)
            .map_err(|err| AppError::Tool(format!("serialize trash: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if batches.is_empty()
    {
        println!("trash is empty");
    }
    for batch in batches
    {
        println!(
            "{}  {}  {} file(s)  {}",
            batch.name,
            human_datetime(batch.created_unix),
            batch.entries.len(),
            human_bytes(batch.bytes)
        );
        for entry in &batch.entries
        {
            println!("  {}", entry.original);
        }
    }
    return Ok(());
}

/// Restore one batch, refusing before moving anything if a destination exists
/// and the user did not ask to replace it.
pub(super) fn restore_trash_command(
    game_root: &Path,
    batch: Option<String>,
    force: ForceMode,
) -> Result<(), AppError>
{
    let batch = batch.ok_or_else(|| usage_error("trash restore needs a batch name"))?;
    let _lock = acquire_run_lock(game_root)?;
    let restored = restore_trash(game_root, &batch, force)?;
    println!("restored {restored} item(s) from {batch}");
    return Ok(());
}

pub(super) fn empty_trash_command(
    game_root: &Path,
    days: Option<u64>,
    confirmed: Confirmation,
) -> Result<(), AppError>
{
    if !confirmed.is_confirmed()
    {
        return Err(usage_error("trash empty is permanent; re-run with --yes"));
    }
    // Emptying the trash takes the run lock itself.
    let (batches, bytes) = empty_trash(game_root, days)?;
    println!("emptied {batches} batch(es), freed {}", human_bytes(bytes));
    return Ok(());
}

pub(super) fn handle_trash_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .unwrap_or_else(|| "list".to_string());
    let mut restore_batch: Option<String> = None;
    let mut force = false;
    let mut yes = false;
    let mut days: Option<u64> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--force" => force = true,
            "--yes" => yes = true,
            "--json" => json = true,
            "--days" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--days requires a number"))?;
                days = Some(
                    value
                        .parse::<u64>()
                        .map_err(|err| usage_error(&format!("--days requires a number: {err}")))?,
                );
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => {
                if restore_batch.is_some()
                {
                    return Err(usage_error("trash restore and delete take one batch name"));
                }
                restore_batch = Some(other.to_string());
            }
        }
    }
    return match subcommand.as_str()
    {
        "list" => print_trash_list(&game_root, OutputMode::from_json(json)),
        "restore" => restore_trash_command(&game_root, restore_batch, ForceMode::from_force(force)),
        "empty" => empty_trash_command(&game_root, days, Confirmation::from_yes(yes)),
        "delete" => {
            let Some(batch) = restore_batch else {
                return Err(usage_error("trash delete needs a batch name (see trash list)"));
            };
            if !yes
            {
                return Err(usage_error("trash delete is permanent; re-run with --yes"));
            }
            let bytes = crate::workspace::delete_trash_batch(&game_root, &batch)?;
            println!("deleted trash batch {batch}, freed {}", human_bytes(bytes));
            Ok(())
        }
        other => Err(usage_error(&format!(
            "unknown trash subcommand `{other}`; expected list, restore, delete, or empty"
        ))),
    };
}
