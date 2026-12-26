//! The plugin module of the `runtime-loaders` package, which belongs to no game.

mod game_doctors;
mod modloader_ini;

use sa_mod_manager_wasm_codec_guest::export_plugin;
use sa_mod_manager_wasm_codec_guest::request::{operation, refuse_operation};
use serde_json::Value;

export_plugin!(answer);

fn answer(request: &Value) -> Value
{
    return match operation(request)
    {
        "modloader_ini" => modloader_ini::handle(request),
        "game_doctors" => game_doctors::handle(request),
        _ => refuse_operation(request),
    };
}
