//! The plugin module of the `gta-v` package.

mod archives;
mod map_drawing;
mod map_icons;
mod map_tiles;
mod roads;
mod saves;

use sa_mod_manager_game_doctors::games;
use sa_mod_manager_wasm_codec_guest::export_plugin;
use sa_mod_manager_wasm_codec_guest::request::{operation, refuse_operation, text};
use serde_json::Value;

const MAP_CODEC: &str = "gta-v.map-tiles";
const DRAWING_CODEC: &str = "gta-v.map-shapes";
const ICON_CODEC: &str = "gta-v.map-icons";
const ROADS_CODEC: &str = "gta-v.roads";

export_plugin!(answer);

fn answer(request: &Value) -> Value
{
    let codec_id = text(request, "codec_id");
    return match operation(request)
    {
        "decrypt_save" => saves::decrypt_save(request),
        "encrypt_save" => saves::encrypt_save(request),
        "save_recency" => saves::save_recency(request),
        "archive_format" => archives::answer(request),
        "diagnose" => games::grand_theft_auto_v(request),
        "map_image" if codec_id == MAP_CODEC => map_tiles::map_image(),
        "map_drawing" if codec_id == DRAWING_CODEC => map_drawing::map_drawing(),
        "map_icons" if codec_id == ICON_CODEC => map_icons::map_icons(request),
        "roads" if codec_id == ROADS_CODEC => roads::roads(),
        "source_identity" if codec_id == MAP_CODEC || codec_id == ICON_CODEC => map_tiles::source_identity(),
        _ => refuse_operation(request),
    };
}
