//! The radar map: the install's archive handed to the radar codec.

use sa_mod_manager_wasm_codec_guest::answers::image_response;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::{contained_file_size, read_range_exact};
use sa_mod_manager_gta_sa_codec::{RADAR_ARCHIVE, RadarMap};
use serde_json::{Value, json};

fn with_map<Output>(grid: [usize; 2], answer: impl FnOnce(&RadarMap<'_>) -> Output) -> Output
{
    if contained_file_size(RADAR_ARCHIVE).is_none()
    {
        refuse(format!("the game folder has no `{RADAR_ARCHIVE}`"));
    }
    let read = |offset, length| return read_range_exact(RADAR_ARCHIVE, offset, length);
    let map = RadarMap::open(&read, grid)
        .unwrap_or_else(|reason| refuse(reason))
        .unwrap_or_else(|| refuse(format!("`{RADAR_ARCHIVE}` holds no radar tiles")));
    return answer(&map);
}

/// Identity of the tile files themselves, not of the archive around them.
pub(crate) fn source_identity(grid: [usize; 2]) -> Value
{
    let hashes: Vec<String> = with_map(grid, |map| {
        return map
            .tile_files()
            .map(|file| {
                let bytes = file.unwrap_or_else(|reason| refuse(reason));
                return sa_mod_manager_content_identity::sha256_bytes(&bytes);
            })
            .collect();
    });
    let hash = sa_mod_manager_content_identity::sha256_bytes(hashes.join(" ").as_bytes());
    let [columns, rows] = grid;
    return json!({ "identity": format!("{hash}:{columns}x{rows}") });
}

pub(crate) fn map_image(grid: [usize; 2]) -> Value
{
    let image = with_map(grid, |map| return map.image().unwrap_or_else(|reason| refuse(reason)));
    return image_response(image.width, image.height, image.rgba);
}
