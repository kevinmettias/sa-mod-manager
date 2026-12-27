//! The hoods of Stilwater by the names the game shows, read from the city file,
//! the hood table and the English texts.

use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::volition::read_effective_file;
use sa_mod_manager_volition_codecs::saints_row_2::{
    CITY_FILE, ENGLISH_TEXT, HOOD_TABLE, NamedOutline, Navpoint, map_areas, territory_areas,
};
use serde_json::{Value, json};
use crate::positions::Places;

/// The files with the hoods. The places of the checklist come on top: some lie
/// in a hood under the streets.
const HOOD_FILES: [&str; 3] = [CITY_FILE, HOOD_TABLE, ENGLISH_TEXT];

pub(crate) fn source_identity() -> Value
{
    let mut bytes = Vec::new();
    for file in HOOD_FILES.into_iter().chain(Places::of_all_items().flat_map(Places::files))
    {
        bytes.extend(read_effective_file(file));
    }
    return json!({ "identity": sa_mod_manager_content_identity::sha256_bytes(&bytes) });
}

pub(crate) fn areas() -> Value
{
    let [city, hoods, texts] = HOOD_FILES.map(read_effective_file);
    let places: Vec<Navpoint> = Places::of_all_items().flat_map(Places::read).collect();
    let areas = map_areas(&city, &hoods, &texts, &places);
    if areas.is_empty()
    {
        refuse(format!("no hood of `{HOOD_TABLE}` has a border in `{CITY_FILE}` and a name in `{ENGLISH_TEXT}`"));
    }
    return listed(areas);
}

/// The borders by the names the checklist has for the territories.
pub(crate) fn territories() -> Value
{
    let areas = territory_areas(&read_effective_file(CITY_FILE), &read_effective_file(HOOD_TABLE));
    if areas.is_empty()
    {
        refuse(format!("no hood of `{HOOD_TABLE}` has a border in `{CITY_FILE}`"));
    }
    return listed(areas);
}

fn listed(areas: Vec<NamedOutline>) -> Value
{
    let areas: Vec<Value> = areas
        .into_iter()
        .map(|area| return json!({ "name": area.name, "outline": area.outline }))
        .collect();
    return json!({ "areas": areas });
}
