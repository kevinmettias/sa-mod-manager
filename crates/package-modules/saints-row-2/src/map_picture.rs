//! The city map, a texture in a pair of `.peg_pc` files.

use sa_mod_manager_wasm_codec_guest::answers::parts_identity;
use sa_mod_manager_wasm_codec_guest::request::required_text;
use sa_mod_manager_wasm_codec_guest::volition::{gekv_response, read_effective_file};
use sa_mod_manager_volition_codecs::saints_row_2::HEADER_FORMAT;
use serde_json::Value;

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
