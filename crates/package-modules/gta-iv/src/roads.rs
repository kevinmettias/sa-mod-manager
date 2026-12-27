//! The roads of Liberty City, read from the install's path files.

use sa_mod_manager_rage_codecs::gta_iv::roads;
use sa_mod_manager_wasm_codec_guest::GameFolder;
use sa_mod_manager_wasm_codec_guest::answers::{file_identity, roads_response};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use serde_json::Value;

pub(crate) fn source_identity() -> Value
{
    return file_identity(&roads::road_source(&GameFolder).unwrap_or_else(|reason| refuse(reason)));
}

pub(crate) fn roads() -> Value
{
    return roads_response(roads::roads(&GameFolder).unwrap_or_else(|reason| refuse(reason)));
}
