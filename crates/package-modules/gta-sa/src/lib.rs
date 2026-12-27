//! The plugin module of the `gta-sa` package.

mod archives;
mod areas;
mod cleo;
mod game_version;
mod img_archive;
mod positions;
mod radar_tiles;
mod readme;
mod save_codec;
mod save_metadata;
mod special_k;

use sa_mod_manager_game_doctors::games;
use sa_mod_manager_wasm_codec_guest::request::{grid, operation, refuse_operation, text};
use sa_mod_manager_wasm_codec_guest::{export_plugin, failure::refuse};
use serde_json::Value;

const RADAR_CODEC: &str = "gta-sa.radar-tiles";
const AREA_CODEC: &str = "gta-sa.areas";

export_plugin!(answer);

fn answer(request: &Value) -> Value
{
    return match operation(request)
    {
        "readme_compatibility" => readme::readme_compatibility(request),
        "detect_game_version" => game_version::detect_game_version(request),
        "cleo_runtime" => cleo::cleo_runtime(request),
        "special_k" => special_k::special_k(request),
        "save_metadata" => save_metadata::save_metadata(request),
        "save_codec" => save_codec::handle(request),
        "img_archive" => img_archive::handle(request),
        "archive_format" => archives::answer(request),
        "diagnose" => games::grand_theft_auto_san_andreas(request),
        "map_image" if text(request, "codec_id") == RADAR_CODEC => radar_tiles::map_image(radar_grid(request)),
        "areas" if text(request, "codec_id") == AREA_CODEC => areas::areas(),
        "marker_positions" => positions::marker_positions(text(request, "codec_id")),
        "source_identity" if text(request, "codec_id") == RADAR_CODEC =>
        {
            radar_tiles::source_identity(radar_grid(request))
        }
        "source_identity" if text(request, "codec_id") == AREA_CODEC => areas::source_identity(),
        "source_identity" => positions::source_identity(text(request, "codec_id")),
        _ => refuse_operation(request),
    };
}

fn radar_grid(request: &Value) -> [usize; 2]
{
    return grid(request)
        .unwrap_or_else(|| refuse("the radar map needs its tile grid, `grid = [columns, rows]`"));
}
