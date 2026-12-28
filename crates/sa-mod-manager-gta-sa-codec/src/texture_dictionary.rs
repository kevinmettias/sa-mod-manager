//! A RenderWare texture dictionary (`.txd`): the textures by name, and their
//! pixels. The layout is in `docs/formats/gta-sa-radar-map.md`.

use sa_mod_manager_volition_codecs::volition_texture::{decode_dxt1, decode_dxt3, decode_dxt5};

use crate::{CodecError, MapImage, read_u16, read_u32};

const RW_STRUCT: u32 = 0x01;
const RW_TEXTURE_NATIVE: u32 = 0x15;
const RW_TEXTURE_DICTIONARY: u32 = 0x16;
const RW_HEADER_BYTES: usize = 12;
/// Offsets in a Direct3D 9 native texture's structure.
const NAME_OFFSET: usize = 8;
const NAME_BYTES: usize = 32;
const FORMAT_OFFSET: usize = 76;
const WIDTH_OFFSET: usize = 80;
const HEIGHT_OFFSET: usize = 82;
const DATA_SIZE_OFFSET: usize = 88;
const DATA_OFFSET: usize = 92;
const PLATFORM_D3D9: u32 = 9;
/// Direct3D 9's numbers for four plain bytes a pixel, with alpha and without.
const A8R8G8B8: [u8; 4] = [21, 0, 0, 0];
const X8R8G8B8: [u8; 4] = [22, 0, 0, 0];

/// The first level of one texture, still packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Texture<'a>
{
    pub(crate) name: &'a str,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// A four-character code or a number of Direct3D 9.
    pub(crate) format: [u8; 4],
    pub(crate) pixels: &'a [u8],
}

/// Every Direct3D 9 texture of a dictionary, in its order. `None` when the bytes
/// are no dictionary.
pub(crate) fn textures(bytes: &[u8]) -> Option<Vec<Texture<'_>>>
{
    let (dictionary, _) = section_body(bytes, 0, RW_TEXTURE_DICTIONARY)?;
    let (count_body, count_length) = section_body(bytes, dictionary, RW_STRUCT)?;
    let count = read_u16(bytes, count_body)?;
    let mut next = count_body.checked_add(count_length)?;
    let mut textures = Vec::new();
    for _ in 0..count
    {
        let (native, native_length) = section_body(bytes, next, RW_TEXTURE_NATIVE)?;
        next = native.checked_add(native_length)?;
        let (start, length) = section_body(bytes, native, RW_STRUCT)?;
        textures.extend(read_texture(bytes.get(start..start.checked_add(length)?)?));
    }
    return Some(textures);
}

/// Body of the RenderWare section at `offset` when it has the expected type.
fn section_body(bytes: &[u8], offset: usize, expected: u32) -> Option<(usize, usize)>
{
    if read_u32(bytes, offset)? != expected
    {
        return None;
    }
    let length = usize::try_from(read_u32(bytes, offset.checked_add(4)?)?).ok()?;
    return Some((offset.checked_add(RW_HEADER_BYTES)?, length));
}

/// `None` for the texture of another platform and for one that is cut short.
fn read_texture(texture: &[u8]) -> Option<Texture<'_>>
{
    if read_u32(texture, 0)? != PLATFORM_D3D9
    {
        return None;
    }
    let name = texture.get(NAME_OFFSET..NAME_OFFSET.checked_add(NAME_BYTES)?)?;
    let name = name.split(|byte| return *byte == 0).next()?;
    let length = usize::try_from(read_u32(texture, DATA_SIZE_OFFSET)?).ok()?;
    return Some(Texture {
        name: std::str::from_utf8(name).ok()?,
        width: u32::from(read_u16(texture, WIDTH_OFFSET)?),
        height: u32::from(read_u16(texture, HEIGHT_OFFSET)?),
        format: *texture.get(FORMAT_OFFSET..)?.first_chunk()?,
        pixels: texture.get(DATA_OFFSET..DATA_OFFSET.checked_add(length)?)?,
    });
}

impl Texture<'_>
{
    /// Its pixels, with straight alpha.
    pub(crate) fn picture(&self) -> Result<MapImage, CodecError>
    {
        let wrong = |reason: String| return CodecError::new(format!("the texture `{}`: {reason}", self.name));
        let (width, height) = (self.width, self.height);
        let rgba = match &self.format
        {
            b"DXT1" => decode_dxt1(self.pixels, width, height),
            b"DXT3" => decode_dxt3(self.pixels, width, height),
            b"DXT5" => decode_dxt5(self.pixels, width, height),
            &(A8R8G8B8 | X8R8G8B8) => return self.plain_pixels().ok_or_else(|| return wrong("its pixels are cut short".to_string())),
            other => return Err(wrong(format!("its pixel format is {}, which is not read", format_name(*other)))),
        };
        let rgba = rgba.map_err(|reason| return wrong(reason.to_string()))?;
        return Ok(MapImage { width, height, rgba });
    }

    fn plain_pixels(&self) -> Option<MapImage>
    {
        let bytes = usize::try_from(self.width.checked_mul(self.height)?.checked_mul(4)?).ok()?;
        let has_alpha = self.format == A8R8G8B8;
        let mut rgba = self.pixels.get(..bytes)?.to_vec();
        for [blue, _, red, alpha] in rgba.as_chunks_mut::<4>().0
        {
            std::mem::swap(blue, red);
            *alpha = if has_alpha { *alpha } else { u8::MAX };
        }
        return Some(MapImage { width: self.width, height: self.height, rgba });
    }
}

fn format_name(format: [u8; 4]) -> String
{
    return match std::str::from_utf8(&format)
    {
        Ok(name) if name.chars().all(|letter| return letter.is_ascii_alphanumeric()) => format!("`{name}`"),
        _ => format!("number {}", u32::from_le_bytes(format)),
    };
}

#[cfg(test)]
pub(crate) mod tests;
