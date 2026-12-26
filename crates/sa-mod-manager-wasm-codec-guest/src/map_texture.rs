//! Map pictures: the pixel answer every map codec gives, and the Volition
//! texture maps.

use serde_json::{Value, json};

use super::failure::refuse;
use sa_mod_manager_volition_codecs::volition_texture::{
    GekvFormat, GekvOffsets, decode_gekv_pixels, read_gekv_header,
};

/// The GEKV texture header Saints Row 2 stores in `.peg_pc`.
pub(super) const PEG_FORMAT: GekvFormat = GekvFormat {
    version: 10,
    minimum_header_size: 0x5e,
    offsets: GekvOffsets {
        width: 0x1c,
        height: 0x1e,
        format: 0x20,
    },
};

/// The GEKV texture header Saints Row: The Third stores in `.cvbm_pc`.
pub(super) const VBM_FORMAT: GekvFormat = GekvFormat {
    version: 13,
    minimum_header_size: 0x76,
    offsets: GekvOffsets {
        width: 0x20,
        height: 0x22,
        format: 0x24,
    },
};

/// Answer `map_image` with pixels that stay in this module's memory. The host
/// copies them out once; putting them in the JSON would hold them three times.
pub(super) fn image_response(width: u32, height: u32, rgba: Vec<u8>) -> Value
{
    let packed = super::leak_to_host(rgba).to_ne_bytes();
    let packed = u64::from_ne_bytes(packed);
    return json!({
        "image": {
            "width": width,
            "height": height,
            "rgba_ptr": packed >> 32,
            "rgba_len": packed & u64::from(u32::MAX),
        }
    });
}

/// Decode a GEKV texture given as its header file and its pixel file.
pub(super) fn gekv_response(label: &str, format: &GekvFormat, header: &[u8], pixels: &[u8]) -> Value
{
    let texture = read_gekv_header(header, label, format).unwrap_or_else(|reason| refuse(reason));
    let image = decode_gekv_pixels(pixels, &texture)
        .unwrap_or_else(|reason| refuse(format!("texture `{label}`: {reason}")));
    return image_response(image.width, image.height, image.rgba);
}
