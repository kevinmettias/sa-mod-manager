//! Where the collectibles of GTA IV are, read from the game's scripts.
//!
//! A codec that finds nothing refuses with the reason. An empty answer would
//! leave a checklist without places on the map and nobody would know why.

use sa_mod_manager_wasm_codec_guest::GameFolder;
use sa_mod_manager_wasm_codec_guest::answers::files_identity;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_rage_codecs::{CodecError, gta_iv};
use serde_json::{Value, json};

type Reader = fn(&GameFolder) -> Result<Vec<[f64; 2]>, CodecError>;

const READERS: [(&str, Reader); 3] = [
    ("gta-iv.stunt-jump-positions", gta_iv::stunt_jump_positions::<GameFolder>),
    ("gta-iv.pigeon-positions", gta_iv::pigeon_positions::<GameFolder>),
    ("gta-iv.most-wanted-positions", gta_iv::most_wanted_positions::<GameFolder>),
];

fn reader(codec_id: &str) -> Reader
{
    let known = READERS.iter().find(|(id, _)| return *id == codec_id);
    let Some((_, read)) = known else
    {
        refuse(format!(
            "codec `{codec_id}` names no collectible; the known ones are {}",
            READERS.map(|(id, _)| return id).join(", ")
        ));
    };
    return *read;
}

pub(crate) fn source_identity(codec_id: &str) -> Value
{
    let _ = reader(codec_id);
    let source = gta_iv::position_source(&GameFolder).unwrap_or_else(|reason| refuse(reason));
    return files_identity(&[source]);
}

pub(crate) fn marker_positions(codec_id: &str) -> Value
{
    let positions = reader(codec_id)(&GameFolder).unwrap_or_else(|reason| refuse(reason));
    return json!({ "positions": positions });
}
