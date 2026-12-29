//! The plugin module of the `gta-iv` package.

mod archives;
mod areas;
mod map_icons;
mod pause_map;
mod positions;
mod roads;
mod saves;
mod world;

use sa_mod_manager_game_doctors::games;
use sa_mod_manager_wasm_codec_guest::export_plugin;
use sa_mod_manager_wasm_codec_guest::request::{operation, refuse_operation, text};
use serde_json::Value;

const MAP_CODEC: &str = "gta-iv.pause-map";
const ICON_CODEC: &str = "gta-iv.map-icons";
const AREAS_CODEC: &str = "gta-iv.areas";
const ROADS_CODEC: &str = "gta-iv.roads";
const WORLD_CODEC: &str = "gta-iv.world";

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
        "map_icons" if codec_id == ICON_CODEC => map_icons::map_icons(request),
        "source_identity" if codec_id == MAP_CODEC => pause_map::source_identity(),
        "source_identity" if codec_id == ICON_CODEC => map_icons::source_identity(),
        "source_identity" if codec_id == AREAS_CODEC => areas::source_identity(),
        "source_identity" if codec_id == ROADS_CODEC => roads::source_identity(),
        "source_identity" if codec_id == WORLD_CODEC => world::source_identity(),
        "source_identity" => positions::source_identity(codec_id),
        "marker_positions" => positions::marker_positions(codec_id),
        "areas" if codec_id == AREAS_CODEC => areas::areas(),
        "roads" if codec_id == ROADS_CODEC => roads::roads(),
        "world" if codec_id == WORLD_CODEC => world::world(),
        "world_shapes" if codec_id == WORLD_CODEC => world::shapes(request),
        "world_textures" if codec_id == WORLD_CODEC => world::textures(request),
        _ => refuse_operation(request),
    };
}
