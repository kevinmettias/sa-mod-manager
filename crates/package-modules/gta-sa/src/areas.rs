//! The districts of San Andreas by the names the game shows, read from the
//! install's zone table and text file.

use sa_mod_manager_gta_sa_codec::{area_sources, map_areas};
use sa_mod_manager_wasm_codec_guest::answers::files_identity;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::read_relative_file;
use serde_json::{Value, json};

pub(crate) fn source_identity() -> Value
{
    return files_identity(&area_sources());
}

pub(crate) fn areas() -> Value
{
    let areas = map_areas(&read_relative_file).unwrap_or_else(|reason| refuse(reason));
    let areas: Vec<Value> = areas
        .into_iter()
        .map(|area| return json!({ "name": area.name, "outline": area.outline }))
        .collect();
    return json!({ "areas": areas });
}
