//! The pause-menu map, from the archive the game keeps its tiles in.

use sa_mod_manager_wasm_codec_guest::answers::{file_identity, image_response};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::{contained_file_size, read_range_exact};
use sa_mod_manager_gta_v_codec::MAP_ARCHIVE;
use serde_json::Value;

pub(crate) fn source_identity() -> Value
{
    return file_identity(MAP_ARCHIVE);
}

pub(crate) fn map_image() -> Value
{
    let Some(size) = contained_file_size(MAP_ARCHIVE) else
    {
        refuse(format!("the game folder has no `{MAP_ARCHIVE}`"));
    };
    let image = sa_mod_manager_gta_v_codec::read_map_image(size, &mut |offset, length| {
        return read_range_exact(MAP_ARCHIVE, offset, length);
    })
    .unwrap_or_else(|reason| refuse(reason));
    return image_response(image.width, image.height, image.rgba);
}
