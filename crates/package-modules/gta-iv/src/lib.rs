//! The plugin module of the `gta-iv` package.

mod archives;
mod pause_map;
mod positions;
mod saves;

use sa_mod_manager_game_doctors::games;
use sa_mod_manager_wasm_codec_guest::export_plugin;
use sa_mod_manager_wasm_codec_guest::request::{operation, refuse_operation, text};
use serde_json::Value;

const MAP_CODEC: &str = "gta-iv.pause-map";

export_plugin!(answer);

fn answer(request: &Value) -> Value
{
    let codec_id = text(request, "codec_id");
    return match operation(request)
    {
        "save_recency" => saves::save_recency(request),
        "archive_format" => archives::answer(request),
        "diagnose" => games::grand_theft_auto_iv(request),
        "map_image" if codec_id == MAP_CODEC => pause_map::map_image(),
        "source_identity" if codec_id == MAP_CODEC => pause_map::source_identity(),
        "source_identity" => positions::source_identity(codec_id),
        "marker_positions" => positions::marker_positions(codec_id),
        _ => refuse_operation(request),
    };
}
