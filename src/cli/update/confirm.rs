//! `update confirm`: confirm a stored update source so checks may query it.

use super::{AppError, default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, state_directory, ModUpdateSource, confirm_mod_update_source, Path, fs, read_mod_config_json};

pub(in crate::cli) fn handle_update_confirm_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut all = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => all = true,
            "--json" => json = true,
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if id.is_some()
                {
                    return Err(usage_error("update confirm takes one mod id or --all"));
                }
                id = Some(other.to_string());
            }
        }
    }
    if id.is_some() && all
    {
        return Err(usage_error("update confirm takes a mod id or --all, not both"));
    }
    let ids: Vec<String> = if all
    {
        let mods_root = state_directory(&game_root).join("mods");
        confirmed_source_ids(&mods_root)
    }
    else
    {
        vec![id.ok_or_else(|| usage_error("update confirm needs a mod id or --all"))?]
    };
    let mut confirmed: Vec<(String, ModUpdateSource)> = Vec::new();
    for mod_id in ids
    {
        match confirm_mod_update_source(&game_root, &mod_id)?
        {
            Some(source) =>
            {
                if !json
                {
                    println!("confirmed {mod_id}: {} source", source.kind);
                }
                confirmed.push((mod_id, source));
            }
            None =>
            {
                if !json
                {
                    println!("{mod_id}: no stored update source to confirm");
                }
            }
        }
    }
    if json
    {
        let rows: Vec<serde_json::Value> = confirmed
            .iter()
            .map(|(mod_id, source)| {
                serde_json::json!({
                    "mod_id": mod_id,
                    "kind": source.kind,
                    "page_url": source.page_url,
                })
            })
            .collect();
        let text = serde_json::to_string_pretty(&serde_json::json!({
            "confirmed": rows,
        }))
        .map_err(|err| AppError::Tool(format!("serialize confirm report: {err}")))?;
        println!("{text}");
    }
    return Ok(());
}

/// `mod compat <id>`: show or set the game-version ranges a mod supports. This
/// is the explicit/manual layer; readme heuristics feed the same structure later.
/// Mod ids that already name a confirmed update source.
pub(in crate::cli) fn confirmed_source_ids(mods_root: &Path) -> Vec<String>
{
    let Ok(entries) = fs::read_dir(mods_root) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path().join("mod.json");
        let Ok(config) = read_mod_config_json(&path) else {
            continue;
        };
        if config.update_source.is_some()
        {
            ids.push(config.id);
        }
    }
    ids.sort();
    return ids;
}
