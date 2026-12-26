//! `conflict-prefer`: apply one conflict-pair decision by moving the losing mod.

use crate::prelude::log_warn;
use super::{AppError, CliArguments, safe_name, game_root_from_cli_arguments, prefer_conflict_copy, pair_winners, ConflictPreference};

/// Apply one conflict-pair decision: the losing mod is moved immediately after
/// the winning one. The answer names who delivers their shared files on the
/// next run, because load order is not the only thing that decides.
pub(in crate::cli) fn handle_conflict_prefer_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = safe_name(&cursor.required("profile name")?);
    let winner = cursor.required("winning mod id")?;
    let loser = cursor.required("losing mod id")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let preference = prefer_conflict_copy(&game_root, &profile, &winner, &loser)?;
    let order = match preference
    {
        ConflictPreference::Moved => "now loads",
        ConflictPreference::AlreadyLoadsAfter => "already loaded",
    };
    println!("profile {profile}: {loser} {order} after {winner}");
    let winners = match pair_winners(&game_root, &profile, &loser, &winner)
    {
        Ok(winners) => winners,
        Err(reason) =>
        {
            // The order is stored, which is what was asked for; only the
            // answer to who wins is missing.
            log_warn!("{reason}");
            return Ok(());
        }
    };
    println!("{}", winners.summary());
    if winners.needs_winner_rule()
    {
        println!("to give a file to {loser}, run `profile-winner {profile} <file> {loser}`");
    }
    else if preference == ConflictPreference::AlreadyLoadsAfter
    {
        println!("to make {winner}'s copies win, run `conflict-prefer {profile} {loser} {winner}`");
    }
    return Ok(());
}
