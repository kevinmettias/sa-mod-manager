//! The city map, a texture in a pair of `.cvbm_pc` files inside the game's
//! interface archive.

use sa_mod_manager_wasm_codec_guest::GameFolder;
use sa_mod_manager_wasm_codec_guest::answers::parts_identity;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::contained_file_size;
use sa_mod_manager_wasm_codec_guest::request::required_text;
use sa_mod_manager_wasm_codec_guest::volition::gekv_response;
use sa_mod_manager_volition_codecs::volition_texture::{GekvFormat, GekvOffsets};
use serde_json::Value;

/// Where the interface archive is: in the original game, in the Remastered, and
/// loose in the game folder.
const INTERFACE_ARCHIVES: [&str; 3] = [
    "packfiles/pc/cache/interface.vpp_pc",
    "cache/interface.vpp_pc",
    "interface.vpp_pc",
];

/// The GEKV texture header Saints Row: The Third stores in `.cvbm_pc`.
const HEADER_FORMAT: GekvFormat = GekvFormat {
    version: 13,
    minimum_header_size: 0x76,
    offsets: GekvOffsets {
        width: 0x20,
        height: 0x22,
        format: 0x24,
    },
};

fn read_entry(entry_name: &str) -> Vec<u8>
{
    let Some(archive) = INTERFACE_ARCHIVES
        .into_iter()
        .find(|archive| return contained_file_size(archive).is_some())
    else
    {
        refuse(format!(
            "the game folder has none of {}",
            INTERFACE_ARCHIVES.join(", ")
        ));
    };
    let result = sa_mod_manager_volition_codecs::saints_row_3::read_vpp6_entry_from(
        &GameFolder,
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

/// The header file and the pixel file of the texture the request names.
fn texture_files(request: &Value) -> (Vec<u8>, Vec<u8>)
{
    let name = required_text(request, "name");
    return (
        read_entry(&format!("{name}.cvbm_pc")),
        read_entry(&format!("{name}.gvbm_pc")),
    );
}

pub(crate) fn source_identity(request: &Value) -> Value
{
    let (header, pixels) = texture_files(request);
    return parts_identity(&[&header, &pixels]);
}

pub(crate) fn map_image(request: &Value) -> Value
{
    let (header, pixels) = texture_files(request);
    return gekv_response(required_text(request, "name"), &HEADER_FORMAT, &header, &pixels);
}
