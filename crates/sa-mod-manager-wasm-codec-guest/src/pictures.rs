//! Map pictures: which reader answers each picture codec.

use serde_json::{Value, json};

use super::failure::refuse;
use super::map_texture::{PEG_FORMAT, VBM_FORMAT, gekv_response, image_response};
use super::{
    GuestFileSource, contained_file_sha256, contained_file_size, radar_tiles, read_effective_file,
    read_range_exact, request_grid, required_text, unknown_operation,
};
use sa_mod_manager_gta_v_codec::MAP_ARCHIVE as GTA_V_MAP_ARCHIVE;
use sa_mod_manager_rage_codecs::gta_iv::PauseMap;

/// The largest side a GTA IV map is drawn at. Map mods ship tiles that would
/// make more; the picture is halved until it fits.
const GTA_IV_MAX_SIDE: u32 = 6144;
/// Where the interface archive is: in the original game, in the Remastered, and
/// loose in the game folder.
const SAINTS_ROW_3_INTERFACE_ARCHIVES: [&str; 3] = [
    "packfiles/pc/cache/interface.vpp_pc",
    "cache/interface.vpp_pc",
    "interface.vpp_pc",
];

enum Operation
{
    Identity,
    Picture,
}

/// Answer a picture codec's operation; `None` when the id is not a picture
/// codec of this module.
pub(super) fn handle(request: &Value, codec_id: &str, operation: &str) -> Option<Value>
{
    let answer = match codec_id
    {
        "gta-sa.radar-tiles" => gta_sa_radar,
        "gta-iv.pause-map" => gta_iv_pause_map,
        "gta-v.map-tiles" => gta_v_map_tiles,
        "saints-row-2.peg-pc" => saints_row_2_peg,
        "saints-row-3.vbm-pc" => saints_row_3_vbm,
        _ => return None,
    };
    let operation = match operation
    {
        "source_identity" => Operation::Identity,
        "map_image" => Operation::Picture,
        _ => unknown_operation(codec_id, operation),
    };
    return Some(answer(request, &operation));
}

fn gta_sa_radar(request: &Value, operation: &Operation) -> Value
{
    let grid = request_grid(request)
        .unwrap_or_else(|| refuse("the radar map needs its tile grid, `grid = [columns, rows]`"));
    return match operation
    {
        Operation::Identity => radar_tiles::source_identity(grid),
        Operation::Picture => radar_tiles::map_image(grid),
    };
}

fn gta_iv_pause_map(_request: &Value, operation: &Operation) -> Value
{
    let map = PauseMap::open(&GuestFileSource)
        .unwrap_or_else(|reason| refuse(reason))
        .unwrap_or_else(|| refuse("the game folder has no map textures"));
    return match operation
    {
        Operation::Identity => file_identity(map.path()),
        Operation::Picture =>
        {
            let image = map
                .decode(&GuestFileSource, GTA_IV_MAX_SIDE)
                .unwrap_or_else(|reason| refuse(reason));
            image_response(image.width, image.height, image.rgba)
        }
    };
}

fn gta_v_map_tiles(_request: &Value, operation: &Operation) -> Value
{
    let Some(size) = contained_file_size(GTA_V_MAP_ARCHIVE) else
    {
        refuse(format!("the game folder has no `{GTA_V_MAP_ARCHIVE}`"));
    };
    return match operation
    {
        Operation::Identity => file_identity(GTA_V_MAP_ARCHIVE),
        Operation::Picture =>
        {
            let image = sa_mod_manager_gta_v_codec::read_map_image(size, &mut |offset, length| {
                return read_range_exact(GTA_V_MAP_ARCHIVE, offset, length);
            })
            .unwrap_or_else(|reason| refuse(reason));
            image_response(image.width, image.height, image.rgba)
        }
    };
}

fn saints_row_2_peg(request: &Value, operation: &Operation) -> Value
{
    let name = required_text(request, "name");
    let header = read_effective_file(&format!("{name}.peg_pc"));
    let pixels = read_effective_file(&format!("{name}.g_peg_pc"));
    return match operation
    {
        Operation::Identity => parts_identity(&[&header, &pixels]),
        Operation::Picture => gekv_response(name, &PEG_FORMAT, &header, &pixels),
    };
}

fn saints_row_3_vbm(request: &Value, operation: &Operation) -> Value
{
    let name = required_text(request, "name");
    let header = read_saints_row_3_entry(&format!("{name}.cvbm_pc"));
    let pixels = read_saints_row_3_entry(&format!("{name}.gvbm_pc"));
    return match operation
    {
        Operation::Identity => parts_identity(&[&header, &pixels]),
        Operation::Picture => gekv_response(name, &VBM_FORMAT, &header, &pixels),
    };
}

fn read_saints_row_3_entry(entry_name: &str) -> Vec<u8>
{
    let Some(archive) = SAINTS_ROW_3_INTERFACE_ARCHIVES
        .into_iter()
        .find(|archive| return contained_file_size(archive).is_some())
    else
    {
        refuse(format!(
            "the game folder has none of {}",
            SAINTS_ROW_3_INTERFACE_ARCHIVES.join(", ")
        ));
    };
    let result = sa_mod_manager_volition_codecs::saints_row_3::read_vpp6_entry_from(
        &GuestFileSource,
        archive,
        entry_name,
    );
    return match result
    {
        Ok(Some(bytes)) => bytes,
        Ok(None) => refuse(format!("`{entry_name}` is not in `{archive}`")),
        Err(reason) => refuse(reason),
    };
}

fn file_identity(path: &str) -> Value
{
    let hash = contained_file_sha256(path)
        .unwrap_or_else(|| refuse(format!("the game folder has no readable `{path}`")));
    return json!({ "identity": hash });
}

/// Identity of a picture kept in several files: the hash of their hashes, so no
/// second copy of the pixels is needed.
fn parts_identity(parts: &[&[u8]]) -> Value
{
    let hashes: Vec<String> = parts
        .iter()
        .map(|part| return sa_mod_manager_content_identity::sha256_bytes(part))
        .collect();
    let identity = sa_mod_manager_content_identity::sha256_bytes(hashes.join(" ").as_bytes());
    return json!({ "identity": identity });
}
