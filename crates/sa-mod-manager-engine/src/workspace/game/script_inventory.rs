//! The inventory of a game's scripts, as the plugin of its script runtime reads it.

use super::script_runtime::{script_runtime_layout, invoke_script_runtime_plugin};
use super::{AppError, Path};

pub(super) fn print_game_script_inventory(game_root: &Path) -> Result<(), AppError>
{
    let layout = script_runtime_layout(game_root);
    let response = invoke_script_runtime_plugin(
        game_root,
        "script_inventory",
        layout.as_ref(),
        serde_json::Value::Null,
    )?;
    if let Some(text) = response.get("text").and_then(serde_json::Value::as_str)
    {
        print!("{text}");
    }
    return Ok(());
}
