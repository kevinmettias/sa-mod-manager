//! The recorded bootstrap install that holds a mod's removal back until `bootstrap-uninstall` undoes it.

use super::{Path, state_directory, AppError, OsStr};

/// The destinations a recorded `bootstrap-install` of the mod wrote, or
/// `None` when it has none. A record that does not read still counts: its
/// files can be in the game folder all the same.
pub(super) fn recorded_bootstrap_files(game_root: &Path, id: &str) -> Option<Vec<String>>
{
    let record = state_directory(game_root)
        .join("bootstrap-installs")
        .join(format!("{id}.json"));
    if !record.is_file()
    {
        return None;
    }
    let files = super::super::collect_bootstrap_installs(game_root)
        .into_iter()
        .find(|install| install.mod_id == id)
        .map_or_else(Vec::new, |install| install.files.into_iter().map(|file| file.destination).collect());
    return Some(files);
}

/// The refusal for a mod whose bootstrap install is still in the game folder.
pub(super) fn bootstrap_still_installed(id: &str, files: &[String]) -> AppError
{
    let names: Vec<&str> = files
        .iter()
        .map(|file| Path::new(file).file_name().and_then(OsStr::to_str).unwrap_or(file.as_str()))
        .collect();
    let listed = if names.is_empty()
    {
        "its files".to_string()
    }
    else
    {
        names.join(", ")
    };
    return AppError::Usage(format!(
        "mod `{id}` still has a bootstrap install in the game folder ({listed}); run `bootstrap-uninstall {id}` first, so those files leave with the mod"
    ));
}
