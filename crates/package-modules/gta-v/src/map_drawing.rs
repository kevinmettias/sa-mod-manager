//! The map as shapes, from the archive with the meshes of the radar.

use sa_mod_manager_gta_v_codec::DRAWING_ARCHIVE;
use sa_mod_manager_wasm_codec_guest::answers::drawing_response;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::{contained_file_size, read_range_exact};
use serde_json::Value;

pub(crate) fn map_drawing() -> Value
{
    let Some(size) = contained_file_size(DRAWING_ARCHIVE) else
    {
        refuse(format!("the game folder has no `{DRAWING_ARCHIVE}`"));
    };
    let drawing = sa_mod_manager_gta_v_codec::read_map_drawing(size, &mut |offset, length| {
        return read_range_exact(DRAWING_ARCHIVE, offset, length);
    })
    .unwrap_or_else(|reason| refuse(reason));
    return drawing_response(&drawing);
}
