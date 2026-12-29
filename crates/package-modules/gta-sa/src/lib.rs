//! The plugin module of the `gta-sa` package.

mod archived_places;
mod archives;
mod areas;
mod barriers;
mod cleo;
mod game_version;
mod map_icons;
mod positions;
mod radar_tiles;
mod readme;
mod roads;
mod save_codec;
mod save_metadata;
mod special_k;
mod world;

use archived_places::archived_places;
use sa_mod_manager_game_doctors::games;
use sa_mod_manager_gta_sa_codec::is_barrier_codec;
use sa_mod_manager_wasm_codec_guest::request::{grid, operation, refuse_operation, text};
use sa_mod_manager_wasm_codec_guest::{export_plugin, failure::refuse};
use serde_json::Value;

const RADAR_CODEC: &str = "gta-sa.radar-tiles";
const ICON_CODEC: &str = "gta-sa.map-icons";
const AREA_CODEC: &str = "gta-sa.areas";
const CLOSED_AREA_CODEC: &str = "gta-sa.closed-areas";
const TERRITORY_AREA_CODEC: &str = "gta-sa.territory-areas";
const ROAD_CODEC: &str = "gta-sa.roads";
const WORLD_CODEC: &str = "gta-sa.world";

export_plugin!(answer);

fn answer(request: &Value) -> Value
{
    return match operation(request)
    {
        "readme_compatibility" => readme::readme_compatibility(request),
        "detect_game_version" => game_version::detect_game_version(request),
        "script_runtime" => cleo::cleo_runtime(request),
        "special_k" => special_k::special_k(request),
        "save_metadata" => save_metadata::save_metadata(request),
        "save_codec" => save_codec::handle(request),
        "archive_format" => archives::answer(request),
        "diagnose" => games::grand_theft_auto_san_andreas(request),
        "map_image" if text(request, "codec_id") == RADAR_CODEC => radar_tiles::map_image(radar_grid(request)),
        "map_icons" if text(request, "codec_id") == ICON_CODEC => map_icons::map_icons(request),
        "areas" if text(request, "codec_id") == AREA_CODEC => areas::areas(),
        "areas" if text(request, "codec_id") == CLOSED_AREA_CODEC => areas::closed_areas(),
        "areas" if text(request, "codec_id") == TERRITORY_AREA_CODEC => areas::territories(),
        "roads" if text(request, "codec_id") == ROAD_CODEC => roads::roads(),
        "world" if text(request, "codec_id") == WORLD_CODEC => world::world(),
        "world_shapes" if text(request, "codec_id") == WORLD_CODEC => world::shapes(request),
        "world_textures" if text(request, "codec_id") == WORLD_CODEC => world::textures(request),
        "marker_positions" if is_barrier_codec(text(request, "codec_id")) =>
        {
            barriers::marker_positions(text(request, "codec_id"))
        }
        "marker_positions" => match archived_places(text(request, "codec_id"))
        {
            Some(places) => places.marker_positions(),
            None => positions::marker_positions(text(request, "codec_id")),
        },
        "source_identity" if text(request, "codec_id") == RADAR_CODEC =>
        {
            radar_tiles::source_identity(radar_grid(request))
        }
        "source_identity" if text(request, "codec_id") == ICON_CODEC => map_icons::source_identity(),
        "source_identity" if text(request, "codec_id") == AREA_CODEC => areas::source_identity(),
        "source_identity" if text(request, "codec_id") == CLOSED_AREA_CODEC => areas::closed_source_identity(),
        "source_identity" if text(request, "codec_id") == TERRITORY_AREA_CODEC => areas::territory_source_identity(),
        "source_identity" if text(request, "codec_id") == ROAD_CODEC => roads::source_identity(),
        "source_identity" if text(request, "codec_id") == WORLD_CODEC => world::source_identity(),
        "source_identity" if is_barrier_codec(text(request, "codec_id")) =>
        {
            barriers::source_identity(text(request, "codec_id"))
        }
        "source_identity" => match archived_places(text(request, "codec_id"))
        {
            Some(places) => places.source_identity(),
            None => positions::source_identity(text(request, "codec_id")),
        },
        _ => refuse_operation(request),
    };
}

fn radar_grid(request: &Value) -> [usize; 2]
{
    return grid(request)
        .unwrap_or_else(|| refuse("the radar map needs its tile grid, `grid = [columns, rows]`"));
}
