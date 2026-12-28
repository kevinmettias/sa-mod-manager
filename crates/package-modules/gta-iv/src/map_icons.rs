//! The marks of the game's own map and of its episodes' maps.

use sa_mod_manager_rage_codecs::gta_iv;
use sa_mod_manager_wasm_codec_guest::GameFolder;
use sa_mod_manager_wasm_codec_guest::answers::{MapIcon, files_identity, icons_response};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::request::names;
use serde_json::Value;

pub(crate) fn source_identity() -> Value
{
    return files_identity(&gta_iv::icon_sources(&GameFolder).unwrap_or_else(|reason| refuse(reason)));
}

pub(crate) fn map_icons(request: &Value) -> Value
{
    let icons = gta_iv::map_icons(&GameFolder, names(request).as_deref()).unwrap_or_else(|reason| refuse(reason));
    let icons = icons.into_iter().map(|icon| {
        return MapIcon { name: icon.name, width: icon.picture.width, height: icon.picture.height, rgba: icon.picture.rgba };
    });
    return icons_response(icons.collect());
}
