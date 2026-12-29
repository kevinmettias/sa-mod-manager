//! The roads of Steelport, from the lanes the traffic drives by.

use sa_mod_manager_volition_codecs::saints_row_3::roads::city_roads;
use sa_mod_manager_wasm_codec_guest::GameFolder;
use sa_mod_manager_wasm_codec_guest::answers::roads_response;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use serde_json::Value;

pub(crate) use sa_mod_manager_volition_codecs::saints_row_3::roads::ROADS_CODEC;

pub(crate) fn roads() -> Value
{
    return roads_response(city_roads(&GameFolder).unwrap_or_else(|reason| refuse(reason)));
}
