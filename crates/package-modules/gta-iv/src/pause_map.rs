//! The pause-menu map, from the game's own textures or a map mod's.

use sa_mod_manager_wasm_codec_guest::GameFolder;
use sa_mod_manager_wasm_codec_guest::answers::{file_identity, image_response};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_rage_codecs::gta_iv::PauseMap;
use serde_json::Value;

/// The largest side the map is drawn at. Map mods ship tiles that would make
/// more; the picture is halved until it fits.
const MAX_SIDE: u32 = 6144;

fn open() -> PauseMap
{
    return PauseMap::open(&GameFolder)
        .unwrap_or_else(|reason| refuse(reason))
        .unwrap_or_else(|| refuse("the game folder has no map textures"));
}

pub(crate) fn source_identity() -> Value
{
    return file_identity(open().path());
}

pub(crate) fn map_image() -> Value
{
    let image =
        open().decode(&GameFolder, MAX_SIDE).unwrap_or_else(|reason| refuse(reason));
    return image_response(image.width, image.height, image.rgba);
}
