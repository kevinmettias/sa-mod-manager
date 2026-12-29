//! Where the checklist items of San Andreas are, read from the game's scripts
//! and map files.
//!
//! A codec that finds nothing refuses with the reason. An empty answer would
//! leave a checklist without places on the map and nobody would know why.

use sa_mod_manager_gta_sa_codec::MarkerPositions;
use sa_mod_manager_wasm_codec_guest::answers::files_identity;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::read_relative_file;
use serde_json::{Map, Value, json};

pub(crate) fn source_identity(codec_id: &str) -> Value
{
    let sources = sa_mod_manager_gta_sa_codec::position_sources(codec_id, &read_relative_file)
        .unwrap_or_else(|reason| refuse(reason));
    return files_identity(&sources);
}

pub(crate) fn marker_positions(codec_id: &str) -> Value
{
    let positions = sa_mod_manager_gta_sa_codec::marker_positions(codec_id, &read_relative_file)
        .unwrap_or_else(|reason| refuse(reason));
    return listed(positions);
}

/// The answer of a position codec. What the items do not have is left out.
pub(crate) fn listed(found: MarkerPositions) -> Value
{
    let mut answer = Map::from_iter([("positions".to_string(), json!(found.positions))]);
    if !found.ids.is_empty()
    {
        answer.insert("ids".to_string(), json!(found.ids));
    }
    if found.heights.iter().any(Option::is_some)
    {
        answer.insert("heights".to_string(), json!(found.heights));
    }
    if found.ends.iter().any(Option::is_some)
    {
        answer.insert("ends".to_string(), json!(found.ends));
    }
    for (field, texts) in [("names", found.names), ("notes", found.notes)]
    {
        if texts.iter().any(Option::is_some)
        {
            answer.insert(field.to_string(), json!(texts));
        }
    }
    return Value::Object(answer);
}
