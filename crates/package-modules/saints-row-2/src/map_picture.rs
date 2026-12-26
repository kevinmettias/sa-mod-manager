//! The city map, a texture in a pair of `.peg_pc` files.

use sa_mod_manager_wasm_codec_guest::answers::parts_identity;
use sa_mod_manager_wasm_codec_guest::request::required_text;
use sa_mod_manager_wasm_codec_guest::volition::{gekv_response, read_effective_file};
use sa_mod_manager_volition_codecs::volition_texture::{GekvFormat, GekvOffsets};
use serde_json::Value;

/// The GEKV texture header Saints Row 2 stores in `.peg_pc`.
const HEADER_FORMAT: GekvFormat = GekvFormat {
    version: 10,
    minimum_header_size: 0x5e,
    offsets: GekvOffsets {
        width: 0x1c,
        height: 0x1e,
        format: 0x20,
    },
};

/// The header file and the pixel file of the texture the request names.
fn texture_files(request: &Value) -> (Vec<u8>, Vec<u8>)
{
    let name = required_text(request, "name");
    return (
        read_effective_file(&format!("{name}.peg_pc")),
        read_effective_file(&format!("{name}.g_peg_pc")),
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
