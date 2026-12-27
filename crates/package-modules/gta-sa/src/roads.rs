//! The roads of San Andreas, read from the install's path files.

use sa_mod_manager_gta_sa_codec::road_sources;
use sa_mod_manager_wasm_codec_guest::answers::files_identity;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::read_relative_file;
use serde_json::{Value, json};

pub(crate) fn source_identity() -> Value
{
    return files_identity(&road_sources());
}

pub(crate) fn roads() -> Value
{
    let roads = sa_mod_manager_gta_sa_codec::roads(&read_relative_file).unwrap_or_else(|reason| refuse(reason));
    let roads: Vec<Value> = roads
        .into_iter()
        .map(|road| return json!({ "ends": road.ends, "kind": road.kind.id(), "one_way": road.one_way, "line": road.line }))
        .collect();
    return json!({ "roads": roads });
}
