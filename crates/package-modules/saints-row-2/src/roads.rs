//! The roads of Stilwater, read from the city file.

use sa_mod_manager_volition_codecs::saints_row_2::{CITY_FILE, roads as roads_of};
use sa_mod_manager_wasm_codec_guest::answers::roads_response;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::volition::read_effective_file;
use serde_json::{Value, json};

pub(crate) fn source_identity() -> Value
{
    return json!({ "identity": sa_mod_manager_content_identity::sha256_bytes(&read_effective_file(CITY_FILE)) });
}

pub(crate) fn roads() -> Value
{
    return roads_response(roads_of(&read_effective_file(CITY_FILE)).unwrap_or_else(|reason| refuse(reason)));
}
