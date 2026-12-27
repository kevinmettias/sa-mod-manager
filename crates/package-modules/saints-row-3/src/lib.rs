//! The plugin module of the `saints-row-3` package.

mod archives;

use sa_mod_manager_game_doctors::games;
use sa_mod_manager_wasm_codec_guest::export_plugin;
use sa_mod_manager_wasm_codec_guest::request::{operation, refuse_operation};
use serde_json::Value;

export_plugin!(answer);

fn answer(request: &Value) -> Value
{
    return match operation(request)
    {
        "archive_format" => archives::answer(request),
        "diagnose" => games::saints_row_3(request),
        _ => refuse_operation(request),
    };
}
