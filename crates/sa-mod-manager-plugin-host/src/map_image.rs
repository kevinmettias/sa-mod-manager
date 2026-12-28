//! The `map_image` response: a decoded picture a module hands to the host.
//!
//! A module answers with the pixels' place in its own memory,
//! `{"image": {"width", "height", "rgba_ptr", "rgba_len"}}`, and the host copies
//! them out once. The older `{"image": {"width", "height", "rgba_hex"}}` form
//! stays accepted; it holds the picture three times over, so it only suits
//! small images.

use crate::limits::{MAX_IMAGE_BYTES, megabytes};
use crate::codec::MapImage;
use sa_mod_manager_plugin_contract::decode_hex;
use serde::Deserialize;

#[derive(Deserialize)]
struct MapImageResponse
{
    #[serde(default)]
    image: Option<MapImagePayload>,
}

/// A picture as an answer describes it: its size, and where its pixels are.
#[derive(Deserialize)]
pub(crate) struct MapImagePayload
{
    pub(crate) width: u32,
    pub(crate) height: u32,
    #[serde(default)]
    rgba_ptr: Option<u32>,
    #[serde(default)]
    rgba_len: Option<u32>,
    #[serde(default)]
    rgba_hex: Option<String>,
}

/// Decode a `map_image` response. `memory` is the module's linear memory, or
/// `None` when the answer did not come from a sandboxed module.
pub(crate) fn decode_response(
    text: &str,
    memory: Option<&[u8]>,
) -> Result<Option<MapImage>, String>
{
    let response: MapImageResponse =
        serde_json::from_str(text).map_err(|err| err.to_string())?;
    return response.image.map(|payload| return picture_of(payload, memory)).transpose();
}

/// The picture an answer describes, with its pixels copied out of `memory`.
pub(crate) fn picture_of(payload: MapImagePayload, memory: Option<&[u8]>) -> Result<MapImage, String>
{
    let expected = expected_rgba_bytes(payload.width, payload.height)?;
    let rgba = match (payload.rgba_ptr, payload.rgba_len, payload.rgba_hex)
    {
        (Some(ptr), Some(len), None) => copy_pixels(memory, ptr, len, expected)?,
        (None, None, Some(hex)) => decode_hex(&hex)
            .map_err(|err| format!("invalid rgba_hex: {err}"))?,
        _ =>
        {
            return Err(
                "image pixels must be given as `rgba_ptr` with `rgba_len`, or as `rgba_hex`"
                    .to_string(),
            );
        }
    };
    if rgba.len() != expected
    {
        return Err(format!("rgba has {} bytes, expected {expected}", rgba.len()));
    }
    return Ok(MapImage {
        width: payload.width,
        height: payload.height,
        rgba,
    });
}

fn expected_rgba_bytes(width: u32, height: u32) -> Result<usize, String>
{
    let bytes = usize::try_from(width)
        .ok()
        .zip(usize::try_from(height).ok())
        .and_then(|(width, height)| width.checked_mul(height))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "image dimensions overflow".to_string())?;
    if bytes > MAX_IMAGE_BYTES
    {
        return Err(format!(
            "a {width}x{height} image takes {} MB; the largest supported is {} MB",
            megabytes(bytes),
            megabytes(MAX_IMAGE_BYTES)
        ));
    }
    return Ok(bytes);
}

fn copy_pixels(
    memory: Option<&[u8]>,
    ptr: u32,
    len: u32,
    expected: usize,
) -> Result<Vec<u8>, String>
{
    let Some(memory) = memory else
    {
        return Err("`rgba_ptr` needs a sandboxed module; answer with `rgba_hex`".to_string());
    };
    let start = usize::try_from(ptr).map_err(|_| "rgba_ptr does not fit this host".to_string())?;
    let length = usize::try_from(len).map_err(|_| "rgba_len does not fit this host".to_string())?;
    if length != expected
    {
        return Err(format!("rgba_len is {length} bytes, expected {expected}"));
    }
    let pixels = start
        .checked_add(length)
        .and_then(|end| memory.get(start..end))
        .ok_or_else(|| {
            format!(
                "rgba_ptr {start} with rgba_len {length} lies outside the module's {} bytes of memory",
                memory.len()
            )
        })?;
    return Ok(pixels.to_vec());
}

#[cfg(test)]
mod tests;
