//! Where everything of the checklist is in Steelport and what the parts of the
//! city are called, read from the zones of the city.

use sa_mod_manager_volition_codecs::saints_row_2::NamedOutline;
use sa_mod_manager_volition_codecs::saints_row_3::{City, CityFiles, city_identity, read_city};
use sa_mod_manager_wasm_codec_guest::GameFolder;
use sa_mod_manager_wasm_codec_guest::answers::parts_identity;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use serde_json::{Value, json};

pub(crate) const PLACES_CODEC: &str = "saints-row-3-saves.city-places";
/// The hoods by the names the game shows.
pub(crate) const AREAS_CODEC: &str = "saints-row-3-saves.areas";
/// The hoods and the blocks by the numbers of the save.
pub(crate) const OUTLINES_CODEC: &str = "saints-row-3-saves.outlines";

pub(crate) fn files() -> CityFiles
{
    return CityFiles::find(&GameFolder).unwrap_or_else(|reason| refuse(reason));
}

pub(crate) fn city(files: CityFiles) -> City
{
    return read_city(&GameFolder, files).unwrap_or_else(|reason| refuse(reason));
}

pub(crate) fn source_identity() -> Value
{
    let parts = city_identity(&GameFolder, files()).unwrap_or_else(|reason| refuse(reason));
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    return parts_identity(&parts);
}

/// Every place by the number the save has for what is there.
pub(crate) fn marker_positions() -> Value
{
    let places = city(files()).places();
    if places.is_empty()
    {
        refuse("the zones of the city hold nothing that the save counts");
    }
    let positions: Vec<[f64; 2]> = places.iter().map(|place| return place.spot.position).collect();
    let heights: Vec<Option<f64>> = places.iter().map(|place| return place.spot.height).collect();
    let ids: Vec<String> = places.iter().map(|place| return place.number.to_string()).collect();
    return json!({ "positions": positions, "ids": ids, "heights": heights });
}

fn texts(files: CityFiles) -> Vec<u8>
{
    return files.hood_texts(&GameFolder).unwrap_or_else(|reason| refuse(reason));
}

pub(crate) fn areas() -> Value
{
    let files = files();
    return listed(city(files).areas(&texts(files)), "no hood of the city has a border and a name");
}

pub(crate) fn outlines() -> Value
{
    let files = files();
    return listed(city(files).outlines(&texts(files)), "the zones of the city have no borders");
}

fn listed(areas: Vec<NamedOutline>, without: &str) -> Value
{
    if areas.is_empty()
    {
        refuse(without);
    }
    let areas: Vec<Value> = areas
        .into_iter()
        .map(|area| return json!({ "name": area.name, "region": area.region, "outline": area.outline }))
        .collect();
    return json!({ "areas": areas });
}
