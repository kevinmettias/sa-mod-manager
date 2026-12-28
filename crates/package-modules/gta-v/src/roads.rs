//! The roads of San Andreas, from the archive with the game's path files.

use sa_mod_manager_gta_v_codec::DRAWING_ARCHIVE;
use sa_mod_manager_wasm_codec_guest::answers::roads_response;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::{contained_file_size, read_range_exact};
use serde_json::Value;

pub(crate) fn roads() -> Value
{
    let Some(size) = contained_file_size(DRAWING_ARCHIVE) else
    {
        refuse(format!("the game folder has no `{DRAWING_ARCHIVE}`"));
    };
    let roads = sa_mod_manager_gta_v_codec::read_roads(size, &mut |offset, length| {
        return read_range_exact(DRAWING_ARCHIVE, offset, length);
    });
    return roads_response(roads.unwrap_or_else(|reason| refuse(reason)));
}
