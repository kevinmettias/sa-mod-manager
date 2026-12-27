//! The districts of San Andreas by the names the game shows, read from the
//! install's zone table and text file, and the parts of the map where the police
//! is sent, read from its program and map files.

use sa_mod_manager_gta_sa_codec::{MapArea, area_sources, closed_area_sources, map_areas, territory_areas, territory_sources};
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
    return listed(map_areas(&read_relative_file).unwrap_or_else(|reason| refuse(reason)));
}

pub(crate) fn closed_source_identity() -> Value
{
    let sources = closed_area_sources(&read_relative_file).unwrap_or_else(|reason| refuse(reason));
    return files_identity(&sources);
}

pub(crate) fn closed_areas() -> Value
{
    let areas = sa_mod_manager_gta_sa_codec::closed_areas(&read_relative_file);
    return listed(areas.unwrap_or_else(|reason| refuse(reason)));
}

pub(crate) fn territory_source_identity() -> Value
{
    return files_identity(&territory_sources());
}

pub(crate) fn territories() -> Value
{
    return listed(territory_areas(&read_relative_file).unwrap_or_else(|reason| refuse(reason)));
}

fn listed(areas: Vec<MapArea>) -> Value
{
    let areas: Vec<Value> = areas
        .into_iter()
        .map(|area| return json!({ "name": area.name, "region": area.region, "outline": area.outline }))
        .collect();
    return json!({ "areas": areas });
}
