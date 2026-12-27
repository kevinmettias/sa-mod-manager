//! The roads of San Andreas, read from the install's path files.

use sa_mod_manager_gta_sa_codec::road_sources;
use sa_mod_manager_wasm_codec_guest::answers::{files_identity, roads_response};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::read_relative_file;
use serde_json::Value;

pub(crate) fn source_identity() -> Value
{
    return files_identity(&road_sources());
}

pub(crate) fn roads() -> Value
{
    let roads = sa_mod_manager_gta_sa_codec::roads(&read_relative_file).unwrap_or_else(|reason| refuse(reason));
    return roads_response(roads);
}
