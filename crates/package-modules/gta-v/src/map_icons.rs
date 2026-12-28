//! The marks of the game's own map, from the archive its tiles are in.

use sa_mod_manager_gta_v_codec::MAP_ARCHIVE;
use sa_mod_manager_wasm_codec_guest::answers::{MapIcon, icons_response};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::{contained_file_size, read_range_exact};
use sa_mod_manager_wasm_codec_guest::request::names;
use serde_json::Value;

pub(crate) fn map_icons(request: &Value) -> Value
{
    let Some(size) = contained_file_size(MAP_ARCHIVE) else
    {
        refuse(format!("the game folder has no `{MAP_ARCHIVE}`"));
    };
    let read = &mut |offset, length| return read_range_exact(MAP_ARCHIVE, offset, length);
    let icons = sa_mod_manager_gta_v_codec::read_map_icons(size, read, names(request).as_deref())
        .unwrap_or_else(|reason| refuse(reason));
    let icons = icons.into_iter().map(|icon| {
        return MapIcon { name: icon.name, width: icon.picture.width, height: icon.picture.height, rgba: icon.picture.rgba };
    });
    return icons_response(icons.collect());
}
