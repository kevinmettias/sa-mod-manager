//! The codec module of the `saints-row-3-saves` package.

mod city;
mod map_picture;
mod phone_places;

use city::{AREAS_CODEC, OUTLINES_CODEC, PLACES_CODEC};
use phone_places::PHONE_CODEC;
use sa_mod_manager_wasm_codec_guest::export_plugin;
use sa_mod_manager_wasm_codec_guest::request::{operation, refuse_operation, text};
use serde_json::Value;

const MAP_CODEC: &str = "saints-row-3-saves.vbm-pc";

export_plugin!(answer);

fn answer(request: &Value) -> Value
{
    let codec_id = text(request, "codec_id");
    return match operation(request)
    {
        "areas" if codec_id == AREAS_CODEC => city::areas(),
        "areas" if codec_id == OUTLINES_CODEC => city::outlines(),
        "map_image" if codec_id == MAP_CODEC => map_picture::map_image(request),
        "marker_positions" if codec_id == PLACES_CODEC => city::marker_positions(),
        "marker_positions" if codec_id == PHONE_CODEC => phone_places::marker_positions(),
        "source_identity" => match codec_id
        {
            MAP_CODEC => map_picture::source_identity(request),
            PLACES_CODEC | AREAS_CODEC | OUTLINES_CODEC | PHONE_CODEC => city::source_identity(),
            _ => refuse_operation(request),
        },
        _ => refuse_operation(request),
    };
}
