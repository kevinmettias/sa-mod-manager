//! The marks of the game's own map, cut out of the sheets they are on.

use sa_mod_manager_volition_codecs::saints_row_2::{self, ICON_FILES};
use sa_mod_manager_wasm_codec_guest::answers::{MapIcon, icons_response, parts_identity};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::request::names;
use sa_mod_manager_wasm_codec_guest::volition::read_effective_file;
use serde_json::Value;

pub(crate) fn source_identity() -> Value
{
    let files = ICON_FILES.map(read_effective_file);
    return parts_identity(&files.each_ref().map(Vec::as_slice));
}

pub(crate) fn map_icons(request: &Value) -> Value
{
    let icons = saints_row_2::map_icons(&ICON_FILES.map(read_effective_file), names(request).as_deref())
        .unwrap_or_else(|reason| refuse(reason));
    let icons = icons.into_iter().map(|icon| {
        return MapIcon { name: icon.name, width: icon.picture.width, height: icon.picture.height, rgba: icon.picture.rgba };
    });
    return icons_response(icons.collect());
}
