//! The names of the city's neighbourhoods, from the game's own zone and text
//! files.

use sa_mod_manager_rage_codecs::gta_iv::areas::{self, Area};
use sa_mod_manager_wasm_codec_guest::GameFolder;
use sa_mod_manager_wasm_codec_guest::answers::files_identity;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use serde_json::{Value, json};

pub(crate) fn source_identity() -> Value
{
    let files = areas::area_sources(&GameFolder).unwrap_or_else(|reason| refuse(reason));
    return files_identity(&files);
}

pub(crate) fn areas() -> Value
{
    let found = areas::areas(&GameFolder).unwrap_or_else(|reason| refuse(reason));
    let listed: Vec<Value> = found
        .iter()
        .map(|Area { name, region, outline }| return json!({ "name": name, "region": region, "outline": outline }))
        .collect();
    return json!({ "areas": listed });
}
