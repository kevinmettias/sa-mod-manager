//! The marks of the game's own map: the texture file of its display handed to the
//! icon codec.

use sa_mod_manager_gta_sa_codec::ICON_FILE;
use sa_mod_manager_wasm_codec_guest::answers::{MapIcon, file_identity, icons_response};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::read_relative_file;
use sa_mod_manager_wasm_codec_guest::request::names;
use serde_json::Value;

pub(crate) fn source_identity() -> Value
{
    return file_identity(ICON_FILE);
}

pub(crate) fn map_icons(request: &Value) -> Value
{
    let bytes = read_relative_file(ICON_FILE).unwrap_or_else(|| refuse(format!("the game folder has no readable `{ICON_FILE}`")));
    let icons = sa_mod_manager_gta_sa_codec::map_icons(&bytes, names(request).as_deref()).unwrap_or_else(|reason| refuse(reason));
    let icons = icons.into_iter().map(|icon| {
        return MapIcon { name: icon.name, width: icon.picture.width, height: icon.picture.height, rgba: icon.picture.rgba };
    });
    return icons_response(icons.collect());
}
