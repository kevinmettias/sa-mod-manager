//! `init`, `config` and `config-init`: manager state folders and the user config.

use crate::prelude::{AppError, config_summary, init_state, update_user_config, write_example_config};
use super::{optional_game_root_from_raw_arguments, usage_error};

pub(super) fn handle_init_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let game_root = optional_game_root_from_raw_arguments(arguments)?;
    return init_state(&game_root);
}

pub(super) fn handle_config_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter.next().unwrap_or_else(|| "show".to_string());
    if subcommand == "set"
    {
        let key = iter
            .next()
            .ok_or_else(|| usage_error("config set needs a key"))?;
        let raw = iter
            .next()
            .ok_or_else(|| usage_error("config set needs a value"))?;
        let value = match raw.as_str()
        {
            "true" => serde_json::Value::Bool(true),
            "false" => serde_json::Value::Bool(false),
            other => match other.parse::<i64>()
            {
                Ok(number) => serde_json::json!(number),
                Err(_) => serde_json::Value::String(other.to_string()),
            },
        };
        let mut updates = serde_json::Map::new();
        updates.insert(key, value);
        let path = update_user_config(serde_json::Value::Object(updates))?;
        println!("updated config: {}", path.display());
        return Ok(());
    }
    if subcommand != "show"
    {
        return Err(usage_error(&format!(
            "unknown config subcommand `{subcommand}`; expected `show` or `set`"
        )));
    }
    let json = iter.any(|argument| argument == "--json");
    let summary = config_summary();
    if json
    {
        let text = serde_json::to_string_pretty(&summary)
            .map_err(|err| AppError::Tool(format!("serialize config: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    let object = summary
        .as_object()
        .ok_or_else(|| AppError::Tool("config summary is not an object".to_string()))?;
    for (key, value) in object
    {
        let rendered = match value
        {
            serde_json::Value::Null => "(unset)".to_string(),
            serde_json::Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        println!("{key:24} {rendered}");
    }
    return Ok(());
}

pub(super) fn handle_config_init_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut force = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--force" => force = true,
            other => {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
        }
    }
    let path = write_example_config(force)?;
    println!("wrote example config: {}", path.display());
    println!(
        "edit it to set game root, mod roots, 7-Zip path, detection rules, readme thresholds, watch interval, modloader prefix, infrastructure checks, launch defaults, log level, and default profile"
    );
    return Ok(());
}
