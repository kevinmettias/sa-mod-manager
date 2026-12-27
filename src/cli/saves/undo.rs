//! `saves undo`: takes the last edit of a save back.

use crate::cli::print_json_report;
use crate::prelude::{AppError, PathBuf};
use crate::reporting::local_datetime;
use crate::workspace::SavePlace;
use crate::workspace::save_editing::taking_back::last_edit;
use super::fields::save_to_play_on;
use super::{GAME_FLAG, default_game_root_path, game_flag_value, usage_error};

/// What `saves undo --json` prints.
#[derive(serde::Serialize)]
struct PrintedUndo<'u>
{
    save: String,
    /// What the edit had changed.
    taken_back: &'u str,
    edited_unix: u64,
    /// Where the save is as the edit had made it.
    backup: Option<&'u str>,
}

pub(super) fn handle_save_undo_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut game: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            other if other.starts_with('-') => return Err(usage_error(&format!("unknown saves undo option `{other}`"))),
            other if path.is_none() => path = Some(PathBuf::from(other)),
            _ => return Err(usage_error("saves undo takes one save file")),
        }
    }
    let game = game.unwrap_or_else(default_game_root_path);
    let place = match path
    {
        Some(path) => SavePlace::File(path),
        None =>
        {
            let (path, _, in_set) = save_to_play_on(&game)?;
            in_set.map_or(SavePlace::File(path), SavePlace::InSet)
        }
    };
    let (bytes, edit) = last_edit(&place)?;
    let edit = edit.ok_or_else(|| {
        return AppError::Usage(format!(
            "{} is not the result of an edit in the manager, so there is nothing to take back",
            place.describe()
        ));
    })?;
    let taken_back = edit.take_back(&place, &bytes, Some(&game))?;
    let backup = taken_back.written.backup.as_ref().map(|backup| return backup.place.as_str());
    if json
    {
        return print_json_report(&PrintedUndo {
            save: taken_back.place.describe(),
            taken_back: &edit.reason,
            edited_unix: edit.edited_unix,
            backup,
        });
    }
    println!("taken back: {} ({})", edit.reason, local_datetime(edit.edited_unix));
    println!("save: {}", taken_back.place.describe());
    if let Some(backup) = backup
    {
        println!("the edited save is kept: {backup}");
    }
    return Ok(());
}
