//! `conflict-prefer`: apply one conflict-pair decision by moving the losing mod.

use super::{AppError, CliArguments, safe_name, game_root_from_cli_arguments, prefer_conflict_copy, ConflictPreference};

/// Apply one conflict-pair decision: the losing mod is moved immediately after
/// the winning one, so its copies win their shared files on the next run.
pub(in crate::cli) fn handle_conflict_prefer_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = safe_name(&cursor.required("profile name")?);
    let winner = cursor.required("winning mod id")?;
    let loser = cursor.required("losing mod id")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    match prefer_conflict_copy(&game_root, &profile, &winner, &loser)?
    {
        ConflictPreference::Moved => println!("profile {profile}: {loser} now loads after {winner}, so its copies win"),
        ConflictPreference::AlreadyLoadsAfter => println!(
            "profile {profile}: {loser} already loaded after {winner}, so its copies already won; to make {winner}'s copies win, run `conflict-prefer {profile} {loser} {winner}`"
        ),
    }
    return Ok(());
}
