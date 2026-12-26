//! Where the checklist items of San Andreas are, read from the game's scripts
//! and map files.
//!
//! A codec that finds nothing refuses with the reason. An empty answer would
//! leave a checklist without places on the map and nobody would know why.

use sa_mod_manager_wasm_codec_guest::answers::files_identity;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::read_relative_file;
use serde_json::{Value, json};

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
    if positions.ids.is_empty()
    {
        return json!({ "positions": positions.positions });
    }
    return json!({ "positions": positions.positions, "ids": positions.ids });
}
