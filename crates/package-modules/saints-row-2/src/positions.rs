//! Where the collectibles of Saints Row 2 are, read from its placement files.
//!
//! A codec that finds nothing refuses with the reason. An empty answer would
//! leave a checklist without places on the map and nobody would know why.

use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::volition::read_effective_file;
use sa_mod_manager_volition_codecs::saints_row_2::{Navpoint, PLACEMENT_FILES, PlacementFile};
use serde_json::{Value, json};

fn placement_file(codec_id: &str) -> &'static PlacementFile
{
    let Some(source) = PLACEMENT_FILES.iter().find(|source| return source.codec_id == codec_id)
    else
    {
        refuse(format!(
            "codec `{codec_id}` names no collectible; the known ones are {}",
            PLACEMENT_FILES.map(|source| return source.codec_id).join(", ")
        ));
    };
    return source;
}

pub(crate) fn source_identity(codec_id: &str) -> Value
{
    let bytes = read_effective_file(placement_file(codec_id).file);
    return json!({ "identity": sa_mod_manager_content_identity::sha256_bytes(&bytes) });
}

pub(crate) fn marker_positions(codec_id: &str) -> Value
{
    let source = placement_file(codec_id);
    return named_positions(source, &source.parse(&read_effective_file(source.file)));
}

/// The places with their names, which are the checklist's item ids. A mod can
/// then add or leave out an entry without moving the others.
fn named_positions(source: &PlacementFile, places: &[Navpoint]) -> Value
{
    if places.is_empty()
    {
        refuse(format!(
            "`{}` has no `{}` entry whose name starts with `{}`",
            source.file, source.entry, source.prefix
        ));
    }
    let positions: Vec<[f64; 2]> = places.iter().map(|place| return place.position).collect();
    let ids: Vec<&str> = places.iter().map(|place| return place.name.as_str()).collect();
    return json!({ "positions": positions, "ids": ids });
}
