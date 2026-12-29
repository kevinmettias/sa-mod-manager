//! The plugin module of the `saints-row-2` package.

mod archives;
mod areas;
mod city;
mod map_icons;
mod map_picture;
mod navpoints;
mod positions;
mod roads;
mod saves;
mod world;

use sa_mod_manager_game_doctors::games;
use sa_mod_manager_volition_codecs::saints_row_2::{AREA_CODEC, CITY_CODEC, ROADS_CODEC, TERRITORY_AREA_CODEC, TERRITORY_CODEC, WORLD_CODEC};
use sa_mod_manager_wasm_codec_guest::export_plugin;
use sa_mod_manager_wasm_codec_guest::request::{operation, refuse_operation, text};
use serde_json::Value;

const MAP_CODEC: &str = "saints-row-2.peg-pc";
const ICON_CODEC: &str = "saints-row-2.map-icons";
const NAVPOINT_CODEC: &str = "saints-row-2.cts-navpoints";

export_plugin!(answer);

fn answer(request: &Value) -> Value
{
    let codec_id = text(request, "codec_id");
    return match operation(request)
    {
        "archive_format" => archives::answer(request),
        "areas" if codec_id == AREA_CODEC => areas::areas(),
        "areas" if codec_id == TERRITORY_AREA_CODEC => areas::territories(),
        "diagnose" => games::saints_row_2(request),
        "map_image" if codec_id == MAP_CODEC => map_picture::map_image(request),
        "map_drawing" if codec_id == CITY_CODEC => city::map_drawing(request),
        "map_icons" if codec_id == ICON_CODEC => map_icons::map_icons(request),
        "item_names" if codec_id == NAVPOINT_CODEC => navpoints::item_names(request),
        "roads" if codec_id == ROADS_CODEC => roads::roads(),
        "save_recency" => saves::save_recency(request),
        "world" if codec_id == WORLD_CODEC => world::world(),
        "world_shapes" if codec_id == WORLD_CODEC => world::shapes(request),
        "world_textures" if codec_id == WORLD_CODEC => world::textures(request),
        "marker_positions" => positions::marker_positions(codec_id),
        "source_identity" => match codec_id
        {
            MAP_CODEC => map_picture::source_identity(request),
            ICON_CODEC => map_icons::source_identity(),
            NAVPOINT_CODEC => navpoints::source_identity(request),
            AREA_CODEC => areas::source_identity(),
            CITY_CODEC => city::source_identity(),
            ROADS_CODEC => roads::source_identity(),
            WORLD_CODEC => world::source_identity(),
            // Outlines and middles come from the same two files.
            TERRITORY_AREA_CODEC => positions::source_identity(TERRITORY_CODEC),
            _ => positions::source_identity(codec_id),
        },
        _ => refuse_operation(request),
    };
}
