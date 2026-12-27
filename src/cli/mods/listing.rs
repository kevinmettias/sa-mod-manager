//! `mod list`: the imported mods.

use super::{AppError, default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, list_imported_mods};

pub(in crate::cli) fn handle_mod_list_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
        }
    }
    let mods = list_imported_mods(&game_root)?;
    if json
    {
        let text = serde_json::to_string_pretty(&mods)
            .map_err(|err| AppError::Tool(format!("serialize mods: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if mods.is_empty()
    {
        println!("no imported mods");
        return Ok(());
    }
    for item in mods
    {
        println!(
            "{:<64} {:<16} {:<10} {} root(s)  {}",
            format!("{} [{}]", item.display.title, item.id),
            item.shape.as_ref().map(|shape| shape.as_str()).unwrap_or("-"),
            item.review.map(|state| state.id()).unwrap_or("-"),
            item.roots.len(),
            if item.profiles.is_empty() {
                "(no profile)".to_string()
            } else {
                item.profiles.join(", ")
            }
        );
        if let Some(summary) = item.display.summary.as_deref()
        {
            println!("    {summary}");
        }
    }
    return Ok(());
}
